//! GameCube and Wii GX texture encoders.
//!
//! Each encoder inverts the corresponding decoder in [`crate::decode`]. Direct
//! formats quantize each channel to the code whose bit-replicated expansion is
//! nearest. Paletted formats (`CI4`, `CI8`, `CI14X2`) keep their provided
//! palette and pick the nearest entry by squared RGBA distance. `CMPR` searches
//! endpoints against the exact GX 5/8 + 3/8 palette.

use thiserror::Error;

use crate::decode;
use crate::decode::DecodeOptions;
use crate::format::{TextureFormat, TextureSizeError};

/// Why RGBA8 pixels could not be encoded as a GX texture.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum EncodeError {
    /// The input RGBA8 slice length does not equal `width * height * 4`.
    #[error("a {width}x{height} image needs {expected} bytes of RGBA8, got {actual}")]
    PixelLength {
        /// Image width in texels.
        width: u16,
        /// Image height in texels.
        height: u16,
        /// Expected byte length.
        expected: usize,
        /// Actual byte length.
        actual: usize,
    },
    /// The `original` buffer passed to [`encode_over`] has the wrong length.
    #[error("the original texture data is {actual} bytes, not {expected}")]
    OriginalLength {
        /// Expected encoded byte length.
        expected: usize,
        /// Actual byte length.
        actual: usize,
    },
    /// The caller-provided output buffer passed to [`encode_into`] has the
    /// wrong length.
    #[error("the output buffer is {actual} bytes, not {expected}")]
    OutputLength {
        /// Expected encoded byte length.
        expected: usize,
        /// Actual byte length.
        actual: usize,
    },
    /// A paletted format was encoded without a non-empty palette.
    #[error("paletted format {0} needs a non-empty palette")]
    MissingPalette(TextureFormat),
    /// The image dimensions exceed addressable memory.
    #[error(transparent)]
    ImageTooLarge(#[from] TextureSizeError),
}

/// Texture bytes re-encoded over an original, together with block-change counts.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[must_use]
pub struct TextureOverwrite {
    /// The resulting encoded GX texture bytes.
    pub bytes: Vec<u8>,
    /// Total storage blocks in the image, including partial edge blocks.
    pub blocks: usize,
    /// Number of blocks whose encoded bytes changed.
    pub changed_blocks: usize,
}

/// A half-open rectangle of texels (`[x, x + width)` x `[y, y + height)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TexelRect {
    /// Left edge in texels.
    pub x: u16,
    /// Top edge in texels.
    pub y: u16,
    /// Width in texels.
    pub width: u16,
    /// Height in texels.
    pub height: u16,
}

impl TexelRect {
    fn intersects(&self, (x, y): (usize, usize), (width, height): (usize, usize)) -> bool {
        let left = usize::from(self.x);
        let top = usize::from(self.y);
        let right = left + usize::from(self.width);
        let bottom = top + usize::from(self.height);
        x < right && left < x + width && y < bottom && top < y + height
    }
}

/// Encodes row-major RGBA8 pixels (R, G, B, A order) into GX texture bytes.
///
/// Returns exactly [`TextureFormat::data_size`] bytes. Padding texels beyond
/// `width` and `height` encode as zero. Intensity formats use BT.601 luma.
/// Paletted formats (`CI4`, `CI8`, `CI14X2`) require a non-empty decoded
/// `palette`; other formats ignore it.
pub fn encode(
    rgba: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<&[[u8; 4]]>,
) -> Result<Vec<u8>, EncodeError> {
    let encoder = BlockEncoder::new(rgba, width, height, format, palette)?;
    let mut out = vec![0u8; encoder.size];
    let origins = storage_blocks(format, encoder.width, encoder.height);
    each_block(&origins, &mut out, |_, origin, block| {
        encoder.encode_block_into(origin, block);
        true
    });
    Ok(out)
}

/// Encodes row-major RGBA8 pixels into a caller-provided buffer (`out.len()`
/// must equal [`TextureFormat::data_size`]).
pub fn encode_into(
    rgba: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<&[[u8; 4]]>,
    out: &mut [u8],
) -> Result<(), EncodeError> {
    let encoder = BlockEncoder::new(rgba, width, height, format, palette)?;
    if out.len() != encoder.size {
        return Err(EncodeError::OutputLength {
            expected: encoder.size,
            actual: out.len(),
        });
    }
    let origins = storage_blocks(format, encoder.width, encoder.height);
    each_block(&origins, out, |_, origin, block| {
        encoder.encode_block_into(origin, block);
        true
    });
    Ok(())
}

