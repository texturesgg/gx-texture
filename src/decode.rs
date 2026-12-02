//! GameCube and Wii GX texel and TLUT decoders.
//!
//! All texture formats decode to row-major RGBA8 (4 bytes per pixel, R, G, B, A
//! order). Channel bit expansion uses hardware bit replication, and `CMPR` uses
//! GameCube GX's 5/8 + 3/8 opaque blend weights.

use thiserror::Error;

use crate::format::{PaletteFormat, TextureFormat, TextureSizeError};

/// How single-channel intensity formats (`I4` and `I8`) populate the alpha
/// channel when decoded to RGBA8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IntensityAlpha {
    /// Emit opaque alpha (`[i, i, i, 255]`), suitable for image editors and PNG
    /// export.
    #[default]
    Opaque,
    /// Replicate intensity into alpha (`[i, i, i, i]`), matching GameCube and
    /// Wii GX hardware sampling.
    Replicate,
}

/// Options controlling how GX texel data is decoded to RGBA8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodeOptions {
    intensity_alpha: IntensityAlpha,
}

impl DecodeOptions {
    /// Creates default decode options ([`IntensityAlpha::Opaque`]).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            intensity_alpha: IntensityAlpha::Opaque,
        }
    }

    /// Sets how `I4` and `I8` textures populate the alpha channel.
    #[must_use]
    pub const fn with_intensity_alpha(mut self, intensity_alpha: IntensityAlpha) -> Self {
        self.intensity_alpha = intensity_alpha;
        self
    }

    /// Returns the configured [`IntensityAlpha`] behavior.
    #[must_use]
    pub const fn intensity_alpha(self) -> IntensityAlpha {
        self.intensity_alpha
    }
}

/// Why GX texel or palette bytes could not be decoded.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// The image dimensions exceed addressable memory.
    #[error(transparent)]
    ImageTooLarge(#[from] TextureSizeError),
    /// The input texel buffer is shorter than the format requires.
    #[error("the texel data is {actual} bytes; the image needs {expected}")]
    DataLength {
        /// Minimum required byte length.
        expected: usize,
        /// Actual input byte length.
        actual: usize,
    },
    /// The caller-provided output buffer does not match the required length.
    #[error("the output buffer is {actual} bytes; the decoded image needs {expected}")]
    OutputLength {
        /// Exact required byte length.
        expected: usize,
        /// Actual output buffer length.
        actual: usize,
    },
    /// The input palette buffer is shorter than the requested entry count.
    #[error("the palette data is {actual} bytes; its entries need {expected}")]
    PaletteLength {
        /// Minimum required byte length.
        expected: usize,
        /// Actual input byte length.
        actual: usize,
    },
    /// A paletted format was decoded without providing a palette.
    #[error("paletted format {0} needs a palette")]
    MissingPalette(TextureFormat),
}

/// Decodes GX texel data to row-major RGBA8 (`width * height * 4` bytes) using
/// default [`DecodeOptions`].
///
/// `raw` may be longer than the image; only the first
/// [`TextureFormat::data_size`] bytes are read. Paletted formats (`CI4`, `CI8`,
/// `CI14X2`) require a decoded `palette` (see [`decode_palette`]); other
/// formats ignore it. Any texel index past the end of `palette` decodes as
/// transparent black (`[0, 0, 0, 0]`).
pub fn decode(
    raw: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<&[[u8; 4]]>,
) -> Result<Vec<u8>, DecodeError> {
    decode_with(raw, width, height, format, palette, DecodeOptions::new())
}

/// Decodes GX texel data to row-major RGBA8 using explicit [`DecodeOptions`].
pub fn decode_with(
    raw: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<&[[u8; 4]]>,
    options: DecodeOptions,
) -> Result<Vec<u8>, DecodeError> {
    let out_len = rgba_byte_len(width, height, format)?;
    let mut out = vec![0u8; out_len];
    decode_into(raw, width, height, format, palette, options, &mut out)?;
    Ok(out)
}

