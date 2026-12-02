//! Palette quantization for GX color-indexed (`CI4`, `CI8`, `CI14X2`) textures.
//!
//! Colors are rounded to the target [`PaletteFormat`] before quantization so
//! every palette entry matches what GX hardware decodes. Images with at most
//! `count` distinct stored colors keep all of them; busier images are reduced
//! via weighted median cut followed by k-means refinement.

use std::collections::HashMap;

use thiserror::Error;

use crate::decode;
use crate::encode;
use crate::format::PaletteFormat;

const REFINE_ROUNDS: usize = 4;

/// Maximum number of entries a GX palette can hold (`GX_TF_C14X2` 14-bit index).
pub const MAX_PALETTE_ENTRIES: usize = 1 << 14;

/// Why a palette could not be built for an image.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum PaletteError {
    /// Requested a zero-entry palette.
    #[error("a palette needs at least one entry")]
    Empty,
    /// Requested more entries than GX hardware can address.
    #[error("a palette of {count} entries is over the {MAX_PALETTE_ENTRIES} GX can index")]
    TooManyEntries {
        /// Requested entry count.
        count: usize,
    },
    /// Input contained fewer than four bytes (no complete RGBA8 pixel).
    #[error("an image with no pixels has no colors to build a palette from")]
    NoPixels,
}

/// A quantized palette and its big-endian GX TLUT bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[must_use]
pub struct BuiltPalette {
    /// Decoded RGBA8 colors of the palette (at most `count` entries).
    pub colors: Vec<[u8; 4]>,
    /// Encoded big-endian 16-bit TLUT bytes (`count * 2` bytes; unused trailing
    /// slots repeat the last color).
    pub tlut_bytes: Vec<u8>,
}

/// Builds a palette of at most `count` entries for row-major RGBA8 `rgba`,
/// encoded in `format`.
pub fn build_palette(rgba: &[u8], format: PaletteFormat, count: usize) -> Result<BuiltPalette, PaletteError> {
    if count == 0 {
        return Err(PaletteError::Empty);
    }
    if count > MAX_PALETTE_ENTRIES {
        return Err(PaletteError::TooManyEntries { count });
    }
    let texels = rgba.as_chunks::<4>().0;
    if texels.is_empty() {
        return Err(PaletteError::NoPixels);
    }
    let mut histogram: HashMap<[u8; 4], u64> = HashMap::new();
    for &texel in texels {
        *histogram.entry(stored(texel, format)).or_default() += 1;
    }
    let mut colors: Vec<([u8; 4], u64)> = histogram.into_iter().collect();
    // Most used first; tie-break by color for deterministic output.
    colors.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

    let palette = if colors.len() <= count {
        colors.iter().map(|&(color, _)| color).collect()
    } else {
        refine(&colors, median_cut(&colors, count, format), format)
    };
    let mut tlut_bytes = Vec::with_capacity(count * 2);
    for index in 0..count {
        let color = palette[index.min(palette.len().saturating_sub(1))];
        tlut_bytes.extend(encode_entry(color, format).to_be_bytes());
    }
    Ok(BuiltPalette {
        colors: palette,
        tlut_bytes,
    })
}

fn encode_entry(color: [u8; 4], format: PaletteFormat) -> u16 {
    match format {
        PaletteFormat::Ia8 => (u16::from(color[3]) << 8) | u16::from(encode::luma(color)),
        PaletteFormat::Rgb565 => encode::rgb565(color),
        PaletteFormat::Rgb5a3 => encode::rgb5a3(color),
    }
}

fn stored(color: [u8; 4], format: PaletteFormat) -> [u8; 4] {
    decode::decode_palette_entry(encode_entry(color, format), format)
}

fn distance(a: [u8; 4], b: [u8; 4]) -> u32 {
    let mut total = 0u32;
    for c in 0..4 {
        let d = u32::from(a[c].abs_diff(b[c]));
        total += d * d;
    }
    total
}

fn median_cut(colors: &[([u8; 4], u64)], count: usize, format: PaletteFormat) -> Vec<[u8; 4]> {
    let mut boxes: Vec<Vec<([u8; 4], u64)>> = vec![colors.to_vec()];
    while boxes.len() < count {
        let mut best: Option<(usize, usize, u64)> = None;
        for (index, bucket) in boxes.iter().enumerate() {
            if bucket.len() <= 1 {
                continue;
            }
            let mut best_channel = 0;
            let mut best_range = 0u8;
            for channel in 0..4 {
                let mut min_v = 255u8;
                let mut max_v = 0u8;
                for &(color, _) in bucket {
                    min_v = min_v.min(color[channel]);
                    max_v = max_v.max(color[channel]);
                }
                let range = max_v - min_v;
                if range > best_range {
                    best_range = range;
                    best_channel = channel;
                }
            }
            if best_range == 0 {
                continue;
            }
            let weight: u64 = bucket.iter().map(|&(_, w)| w).sum();
            let score = u64::from(best_range) * weight;
            if best.is_none_or(|(_, _, prev)| score > prev) {
                best = Some((index, best_channel, score));
            }
        }
        let Some((index, channel, _)) = best else {
            break;
        };
        let mut splitting = boxes.swap_remove(index);
        splitting.sort_by_key(|(color, _)| color[channel]);
        let total: u64 = splitting.iter().map(|&(_, weight)| weight).sum();
        let mut running = 0;
        let mut at = 1;
        for (position, &(_, weight)) in splitting.iter().enumerate() {
            running += weight;
            if running * 2 >= total {
                at = (position + 1).clamp(1, splitting.len() - 1);
                break;
            }
        }
        let upper = splitting.split_off(at);
        boxes.push(splitting);
        boxes.push(upper);
    }
    let mut palette: Vec<[u8; 4]> = boxes.iter().map(|b| mean_color(b, format)).collect();
    palette.sort_unstable();
    palette.dedup();
    palette
}