/// Re-encodes `rgba` over `original`, keeping the original bytes of every
/// storage block whose visible pixels decode unchanged.
///
/// When `dirty` is `Some`, blocks outside `dirty` keep their original bytes
/// without being compared.
pub fn encode_over(
    original: &[u8],
    rgba: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<&[[u8; 4]]>,
    dirty: Option<TexelRect>,
) -> Result<TextureOverwrite, EncodeError> {
    let encoder = BlockEncoder::new(rgba, width, height, format, palette)?;
    if original.len() != encoder.size {
        return Err(EncodeError::OriginalLength {
            expected: encoder.size,
            actual: original.len(),
        });
    }
    let (w, h) = (encoder.width, encoder.height);
    let block_size = format.block_size();
    let mut before = vec![0u8; w * h * 4];
    decode::decode_unchecked_into(original, w, h, format, palette, DecodeOptions::new(), &mut before)
        .expect("BlockEncoder validated palette presence");

    let origins = storage_blocks(format, w, h);
    let blocks = origins.len();
    let block_bytes = encoder.size.checked_div(blocks).unwrap_or(0);
    let mut bytes = vec![0u8; encoder.size];
    let changed_blocks = each_block(&origins, &mut bytes, |block, origin @ (x0, y0), out| {
        let outside = dirty.is_some_and(|rect| !rect.intersects((x0, y0), (block_size.width, block_size.height)));
        let unchanged = outside
            || x0 >= w
            || (y0..(y0 + block_size.height).min(h)).all(|y| {
                let row = (y * w + x0) * 4..(y * w + (x0 + block_size.width).min(w)) * 4;
                before[row.clone()] == rgba[row]
            });
        let orig_block = &original[block * block_bytes..(block + 1) * block_bytes];
        if unchanged {
            out.copy_from_slice(orig_block);
            return false;
        }
        encoder.encode_block_into(origin, out);
        out != orig_block
    });
    debug_assert_eq!(bytes.len(), encoder.size);
    Ok(TextureOverwrite {
        bytes,
        blocks,
        changed_blocks,
    })
}

fn storage_blocks(format: TextureFormat, width: usize, height: usize) -> Vec<(usize, usize)> {
    let tile = format.tile_size();
    let block = format.block_size();
    let tiles_x = width.div_ceil(tile.width);
    let tiles_y = height.div_ceil(tile.height);
    let sub_x = tile.width / block.width;
    let sub_y = tile.height / block.height;
    let mut origins = Vec::with_capacity(tiles_x * tiles_y * sub_x * sub_y);
    for ty in 0..tiles_y {
        let tile_y = ty * tile.height;
        for tx in 0..tiles_x {
            let tile_x = tx * tile.width;
            for sy in 0..sub_y {
                for sx in 0..sub_x {
                    origins.push((tile_x + sx * block.width, tile_y + sy * block.height));
                }
            }
        }
    }
    origins
}

#[cfg(feature = "parallel")]
fn each_block(
    origins: &[(usize, usize)],
    out: &mut [u8],
    block: impl Fn(usize, (usize, usize), &mut [u8]) -> bool + Sync,
) -> usize {
    use rayon::prelude::*;

    let Some(block_bytes) = out.len().checked_div(origins.len()).filter(|&bytes| bytes > 0) else {
        return 0;
    };
    out.par_chunks_mut(block_bytes)
        .zip(origins.par_iter())
        .enumerate()
        .map(|(index, (bytes, &origin))| usize::from(block(index, origin, bytes)))
        .sum()
}

#[cfg(not(feature = "parallel"))]
fn each_block(
    origins: &[(usize, usize)],
    out: &mut [u8],
    block: impl Fn(usize, (usize, usize), &mut [u8]) -> bool,
) -> usize {
    let Some(block_bytes) = out.len().checked_div(origins.len()).filter(|&bytes| bytes > 0) else {
        return 0;
    };
    let mut changed = 0;
    for (index, (bytes, &origin)) in out.chunks_mut(block_bytes).zip(origins).enumerate() {
        if block(index, origin, bytes) {
            changed += 1;
        }
    }
    changed
}

struct BlockEncoder<'a> {
    rgba: &'a [u8],
    width: usize,
    height: usize,
    format: TextureFormat,
    palette: &'a [[u8; 4]],
    size: usize,
}