/// Decodes GX texel data into a caller-provided RGBA8 buffer (`out.len()` must
/// equal `width * height * 4`).
pub fn decode_into(
    raw: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<&[[u8; 4]]>,
    options: DecodeOptions,
    out: &mut [u8],
) -> Result<(), DecodeError> {
    let expected_out = rgba_byte_len(width, height, format)?;
    if out.len() != expected_out {
        return Err(DecodeError::OutputLength {
            expected: expected_out,
            actual: out.len(),
        });
    }
    let expected_in = format.data_size(width, height)?;
    let raw = raw.get(..expected_in).ok_or(DecodeError::DataLength {
        expected: expected_in,
        actual: raw.len(),
    })?;
    decode_unchecked_into(
        raw,
        usize::from(width),
        usize::from(height),
        format,
        palette,
        options,
        out,
    )
    .ok_or(DecodeError::MissingPalette(format))
}

/// Decodes `count` big-endian 16-bit TLUT entries in `format` to RGBA8 colors.
pub fn decode_palette(raw: &[u8], format: PaletteFormat, count: u16) -> Result<Vec<[u8; 4]>, DecodeError> {
    let mut out = vec![[0u8; 4]; usize::from(count)];
    decode_palette_into(raw, format, &mut out)?;
    Ok(out)
}

/// Decodes `out.len()` big-endian 16-bit TLUT entries in `format` into `out`.
pub fn decode_palette_into(raw: &[u8], format: PaletteFormat, out: &mut [[u8; 4]]) -> Result<(), DecodeError> {
    let expected = out.len().saturating_mul(2);
    let raw = raw.get(..expected).ok_or(DecodeError::PaletteLength {
        expected,
        actual: raw.len(),
    })?;
    let pairs = raw.as_chunks::<2>().0;
    for (dst, &entry) in out.iter_mut().zip(pairs) {
        *dst = decode_palette_entry(u16::from_be_bytes(entry), format);
    }
    Ok(())
}

/// Decodes into `out` when `raw` and `out` have already been validated.
/// Returns `None` if a paletted format was given `palette == None`.
pub(crate) fn decode_unchecked_into(
    raw: &[u8],
    width: usize,
    height: usize,
    format: TextureFormat,
    palette: Option<&[[u8; 4]]>,
    options: DecodeOptions,
    out: &mut [u8],
) -> Option<()> {
    let replicate = options.intensity_alpha == IntensityAlpha::Replicate;
    match format {
        TextureFormat::I4 => decode_i4(raw, width, height, replicate, out),
        TextureFormat::I8 => decode_i8(raw, width, height, replicate, out),
        TextureFormat::Ia4 => decode_ia4(raw, width, height, out),
        TextureFormat::Ia8 => decode_ia8(raw, width, height, out),
        TextureFormat::Rgb565 => decode_rgb565(raw, width, height, out),
        TextureFormat::Rgb5a3 => decode_rgb5a3(raw, width, height, out),
        TextureFormat::Rgba8 => decode_rgba8(raw, width, height, out),
        TextureFormat::Ci4 => decode_ci4(raw, palette?, width, height, out),
        TextureFormat::Ci8 => decode_ci8(raw, palette?, width, height, out),
        TextureFormat::Ci14x2 => decode_ci14x2(raw, palette?, width, height, out),
        TextureFormat::Cmpr => decode_cmpr(raw, width, height, out),
    }
    Some(())
}

/// Decodes a single 16-bit TLUT entry to RGBA8.
pub(crate) fn decode_palette_entry(entry: u16, format: PaletteFormat) -> [u8; 4] {
    match format {
        PaletteFormat::Ia8 => {
            let intensity = (entry & 0x00ff) as u8;
            let alpha = (entry >> 8) as u8;
            [intensity, intensity, intensity, alpha]
        }
        PaletteFormat::Rgb565 => decode_rgb565_pixel(entry),
        PaletteFormat::Rgb5a3 => decode_rgb5a3_pixel(entry),
    }
}