fn mean_color(colors: &[([u8; 4], u64)], format: PaletteFormat) -> [u8; 4] {
    let total: u64 = colors.iter().map(|&(_, weight)| weight).sum::<u64>().max(1);
    let mut sums = [0u64; 4];
    for &(color, weight) in colors {
        for c in 0..4 {
            sums[c] += u64::from(color[c]) * weight;
        }
    }
    stored(sums.map(|sum| ((sum + total / 2) / total) as u8), format)
}

fn refine(colors: &[([u8; 4], u64)], mut palette: Vec<[u8; 4]>, format: PaletteFormat) -> Vec<[u8; 4]> {
    for _ in 0..REFINE_ROUNDS {
        let nearest = assign(colors, &palette);
        let mut members: Vec<Vec<([u8; 4], u64)>> = vec![Vec::new(); palette.len()];
        for (&entry, &color) in nearest.iter().zip(colors) {
            members[entry].push(color);
        }
        let mut moved = Vec::with_capacity(palette.len());
        for (bucket, &entry) in members.iter().zip(&palette) {
            if bucket.is_empty() {
                moved.push(entry);
            } else {
                moved.push(mean_color(bucket, format));
            }
        }
        if moved == palette {
            break;
        }
        palette = moved;
    }
    palette.sort_unstable();
    palette.dedup();
    palette
}

fn nearest_entry(color: [u8; 4], palette: &[[u8; 4]]) -> usize {
    let mut best_idx = 0;
    let mut best_dist = u32::MAX;
    for (idx, &entry) in palette.iter().enumerate() {
        let d = distance(entry, color);
        if d < best_dist {
            best_dist = d;
            best_idx = idx;
        }
    }
    best_idx
}

#[cfg(feature = "parallel")]
fn assign(colors: &[([u8; 4], u64)], palette: &[[u8; 4]]) -> Vec<usize> {
    use rayon::prelude::*;

    colors
        .par_iter()
        .map(|&(color, _)| nearest_entry(color, palette))
        .collect()
}

#[cfg(not(feature = "parallel"))]
fn assign(colors: &[([u8; 4], u64)], palette: &[[u8; 4]]) -> Vec<usize> {
    colors.iter().map(|&(color, _)| nearest_entry(color, palette)).collect()
}

#[cfg(test)]
mod tests {
    use super::{PaletteError, build_palette, stored};
    use crate::decode;
    use crate::encode;
    use crate::format::{PaletteFormat, TextureFormat};

    #[test]
    fn empty_input_returns_no_pixels_error() {
        for rgba in [&[][..], &[1, 2, 3][..]] {
            assert_eq!(
                build_palette(rgba, PaletteFormat::Rgb565, 16),
                Err(PaletteError::NoPixels)
            );
        }
    }

    fn round_trip(rgba: &[u8], width: u16, height: u16, format: PaletteFormat, count: usize) -> Vec<u8> {
        let built = build_palette(rgba, format, count).expect("valid palette");
        assert_eq!(built.tlut_bytes.len(), count * 2);
        let decoded_tlut = decode::decode_palette(&built.tlut_bytes, format, count as u16).expect("valid TLUT");
        assert_eq!(decoded_tlut[..built.colors.len()], built.colors[..]);
        let data =
            encode::encode(rgba, width, height, TextureFormat::Ci8, Some(&built.colors)).expect("valid CI8 encode");
        decode::decode(&data, width, height, TextureFormat::Ci8, Some(&built.colors)).expect("valid CI8 decode")
    }

    #[test]
    fn few_colors_are_kept_exactly() {
        let colors = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [0, 0, 0, 255]];
        let rgba: Vec<u8> = (0..64).flat_map(|texel| colors[texel % 4]).collect();
        assert_eq!(round_trip(&rgba, 8, 8, PaletteFormat::Rgb565, 256), rgba);

        let mut translucent = rgba.clone();
        translucent[3] = 0x20;
        let stored_texel = stored([255, 0, 0, 0x20], PaletteFormat::Rgb5a3);
        let decoded = round_trip(&translucent, 8, 8, PaletteFormat::Rgb5a3, 16);
        assert_eq!(decoded[..4], stored_texel);
        assert_eq!(decoded[4..], translucent[4..]);
    }

    #[test]
    fn busy_image_fits_palette_closely() {
        let (width, height) = (64u16, 64u16);
        let rgba: Vec<u8> = (0..usize::from(width) * usize::from(height))
            .flat_map(|texel| {
                let (x, y) = ((texel % 64) as u8, (texel / 64) as u8);
                [x * 4, y * 4, 255 - x * 2, 255]
            })
            .collect();
        let decoded = round_trip(&rgba, width, height, PaletteFormat::Rgb565, 256);
        let error: f64 = decoded
            .iter()
            .zip(&rgba)
            .map(|(&a, &b)| f64::from(a.abs_diff(b)))
            .sum::<f64>()
            / rgba.len() as f64;
        assert!(error < 3.0, "mean channel error {error}");
    }

    #[test]
    fn rejects_invalid_counts() {
        assert_eq!(
            build_palette(&[0; 4], PaletteFormat::Rgb565, 0),
            Err(PaletteError::Empty)
        );
        assert_eq!(
            build_palette(&[0; 4], PaletteFormat::Rgb565, usize::MAX),
            Err(PaletteError::TooManyEntries { count: usize::MAX })
        );
    }
}