impl<'a> BlockEncoder<'a> {
    fn new(
        rgba: &'a [u8],
        width: u16,
        height: u16,
        format: TextureFormat,
        palette: Option<&'a [[u8; 4]]>,
    ) -> Result<Self, EncodeError> {
        let (w, h) = (usize::from(width), usize::from(height));
        w.checked_mul(h)
            .and_then(|texels| texels.checked_mul(4))
            .filter(|&expected| expected == rgba.len())
            .ok_or(EncodeError::PixelLength {
                width,
                height,
                expected: w.saturating_mul(h).saturating_mul(4),
                actual: rgba.len(),
            })?;
        let size = format.data_size(width, height)?;
        let palette = match format.palette_entries() {
            Some(reachable) => {
                let pal = palette
                    .filter(|p| !p.is_empty())
                    .ok_or(EncodeError::MissingPalette(format))?;
                &pal[..pal.len().min(reachable)]
            }
            None => &[],
        };
        Ok(Self {
            rgba,
            width: w,
            height: h,
            format,
            palette,
            size,
        })
    }

    #[inline]
    fn texel(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        if x < self.width && y < self.height {
            let offset = (y * self.width + x) * 4;
            Some([
                self.rgba[offset],
                self.rgba[offset + 1],
                self.rgba[offset + 2],
                self.rgba[offset + 3],
            ])
        } else {
            None
        }
    }

    /// Encodes the storage block at `(x0, y0)` directly into `out` without
    /// heap allocation.
    fn encode_block_into(&self, (x0, y0): (usize, usize), out: &mut [u8]) {
        match self.format {
            TextureFormat::I4 => {
                let mut cursor = 0;
                for dy in 0..8 {
                    for dx in (0..8).step_by(2) {
                        let a = quantize4(luma(self.texel(x0 + dx, y0 + dy).unwrap_or_default()));
                        let b = quantize4(luma(self.texel(x0 + dx + 1, y0 + dy).unwrap_or_default()));
                        out[cursor] = (a << 4) | b;
                        cursor += 1;
                    }
                }
            }
            TextureFormat::Ci4 => {
                let mut cursor = 0;
                for dy in 0..8 {
                    for dx in (0..8).step_by(2) {
                        let a = self
                            .texel(x0 + dx, y0 + dy)
                            .map_or(0, |t| nearest_index(self.palette, t) as u8);
                        let b = self
                            .texel(x0 + dx + 1, y0 + dy)
                            .map_or(0, |t| nearest_index(self.palette, t) as u8);
                        out[cursor] = (a << 4) | b;
                        cursor += 1;
                    }
                }
            }
            TextureFormat::I8 => {
                let mut cursor = 0;
                for dy in 0..4 {
                    for dx in 0..8 {
                        out[cursor] = luma(self.texel(x0 + dx, y0 + dy).unwrap_or_default());
                        cursor += 1;
                    }
                }
            }
            TextureFormat::Ia4 => {
                let mut cursor = 0;
                for dy in 0..4 {
                    for dx in 0..8 {
                        let p = self.texel(x0 + dx, y0 + dy).unwrap_or_default();
                        out[cursor] = (quantize4(p[3]) << 4) | quantize4(luma(p));
                        cursor += 1;
                    }
                }
            }
            TextureFormat::Ia8 => {
                let mut cursor = 0;
                for dy in 0..4 {
                    for dx in 0..4 {
                        let p = self.texel(x0 + dx, y0 + dy).unwrap_or_default();
                        out[cursor] = p[3];
                        out[cursor + 1] = luma(p);
                        cursor += 2;
                    }
                }
            }
            TextureFormat::Rgb565 => {
                let mut cursor = 0;
                for dy in 0..4 {
                    for dx in 0..4 {
                        let p = self.texel(x0 + dx, y0 + dy).unwrap_or_default();
                        let bytes = rgb565(p).to_be_bytes();
                        out[cursor] = bytes[0];
                        out[cursor + 1] = bytes[1];
                        cursor += 2;
                    }
                }
            }
            TextureFormat::Rgb5a3 => {
                let mut cursor = 0;
                for dy in 0..4 {
                    for dx in 0..4 {
                        let p = self.texel(x0 + dx, y0 + dy).unwrap_or_default();
                        let bytes = rgb5a3(p).to_be_bytes();
                        out[cursor] = bytes[0];
                        out[cursor + 1] = bytes[1];
                        cursor += 2;
                    }
                }
            }
            TextureFormat::Rgba8 => {
                // First 32 bytes are 16 AR pairs; next 32 bytes are 16 GB pairs.
                for dy in 0..4 {
                    for dx in 0..4 {
                        let p = self.texel(x0 + dx, y0 + dy).unwrap_or_default();
                        let pair = (dy * 4 + dx) * 2;
                        out[pair] = p[3];
                        out[pair + 1] = p[0];
                        out[32 + pair] = p[1];
                        out[32 + pair + 1] = p[2];
                    }
                }
            }
            TextureFormat::Ci8 => {
                let mut cursor = 0;
                for dy in 0..4 {
                    for dx in 0..8 {
                        out[cursor] = self
                            .texel(x0 + dx, y0 + dy)
                            .map_or(0, |t| nearest_index(self.palette, t) as u8);
                        cursor += 1;
                    }
                }
            }
            TextureFormat::Ci14x2 => {
                let mut cursor = 0;
                for dy in 0..4 {
                    for dx in 0..4 {
                        let idx = self
                            .texel(x0 + dx, y0 + dy)
                            .map_or(0u16, |t| nearest_index(self.palette, t) as u16);
                        let bytes = idx.to_be_bytes();
                        out[cursor] = bytes[0];
                        out[cursor + 1] = bytes[1];
                        cursor += 2;
                    }
                }
            }
            TextureFormat::Cmpr => {
                let mut block = [None; 16];
                for dy in 0..4 {
                    for dx in 0..4 {
                        block[dy * 4 + dx] = self.texel(x0 + dx, y0 + dy);
                    }
                }
                out.copy_from_slice(&encode_cmpr_block(&block));
            }
        }
    }
}