/// Expands a 3-bit channel to 8 bits via bit replication.
#[inline]
pub(crate) const fn expand3(v: u8) -> u8 {
    (v << 5) | (v << 2) | (v >> 1)
}

/// Expands a 4-bit channel to 8 bits via bit replication.
#[inline]
pub(crate) const fn expand4(v: u8) -> u8 {
    (v << 4) | v
}

/// Expands a 5-bit channel to 8 bits via bit replication.
#[inline]
pub(crate) const fn expand5(v: u8) -> u8 {
    (v << 3) | (v >> 2)
}

/// Expands a 6-bit channel to 8 bits via bit replication.
#[inline]
pub(crate) const fn expand6(v: u8) -> u8 {
    (v << 2) | (v >> 4)
}

/// Decodes a 16-bit RGB565 texel (`RRRRRGGGGGGBBBBB`) to RGBA8.
#[inline]
pub(crate) const fn decode_rgb565_pixel(pixel: u16) -> [u8; 4] {
    [
        expand5(((pixel >> 11) & 0x1f) as u8),
        expand6(((pixel >> 5) & 0x3f) as u8),
        expand5((pixel & 0x1f) as u8),
        255,
    ]
}

/// Decodes a 16-bit RGB5A3 texel (`1RRRRRGGGGGBBBBB` or `0AAARRRRGGGGBBBB`)
/// to RGBA8.
#[inline]
pub(crate) const fn decode_rgb5a3_pixel(pixel: u16) -> [u8; 4] {
    if pixel & 0x8000 != 0 {
        [
            expand5(((pixel >> 10) & 0x1f) as u8),
            expand5(((pixel >> 5) & 0x1f) as u8),
            expand5((pixel & 0x1f) as u8),
            255,
        ]
    } else {
        [
            expand4(((pixel >> 8) & 0x0f) as u8),
            expand4(((pixel >> 4) & 0x0f) as u8),
            expand4((pixel & 0x0f) as u8),
            expand3(((pixel >> 12) & 0x07) as u8),
        ]
    }
}

/// Computes the four-color palette for a CMPR 4x4 sub-block from its two
/// RGB565 endpoints.
///
/// When `c0 > c1`, all four entries are opaque and the two intermediates use
/// GX's 5/8 + 3/8 hardware blend. Otherwise entry 2 is the 1/2 + 1/2 average
/// and entry 3 is that average with zero alpha.
pub(crate) fn cmpr_palette(c0: u16, c1: u16) -> [[u8; 4]; 4] {
    let p0 = decode_rgb565_pixel(c0);
    let p1 = decode_rgb565_pixel(c1);
    let blend = |w0: u32, w1: u32, shift: u32| -> [u8; 4] {
        [
            ((w0 * u32::from(p0[0]) + w1 * u32::from(p1[0])) >> shift) as u8,
            ((w0 * u32::from(p0[1]) + w1 * u32::from(p1[1])) >> shift) as u8,
            ((w0 * u32::from(p0[2]) + w1 * u32::from(p1[2])) >> shift) as u8,
            255,
        ]
    };
    if c0 > c1 {
        [p0, p1, blend(5, 3, 3), blend(3, 5, 3)]
    } else {
        let avg = blend(1, 1, 1);
        [p0, p1, avg, [avg[0], avg[1], avg[2], 0]]
    }
}

fn rgba_byte_len(width: u16, height: u16, format: TextureFormat) -> Result<usize, DecodeError> {
    usize::from(width)
        .checked_mul(usize::from(height))
        .and_then(|texels| texels.checked_mul(4))
        .ok_or(DecodeError::ImageTooLarge(TextureSizeError { width, height, format }))
}

#[inline]
fn write_pixel(out: &mut [u8], width: usize, x: usize, y: usize, rgba: [u8; 4]) {
    let offset = (y * width + x) * 4;
    out[offset..offset + 4].copy_from_slice(&rgba);
}