/// BT.601 luma, rounded to nearest `u8`.
pub(crate) const fn luma([r, g, b, _]: [u8; 4]) -> u8 {
    ((299 * (r as u32) + 587 * (g as u32) + 114 * (b as u32) + 500) / 1000) as u8
}

/// Encodes an RGBA8 pixel as 16-bit RGB565.
pub(crate) fn rgb565([r, g, b, _]: [u8; 4]) -> u16 {
    (u16::from(quantize5(r)) << 11) | (u16::from(quantize6(g)) << 5) | u16::from(quantize5(b))
}

/// Encodes an RGBA8 pixel as RGB555 (opaque) or ARGB3444, choosing whichever
/// decodes closer (preferring RGB555 on a tie).
pub(crate) fn rgb5a3(pixel: [u8; 4]) -> u16 {
    let [r, g, b, a] = pixel;
    let opaque = 0x8000 | (u16::from(quantize5(r)) << 10) | (u16::from(quantize5(g)) << 5) | u16::from(quantize5(b));
    let translucent = (u16::from(quantize3(a)) << 12)
        | (u16::from(quantize4(r)) << 8)
        | (u16::from(quantize4(g)) << 4)
        | u16::from(quantize4(b));
    let error = |code: u16| -> u32 {
        let decoded = decode::decode_rgb5a3_pixel(code);
        let mut total = 0u32;
        for c in 0..4 {
            let diff = u32::from(decoded[c].abs_diff(pixel[c]));
            total += diff * diff;
        }
        total
    };
    if error(translucent) < error(opaque) {
        translucent
    } else {
        opaque
    }
}

/// Returns the palette index nearest `texel` by squared RGBA distance, lowest
/// index on a tie.
fn nearest_index(palette: &[[u8; 4]], texel: [u8; 4]) -> usize {
    let mut best_index = 0;
    let mut best_dist = u32::MAX;
    for (index, color) in palette.iter().enumerate() {
        let mut dist = 0u32;
        for c in 0..4 {
            let d = u32::from(color[c].abs_diff(texel[c]));
            dist += d * d;
        }
        if dist < best_dist {
            best_dist = dist;
            best_index = index;
        }
    }
    best_index
}

const CMPR_TRANSPARENT_BELOW: u8 = 128;