fn decode_i4(data: &[u8], width: usize, height: usize, replicate_alpha: bool, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(8) {
        for tile_x in (0..width).step_by(8) {
            for row in 0..8 {
                let y = tile_y + row;
                for col in (0..8).step_by(2) {
                    let byte = data[cursor];
                    cursor += 1;
                    if y >= height {
                        continue;
                    }
                    let x0 = tile_x + col;
                    if x0 < width {
                        let i = expand4(byte >> 4);
                        let a = if replicate_alpha { i } else { 255 };
                        write_pixel(out, width, x0, y, [i, i, i, a]);
                    }
                    let x1 = x0 + 1;
                    if x1 < width {
                        let i = expand4(byte & 0x0f);
                        let a = if replicate_alpha { i } else { 255 };
                        write_pixel(out, width, x1, y, [i, i, i, a]);
                    }
                }
            }
        }
    }
}

fn decode_i8(data: &[u8], width: usize, height: usize, replicate_alpha: bool, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(8) {
            for row in 0..4 {
                let y = tile_y + row;
                for col in 0..8 {
                    let i = data[cursor];
                    cursor += 1;
                    let x = tile_x + col;
                    if y < height && x < width {
                        let a = if replicate_alpha { i } else { 255 };
                        write_pixel(out, width, x, y, [i, i, i, a]);
                    }
                }
            }
        }
    }
}

fn decode_ia4(data: &[u8], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(8) {
            for row in 0..4 {
                let y = tile_y + row;
                for col in 0..8 {
                    let byte = data[cursor];
                    cursor += 1;
                    let x = tile_x + col;
                    if y < height && x < width {
                        let i = expand4(byte & 0x0f);
                        let a = expand4(byte >> 4);
                        write_pixel(out, width, x, y, [i, i, i, a]);
                    }
                }
            }
        }
    }
}

fn decode_ia8(data: &[u8], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(4) {
            for row in 0..4 {
                let y = tile_y + row;
                for col in 0..4 {
                    let a = data[cursor];
                    let i = data[cursor + 1];
                    cursor += 2;
                    let x = tile_x + col;
                    if y < height && x < width {
                        write_pixel(out, width, x, y, [i, i, i, a]);
                    }
                }
            }
        }
    }
}

fn decode_rgb565(data: &[u8], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(4) {
            for row in 0..4 {
                let y = tile_y + row;
                for col in 0..4 {
                    let pixel = u16::from_be_bytes([data[cursor], data[cursor + 1]]);
                    cursor += 2;
                    let x = tile_x + col;
                    if y < height && x < width {
                        write_pixel(out, width, x, y, decode_rgb565_pixel(pixel));
                    }
                }
            }
        }
    }
}

fn decode_rgb5a3(data: &[u8], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(4) {
            for row in 0..4 {
                let y = tile_y + row;
                for col in 0..4 {
                    let pixel = u16::from_be_bytes([data[cursor], data[cursor + 1]]);
                    cursor += 2;
                    let x = tile_x + col;
                    if y < height && x < width {
                        write_pixel(out, width, x, y, decode_rgb5a3_pixel(pixel));
                    }
                }
            }
        }
    }
}

fn decode_rgba8(data: &[u8], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(4) {
            let ar = &data[cursor..cursor + 32];
            let gb = &data[cursor + 32..cursor + 64];
            cursor += 64;
            for row in 0..4 {
                let y = tile_y + row;
                if y >= height {
                    continue;
                }
                for col in 0..4 {
                    let x = tile_x + col;
                    if x >= width {
                        continue;
                    }
                    let pair = (row * 4 + col) * 2;
                    write_pixel(out, width, x, y, [ar[pair + 1], gb[pair], gb[pair + 1], ar[pair]]);
                }
            }
        }
    }
}