/// Encodes one 4x4 CMPR sub-block using fixed stack storage (no heap
/// allocation).
fn encode_cmpr_block(texels: &[Option<[u8; 4]>; 16]) -> [u8; 8] {
    let mut transparent = [[0u8; 3]; 16];
    let mut transparent_len = 0usize;
    let mut opaque = [[0u8; 3]; 16];
    let mut opaque_len = 0usize;

    for texel in texels.iter().flatten() {
        let rgb = [texel[0], texel[1], texel[2]];
        if texel[3] < CMPR_TRANSPARENT_BELOW {
            transparent[transparent_len] = rgb;
            transparent_len += 1;
        } else {
            opaque[opaque_len] = rgb;
            opaque_len += 1;
        }
    }

    let transparent = &transparent[..transparent_len];
    let opaque = &opaque[..opaque_len];

    if opaque.is_empty() {
        let color = if transparent.is_empty() {
            0
        } else {
            to_rgb565(mean_rgb(transparent))
        };
        let (_, indices) = cmpr_error(color, color, texels);
        return cmpr_block_bytes(color, color, indices);
    }

    // Up to 16 opaque texels + 2 bbox endpoints + 2 principal-axis endpoints = 20.
    let mut endpoints = [0u16; 20];
    let mut ep_len = 0usize;
    let mut low = [255u8; 3];
    let mut high = [0u8; 3];
    for &color in opaque {
        endpoints[ep_len] = to_rgb565(color);
        ep_len += 1;
        for c in 0..3 {
            low[c] = low[c].min(color[c]);
            high[c] = high[c].max(color[c]);
        }
    }
    endpoints[ep_len] = to_rgb565(low);
    endpoints[ep_len + 1] = to_rgb565(high);
    ep_len += 2;
    for extreme in principal_extremes(opaque) {
        endpoints[ep_len] = to_rgb565(extreme);
        ep_len += 1;
    }

    let ep_slice = &mut endpoints[..ep_len];
    ep_slice.sort_unstable();
    let unique_len = dedup_sorted(ep_slice);
    let endpoints = &ep_slice[..unique_len];

    let three_color_only = !transparent.is_empty();
    let mut best = (u64::MAX, 0u16, 0u16);
    for (i, &a) in endpoints.iter().enumerate() {
        for &b in &endpoints[i..] {
            for (c0, c1) in [(b, a), (a, b)] {
                if three_color_only && c0 > c1 {
                    continue;
                }
                let (error, _) = cmpr_error(c0, c1, texels);
                if error < best.0 {
                    best = (error, c0, c1);
                }
            }
        }
    }

    let (mut error, mut c0, mut c1) = best;
    for _ in 0..4 {
        let (_, indices) = cmpr_error(c0, c1, texels);
        let Some((fit0, fit1)) = least_squares_endpoints(c0, c1, indices, texels) else {
            break;
        };
        let (fit_error, _) = cmpr_error(fit0, fit1, texels);
        if fit_error >= error {
            break;
        }
        (error, c0, c1) = (fit_error, fit0, fit1);
    }

    for _ in 0..64 {
        let mut best_step = (error, c0, c1);
        for n0 in rgb565_neighbours(c0) {
            let (e, _) = cmpr_error(n0, c1, texels);
            if e < best_step.0 {
                best_step = (e, n0, c1);
            }
        }
        for n1 in rgb565_neighbours(c1) {
            let (e, _) = cmpr_error(c0, n1, texels);
            if e < best_step.0 {
                best_step = (e, c0, n1);
            }
        }
        if best_step.0 < error {
            (error, c0, c1) = best_step;
        } else {
            break;
        }
    }

    let (_, indices) = cmpr_error(c0, c1, texels);
    cmpr_block_bytes(c0, c1, indices)
}

fn dedup_sorted(slice: &mut [u16]) -> usize {
    if slice.is_empty() {
        return 0;
    }
    let mut write = 1;
    for read in 1..slice.len() {
        if slice[read] != slice[write - 1] {
            slice[write] = slice[read];
            write += 1;
        }
    }
    write
}

fn cmpr_block_bytes(c0: u16, c1: u16, indices: u32) -> [u8; 8] {
    let mut out = [0u8; 8];
    out[0..2].copy_from_slice(&c0.to_be_bytes());
    out[2..4].copy_from_slice(&c1.to_be_bytes());
    out[4..8].copy_from_slice(&indices.to_be_bytes());
    out
}

fn cmpr_error(c0: u16, c1: u16, texels: &[Option<[u8; 4]>; 16]) -> (u64, u32) {
    let palette = decode::cmpr_palette(c0, c1);
    let mut error = 0u64;
    let mut indices = 0u32;
    for (i, texel) in texels.iter().enumerate() {
        let Some(texel) = texel else { continue };
        let want_opaque = texel[3] >= CMPR_TRANSPARENT_BELOW;
        let mut best_dist = u64::MAX;
        let mut best_idx = None;
        for (idx, color) in palette.iter().enumerate() {
            if (color[3] == 255) != want_opaque {
                continue;
            }
            let dist = if want_opaque {
                let dr = u64::from(color[0].abs_diff(texel[0]));
                let dg = u64::from(color[1].abs_diff(texel[1]));
                let db = u64::from(color[2].abs_diff(texel[2]));
                dr * dr + dg * dg + db * db
            } else {
                0
            };
            if dist < best_dist {
                best_dist = dist;
                best_idx = Some(idx);
            }
        }
        let Some(idx) = best_idx else {
            return (u64::MAX, 0);
        };
        error += best_dist;
        indices |= (idx as u32) << (30 - 2 * i);
    }
    (error, indices)
}

fn least_squares_endpoints(c0: u16, c1: u16, indices: u32, texels: &[Option<[u8; 4]>; 16]) -> Option<(u16, u16)> {
    let weights: [(f64, f64); 4] = if c0 > c1 {
        [(1.0, 0.0), (0.0, 1.0), (0.625, 0.375), (0.375, 0.625)]
    } else {
        [(1.0, 0.0), (0.0, 1.0), (0.5, 0.5), (0.0, 0.0)]
    };
    let (mut aa, mut ab, mut bb) = (0.0, 0.0, 0.0);
    let mut ap = [0.0f64; 3];
    let mut bp = [0.0f64; 3];
    for (i, texel) in texels.iter().enumerate() {
        let Some(texel) = texel.filter(|t| t[3] >= CMPR_TRANSPARENT_BELOW) else {
            continue;
        };
        let (a, b) = weights[((indices >> (30 - 2 * i)) & 3) as usize];
        aa += a * a;
        ab += a * b;
        bb += b * b;
        for c in 0..3 {
            ap[c] += a * f64::from(texel[c]);
            bp[c] += b * f64::from(texel[c]);
        }
    }
    let determinant = aa * bb - ab * ab;
    if determinant.abs() < 1e-9 {
        return None;
    }
    let solve = |c: usize| {
        let e0 = (bb * ap[c] - ab * bp[c]) / determinant;
        let e1 = (aa * bp[c] - ab * ap[c]) / determinant;
        let clamp = |value: f64| value.round().clamp(0.0, 255.0) as u8;
        (clamp(e0), clamp(e1))
    };
    let [(r0, r1), (g0, g1), (b0, b1)] = [solve(0), solve(1), solve(2)];
    let (fit0, fit1) = (to_rgb565([r0, g0, b0]), to_rgb565([r1, g1, b1]));
    let swapped = (fit0 > fit1) != (c0 > c1);
    Some(if swapped { (fit1, fit0) } else { (fit0, fit1) })
}

fn rgb565_neighbours(code: u16) -> impl Iterator<Item = u16> {
    [(11, 0x1f), (5, 0x3f), (0, 0x1f)]
        .into_iter()
        .flat_map(move |(shift, max): (u16, u16)| {
            let value = (code >> shift) & max;
            [value.checked_sub(1), (value < max).then_some(value + 1)]
                .into_iter()
                .flatten()
                .map(move |next| (code & !(max << shift)) | (next << shift))
        })
}

fn to_rgb565([r, g, b]: [u8; 3]) -> u16 {
    rgb565([r, g, b, 255])
}

fn mean_rgb(colors: &[[u8; 3]]) -> [u8; 3] {
    std::array::from_fn(|c| {
        let mut sum = 0usize;
        for color in colors {
            sum += usize::from(color[c]);
        }
        ((sum + colors.len() / 2) / colors.len()) as u8
    })
}

fn principal_extremes(colors: &[[u8; 3]]) -> [[u8; 3]; 2] {
    let center: [f64; 3] = std::array::from_fn(|c| {
        let mut sum = 0.0f64;
        for color in colors {
            sum += f64::from(color[c]);
        }
        sum / colors.len() as f64
    });
    let mut covariance = [[0.0f64; 3]; 3];
    for color in colors {
        let d: [f64; 3] = std::array::from_fn(|c| f64::from(color[c]) - center[c]);
        for i in 0..3 {
            for j in 0..3 {
                covariance[i][j] += d[i] * d[j];
            }
        }
    }
    let mut axis = [1.0f64, 1.0, 1.0];
    for _ in 0..8 {
        let next: [f64; 3] = std::array::from_fn(|i| (0..3).map(|j| covariance[i][j] * axis[j]).sum());
        let length = (next[0] * next[0] + next[1] * next[1] + next[2] * next[2]).sqrt();
        if length < 1e-9 {
            let flat = mean_rgb(colors);
            return [flat, flat];
        }
        axis = next.map(|v| v / length);
    }
    let project = |color: &[u8; 3]| -> f64 {
        (f64::from(color[0]) - center[0]) * axis[0]
            + (f64::from(color[1]) - center[1]) * axis[1]
            + (f64::from(color[2]) - center[2]) * axis[2]
    };
    let by_projection = |a: &&[u8; 3], b: &&[u8; 3]| project(a).total_cmp(&project(b));
    let low = colors.iter().min_by(by_projection).expect("non-empty opaque colors");
    let high = colors.iter().max_by(by_projection).expect("non-empty opaque colors");
    [*low, *high]
}