fn decode_ci4(data: &[u8], palette: &[[u8; 4]], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(8) {
        for tile_x in (0..width).step_by(8) {
            for row in 0..8 {
                let y = tile_y + row;
                for col in (0..8).step_by(2) {
                    let byte = data[cursor];
                    cursor += 1;
                    if y >= height {
                        continue;
                    }
                    let x0 = tile_x + col;
                    if x0 < width {
                        let color = palette.get(usize::from(byte >> 4)).copied().unwrap_or([0, 0, 0, 0]);
                        write_pixel(out, width, x0, y, color);
                    }
                    let x1 = x0 + 1;
                    if x1 < width {
                        let color = palette.get(usize::from(byte & 0x0f)).copied().unwrap_or([0, 0, 0, 0]);
                        write_pixel(out, width, x1, y, color);
                    }
                }
            }
        }
    }
}

fn decode_ci8(data: &[u8], palette: &[[u8; 4]], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(8) {
            for row in 0..4 {
                let y = tile_y + row;
                for col in 0..8 {
                    let index = usize::from(data[cursor]);
                    cursor += 1;
                    let x = tile_x + col;
                    if y < height && x < width {
                        let color = palette.get(index).copied().unwrap_or([0, 0, 0, 0]);
                        write_pixel(out, width, x, y, color);
                    }
                }
            }
        }
    }
}

fn decode_ci14x2(data: &[u8], palette: &[[u8; 4]], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(4) {
        for tile_x in (0..width).step_by(4) {
            for row in 0..4 {
                let y = tile_y + row;
                for col in 0..4 {
                    let raw = u16::from_be_bytes([data[cursor], data[cursor + 1]]);
                    cursor += 2;
                    let x = tile_x + col;
                    if y < height && x < width {
                        let index = usize::from(raw & 0x3fff);
                        let color = palette.get(index).copied().unwrap_or([0, 0, 0, 0]);
                        write_pixel(out, width, x, y, color);
                    }
                }
            }
        }
    }
}