type Expand = fn(u8) -> u8;

fn quantize(value: u8, bits: u32, expand: Expand) -> u8 {
    let max = (1u32 << bits) - 1;
    let guess = (u32::from(value) * max + 127) / 255;
    (guess.saturating_sub(1)..=(guess + 1).min(max))
        .map(|code| code as u8)
        .min_by_key(|&code| expand(code).abs_diff(value))
        .expect("candidate range is never empty")
}

fn quantize3(value: u8) -> u8 {
    quantize(value, 3, decode::expand3)
}

fn quantize4(value: u8) -> u8 {
    quantize(value, 4, decode::expand4)
}

fn quantize5(value: u8) -> u8 {
    quantize(value, 5, decode::expand5)
}

fn quantize6(value: u8) -> u8 {
    quantize(value, 6, decode::expand6)
}

#[cfg(test)]
mod tests {
    use super::{EncodeError, Expand, TexelRect, encode, encode_into, encode_over, quantize};
    use crate::decode;
    use crate::format::TextureFormat;

    const DIRECT_FORMATS: [TextureFormat; 7] = [
        TextureFormat::I4,
        TextureFormat::I8,
        TextureFormat::Ia4,
        TextureFormat::Ia8,
        TextureFormat::Rgb565,
        TextureFormat::Rgb5a3,
        TextureFormat::Rgba8,
    ];

    fn decode_direct(data: &[u8], width: u16, height: u16, format: TextureFormat) -> Vec<u8> {
        decode::decode(data, width, height, format, None).expect("decodable test texture")
    }

    fn noise(len: usize, mut state: u32) -> Vec<u8> {
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect()
    }

    #[test]
    fn quantization_picks_nearest_expansion() {
        let expanders: [(u32, Expand); 4] = [
            (3, decode::expand3),
            (4, decode::expand4),
            (5, decode::expand5),
            (6, decode::expand6),
        ];
        for (bits, expand) in expanders {
            for value in 0..=255u8 {
                let best = (0..1u8 << bits)
                    .map(|code| expand(code).abs_diff(value))
                    .min()
                    .expect("non-empty code range");
                let code = quantize(value, bits, expand);
                assert_eq!(expand(code).abs_diff(value), best, "{bits}-bit {value}");
            }
            for code in 0..1u8 << bits {
                assert_eq!(quantize(expand(code), bits, expand), code);
            }
        }
    }

    #[test]
    fn direct_formats_round_trip_all_codes() {
        let cases = [
            (TextureFormat::I4, 32, 16),
            (TextureFormat::I8, 16, 16),
            (TextureFormat::Ia4, 16, 16),
            (TextureFormat::Ia8, 256, 256),
            (TextureFormat::Rgb565, 256, 256),
        ];
        for (format, width, height) in cases {
            let raw: Vec<u8> = match format {
                TextureFormat::I4 | TextureFormat::I8 | TextureFormat::Ia4 => (0..=255).collect(),
                _ => (0..=u16::MAX).flat_map(u16::to_be_bytes).collect(),
            };
            let rgba = decode_direct(&raw, width, height, format);
            let encoded = encode(&rgba, width, height, format, None).expect("valid encode");
            assert_eq!(encoded, raw, "format {format} codes did not round trip");
        }

        let raw: Vec<u8> = (0..=u16::MAX).flat_map(u16::to_be_bytes).collect();
        let rgba = decode_direct(&raw, 256, 256, TextureFormat::Rgb5a3);
        let encoded = encode(&rgba, 256, 256, TextureFormat::Rgb5a3, None).expect("valid RGB5A3");
        assert_eq!(decode_direct(&encoded, 256, 256, TextureFormat::Rgb5a3), rgba);

        let raw = noise(64 * 64 * 4, 0x2545_f491);
        let rgba = decode_direct(&raw, 64, 64, TextureFormat::Rgba8);
        assert_eq!(
            encode(&rgba, 64, 64, TextureFormat::Rgba8, None).expect("valid RGBA8"),
            raw
        );
    }