fn decode_cmpr(data: &[u8], width: usize, height: usize, out: &mut [u8]) {
    let mut cursor = 0;
    for tile_y in (0..height).step_by(8) {
        for tile_x in (0..width).step_by(8) {
            for sub_y in (0..8).step_by(4) {
                for sub_x in (0..8).step_by(4) {
                    let c0 = u16::from_be_bytes([data[cursor], data[cursor + 1]]);
                    let c1 = u16::from_be_bytes([data[cursor + 2], data[cursor + 3]]);
                    let palette = cmpr_palette(c0, c1);
                    for row in 0..4 {
                        let y = tile_y + sub_y + row;
                        if y >= height {
                            continue;
                        }
                        let row_bits = data[cursor + 4 + row];
                        for col in 0..4 {
                            let x = tile_x + sub_x + col;
                            if x >= width {
                                continue;
                            }
                            let selector = usize::from((row_bits >> (6 - col * 2)) & 0x03);
                            write_pixel(out, width, x, y, palette[selector]);
                        }
                    }
                    cursor += 8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DecodeError, DecodeOptions, IntensityAlpha, decode, decode_into, decode_palette, decode_with};
    use crate::format::{PaletteFormat, TextureFormat};

    #[test]
    fn decode_validates_inputs() {
        assert!(decode(&[0; 32], 8, 8, TextureFormat::I4, None).is_ok());
        // Trailing bytes past the image are ignored.
        assert!(decode(&[0; 40], 8, 8, TextureFormat::I4, None).is_ok());
        assert_eq!(
            decode(&[0; 31], 8, 8, TextureFormat::I4, None),
            Err(DecodeError::DataLength {
                expected: 32,
                actual: 31,
            })
        );
        assert_eq!(
            decode(&[0; 32], 8, 8, TextureFormat::Ci4, None),
            Err(DecodeError::MissingPalette(TextureFormat::Ci4))
        );
        assert_eq!(
            decode_into(
                &[0; 32],
                8,
                8,
                TextureFormat::I4,
                None,
                DecodeOptions::new(),
                &mut [0; 4]
            ),
            Err(DecodeError::OutputLength {
                expected: 8 * 8 * 4,
                actual: 4,
            })
        );
        assert_eq!(
            decode_palette(&[0; 3], PaletteFormat::Rgb565, 2),
            Err(DecodeError::PaletteLength { expected: 4, actual: 3 })
        );
        assert_eq!(
            decode_palette(&[0x80, 0x40, 0xf8, 0x00], PaletteFormat::Ia8, 1),
            Ok(vec![[0x40, 0x40, 0x40, 0x80]])
        );
    }

    #[test]
    fn intensity_alpha_supports_opaque_and_replicate() {
        let mut raw = [0u8; 32];
        raw[0] = 0x50;
        let opaque = decode(&raw, 8, 8, TextureFormat::I4, None).expect("valid I4");
        assert_eq!(&opaque[..4], &[0x55, 0x55, 0x55, 255]);

        let replicated = decode_with(
            &raw,
            8,
            8,
            TextureFormat::I4,
            None,
            DecodeOptions::new().with_intensity_alpha(IntensityAlpha::Replicate),
        )
        .expect("valid I4");
        assert_eq!(&replicated[..4], &[0x55, 0x55, 0x55, 0x55]);
    }

    #[test]
    fn out_of_range_palette_indices_decode_as_transparent_black() {
        let palette = [[10, 20, 30, 255], [40, 50, 60, 255]];

        let mut ci8 = [0u8; 32];
        ci8[..2].copy_from_slice(&[1, 2]);
        let rgba = decode(&ci8, 8, 4, TextureFormat::Ci8, Some(&palette)).expect("valid CI8");
        assert_eq!(&rgba[..8], &[40, 50, 60, 255, 0, 0, 0, 0]);

        let mut ci4 = [0u8; 32];
        ci4[0] = 0x1f;
        let rgba = decode(&ci4, 8, 8, TextureFormat::Ci4, Some(&palette)).expect("valid CI4");
        assert_eq!(&rgba[..8], &[40, 50, 60, 255, 0, 0, 0, 0]);

        let mut ci14 = [0u8; 32];
        // High 2 bits are masked off; index 1 is valid, index 2 is out of range.
        ci14[0..2].copy_from_slice(&0xc001u16.to_be_bytes());
        ci14[2..4].copy_from_slice(&0x0002u16.to_be_bytes());
        let rgba = decode(&ci14, 4, 4, TextureFormat::Ci14x2, Some(&palette)).expect("valid CI14X2");
        assert_eq!(&rgba[..8], &[40, 50, 60, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn rgb5a3_expands_channels_by_bit_replication() {
        let mut data = [0u8; 32];
        data[0..2].copy_from_slice(&0x2123u16.to_be_bytes());
        data[2..4].copy_from_slice(&(0x8000u16 | (1 << 10) | (16 << 5) | 31).to_be_bytes());
        let rgba = decode(&data, 4, 4, TextureFormat::Rgb5a3, None).expect("valid RGB5A3");
        assert_eq!(&rgba[0..4], &[0x11, 0x22, 0x33, 73]);
        assert_eq!(&rgba[4..8], &[8, 132, 255, 255]);
    }

    #[test]
    fn cmpr_blends_with_gamecube_weights() {
        let mut data = [0u8; 32];
        // Opaque mode (c0 > c1): 5/8 and 3/8 blends.
        data[0..2].copy_from_slice(&0xf800u16.to_be_bytes());
        data[2..4].copy_from_slice(&0x0000u16.to_be_bytes());
        data[4] = 0b00_01_10_11;
        let rgba = decode(&data, 8, 8, TextureFormat::Cmpr, None).expect("valid CMPR");
        let reds: Vec<u8> = rgba[0..16].chunks(4).map(|texel| texel[0]).collect();
        assert_eq!(reds, [255, 0, 159, 95]);

        // Transparent mode (c0 <= c1): entry 3 is average with alpha 0.
        data[0..2].copy_from_slice(&0x0000u16.to_be_bytes());
        data[2..4].copy_from_slice(&0xf800u16.to_be_bytes());
        let rgba = decode(&data, 8, 8, TextureFormat::Cmpr, None).expect("valid CMPR");
        assert_eq!(&rgba[8..12], &[127, 0, 0, 255]);
        assert_eq!(&rgba[12..16], &[127, 0, 0, 0]);
    }
}