    #[test]
    fn partial_blocks_round_trip_visible_texels() {
        for (seed, format) in (1u32..).zip(DIRECT_FORMATS) {
            let (width, height) = (13, 7);
            let padded_len = format.data_size(width, height).expect("valid size");
            let raw = noise(padded_len, seed.wrapping_mul(0x9e37_79b9));
            let rgba = decode_direct(&raw, width, height, format);
            let encoded = encode(&rgba, width, height, format, None).expect("valid encode");
            assert_eq!(encoded.len(), padded_len);
            assert_eq!(decode_direct(&encoded, width, height, format), rgba, "{format}");
        }
    }

    #[test]
    fn ci4_ci8_and_ci14x2_round_trip() {
        let palette: Vec<[u8; 4]> = (0..512)
            .map(|i| [i as u8, ((i * 7) & 0xff) as u8, (255 - (i & 0xff)) as u8, 255])
            .collect();

        for (format, width, height) in [
            (TextureFormat::Ci4, 8, 8),
            (TextureFormat::Ci8, 8, 4),
            (TextureFormat::Ci14x2, 4, 4),
        ] {
            let count = usize::from(width) * usize::from(height);
            let rgba: Vec<u8> = (0..count)
                .flat_map(|i| {
                    let idx = match format {
                        TextureFormat::Ci4 => i % 16,
                        TextureFormat::Ci8 => (i * 7) % 256,
                        TextureFormat::Ci14x2 => 260 + i,
                        _ => unreachable!(),
                    };
                    palette[idx]
                })
                .collect();
            let encoded = encode(&rgba, width, height, format, Some(&palette)).expect("valid CI");
            let decoded = decode::decode(&encoded, width, height, format, Some(&palette)).expect("valid CI");
            assert_eq!(decoded, rgba, "format {format}");
        }
    }

    #[test]
    fn encode_into_matches_encode_and_checks_length() {
        let rgba = [200u8, 100, 50, 255].repeat(16);
        let expected = encode(&rgba, 4, 4, TextureFormat::Rgb565, None).expect("valid encode");
        let mut out = vec![0u8; expected.len()];
        encode_into(&rgba, 4, 4, TextureFormat::Rgb565, None, &mut out).expect("valid encode_into");
        assert_eq!(out, expected);

        assert_eq!(
            encode_into(&rgba, 4, 4, TextureFormat::Rgb565, None, &mut [0; 4]),
            Err(EncodeError::OutputLength {
                expected: expected.len(),
                actual: 4,
            })
        );
    }

    #[test]
    fn overwrite_touches_only_blocks_in_dirty_rect() {
        let original = noise(16 * 8 * 2, 0x1234_5678);
        let rgba = [200u8, 10, 10, 255].repeat(16 * 8);
        let dirty = TexelRect {
            x: 5,
            y: 1,
            width: 2,
            height: 2,
        };
        let edited =
            encode_over(&original, &rgba, 16, 8, TextureFormat::Rgb565, None, Some(dirty)).expect("valid overwrite");
        assert_eq!((edited.blocks, edited.changed_blocks), (8, 1));
        assert_eq!(edited.bytes[..32], original[..32]);
        assert_ne!(edited.bytes[32..64], original[32..64]);
        assert_eq!(edited.bytes[64..], original[64..]);
    }

    #[test]
    fn cmpr_blends_with_gamecube_weights() {
        let rgba: Vec<u8> = [255, 0, 159, 95]
            .repeat(4)
            .into_iter()
            .flat_map(|red| [red, 0, 0, 255])
            .collect();
        let encoded = encode(&rgba, 4, 4, TextureFormat::Cmpr, None).expect("valid CMPR");
        assert_eq!(decode_direct(&encoded, 4, 4, TextureFormat::Cmpr), rgba);
    }

    #[test]
    fn rejects_missing_palettes_and_wrong_lengths() {
        for format in [TextureFormat::Ci4, TextureFormat::Ci8, TextureFormat::Ci14x2] {
            for palette in [None, Some(&[][..])] {
                assert_eq!(
                    encode(&[0; 64 * 4], 8, 8, format, palette),
                    Err(EncodeError::MissingPalette(format))
                );
            }
        }
        assert_eq!(
            encode(&[0; 10], 2, 2, TextureFormat::Rgba8, None),
            Err(EncodeError::PixelLength {
                width: 2,
                height: 2,
                expected: 16,
                actual: 10,
            })
        );
    }
}
