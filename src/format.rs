//! GameCube and Wii GX texture and TLUT (palette) format definitions.

use std::fmt;

use thiserror::Error;

/// Texel dimensions of a single GX storage tile or sub-block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileSize {
    /// Width of one tile or block in texels.
    pub width: usize,
    /// Height of one tile or block in texels.
    pub height: usize,
}

/// A `GXTexFmt` texture format supported by this codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextureFormat {
    /// 4-bit intensity (`GX_TF_I4`, value `0`).
    I4,
    /// 8-bit intensity (`GX_TF_I8`, value `1`).
    I8,
    /// 4-bit intensity with 4-bit alpha (`GX_TF_IA4`, value `2`).
    Ia4,
    /// 8-bit intensity with 8-bit alpha (`GX_TF_IA8`, value `3`).
    Ia8,
    /// 16-bit RGB565 (`GX_TF_RGB565`, value `4`).
    Rgb565,
    /// 16-bit RGB555 or ARGB3444 (`GX_TF_RGB5A3`, value `5`).
    Rgb5a3,
    /// 32-bit RGBA8 (`GX_TF_RGBA8`, value `6`).
    Rgba8,
    /// 4-bit color-indexed (`GX_TF_C4`, value `8`).
    Ci4,
    /// 8-bit color-indexed (`GX_TF_C8`, value `9`).
    Ci8,
    /// 14-bit color-indexed in 16-bit words (`GX_TF_C14X2`, value `10`).
    Ci14x2,
    /// GameCube DXT1 block compression (`GX_TF_CMPR`, value `14`).
    Cmpr,
}

/// A raw `GXTexFmt` value not supported by this codec.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("GX texture format {0} is not supported")]
pub struct UnsupportedTextureFormat(pub u32);

/// Error returned when a texture's dimensions exceed addressable memory.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("a {width}x{height} {format} image is too large to address")]
pub struct TextureSizeError {
    /// Requested width in texels.
    pub width: u16,
    /// Requested height in texels.
    pub height: u16,
    /// Requested texture format.
    pub format: TextureFormat,
}

impl TextureFormat {
    /// Converts a raw `GXTexFmt` numeric value into a [`TextureFormat`].
    pub const fn from_gx(value: u32) -> Result<Self, UnsupportedTextureFormat> {
        match value {
            0 => Ok(Self::I4),
            1 => Ok(Self::I8),
            2 => Ok(Self::Ia4),
            3 => Ok(Self::Ia8),
            4 => Ok(Self::Rgb565),
            5 => Ok(Self::Rgb5a3),
            6 => Ok(Self::Rgba8),
            8 => Ok(Self::Ci4),
            9 => Ok(Self::Ci8),
            10 => Ok(Self::Ci14x2),
            14 => Ok(Self::Cmpr),
            _ => Err(UnsupportedTextureFormat(value)),
        }
    }

    /// Returns the raw `GXTexFmt` numeric value for this format.
    #[must_use]
    pub const fn to_gx(self) -> u32 {
        match self {
            Self::I4 => 0,
            Self::I8 => 1,
            Self::Ia4 => 2,
            Self::Ia8 => 3,
            Self::Rgb565 => 4,
            Self::Rgb5a3 => 5,
            Self::Rgba8 => 6,
            Self::Ci4 => 8,
            Self::Ci8 => 9,
            Self::Ci14x2 => 10,
            Self::Cmpr => 14,
        }
    }

    /// Returns the conventional short name of this format (for example `"CMPR"`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::I4 => "I4",
            Self::I8 => "I8",
            Self::Ia4 => "IA4",
            Self::Ia8 => "IA8",
            Self::Rgb565 => "RGB565",
            Self::Rgb5a3 => "RGB5A3",
            Self::Rgba8 => "RGBA8",
            Self::Ci4 => "CI4",
            Self::Ci8 => "CI8",
            Self::Ci14x2 => "CI14X2",
            Self::Cmpr => "CMPR",
        }
    }

    /// Returns the maximum number of palette entries addressable by this format,
    /// or `None` for direct (non-paletted) formats.
    #[must_use]
    pub const fn palette_entries(self) -> Option<usize> {
        match self {
            Self::Ci4 => Some(16),
            Self::Ci8 => Some(256),
            Self::Ci14x2 => Some(16_384),
            Self::I4 | Self::I8 | Self::Ia4 | Self::Ia8 | Self::Rgb565 | Self::Rgb5a3 | Self::Rgba8 | Self::Cmpr => {
                None
            }
        }
    }

    /// Returns `true` if this format indexes into a TLUT palette.
    #[must_use]
    pub const fn is_paletted(self) -> bool {
        self.palette_entries().is_some()
    }

    /// Returns the texel dimensions of one GX storage tile.
    ///
    /// GX stores images as a row-major sequence of complete tiles; images whose
    /// dimensions are not multiples of the tile size are padded at the right
    /// and bottom edges.
    #[must_use]
    pub const fn tile_size(self) -> TileSize {
        match self {
            Self::I4 | Self::Ci4 | Self::Cmpr => TileSize { width: 8, height: 8 },
            Self::I8 | Self::Ia4 | Self::Ci8 => TileSize { width: 8, height: 4 },
            Self::Ia8 | Self::Rgb565 | Self::Rgb5a3 | Self::Rgba8 | Self::Ci14x2 => TileSize { width: 4, height: 4 },
        }
    }

    /// Returns the texel dimensions of the smallest independently encoded
    /// storage block.
    ///
    /// This equals [`Self::tile_size`] for every format except
    /// [`TextureFormat::Cmpr`], where each 8x8 tile contains four 4x4
    /// sub-blocks.
    #[must_use]
    pub const fn block_size(self) -> TileSize {
        match self {
            Self::Cmpr => TileSize { width: 4, height: 4 },
            _ => self.tile_size(),
        }
    }

    /// Returns the number of stored bits per texel.
    #[must_use]
    pub const fn bits_per_texel(self) -> u64 {
        match self {
            Self::I4 | Self::Ci4 | Self::Cmpr => 4,
            Self::I8 | Self::Ia4 | Self::Ci8 => 8,
            Self::Ia8 | Self::Rgb565 | Self::Rgb5a3 | Self::Ci14x2 => 16,
            Self::Rgba8 => 32,
        }
    }

    /// Returns the encoded byte length of a single `width` x `height` mip level
    /// in this format, including partial-tile padding.
    pub fn data_size(self, width: u16, height: u16) -> Result<usize, TextureSizeError> {
        let tile = self.tile_size();
        let padded_width = (usize::from(width).div_ceil(tile.width) * tile.width) as u64;
        let padded_height = (usize::from(height).div_ceil(tile.height) * tile.height) as u64;
        // Two padded u16 dimensions at 32 bpp fit comfortably in u64.
        let bytes = padded_width * padded_height * self.bits_per_texel() / 8;
        usize::try_from(bytes).map_err(|_| TextureSizeError {
            width,
            height,
            format: self,
        })
    }

    /// Returns the total encoded byte length of a mipmap chain starting at
    /// `width` x `height` with `levels` mip levels (where `levels == 1` is the
    /// base image only, and `levels == 0` returns `0`).
    pub fn mipmap_data_size(self, width: u16, height: u16, levels: u8) -> Result<usize, TextureSizeError> {
        let mut total = 0usize;
        let mut mip_width = width;
        let mut mip_height = height;
        for _ in 0..levels {
            let level_size = self.data_size(mip_width, mip_height)?;
            total = total.checked_add(level_size).ok_or(TextureSizeError {
                width,
                height,
                format: self,
            })?;
            mip_width = (mip_width / 2).max(1);
            mip_height = (mip_height / 2).max(1);
        }
        Ok(total)
    }
}

impl TryFrom<u32> for TextureFormat {
    type Error = UnsupportedTextureFormat;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_gx(value)
    }
}

impl From<TextureFormat> for u32 {
    fn from(format: TextureFormat) -> Self {
        format.to_gx()
    }
}

impl fmt::Display for TextureFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A `GXTlutFmt` palette format defining how each 16-bit TLUT entry is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PaletteFormat {
    /// 8-bit intensity with 8-bit alpha (`GX_TL_IA8`, value `0`).
    Ia8,
    /// 16-bit RGB565 (`GX_TL_RGB565`, value `1`).
    Rgb565,
    /// 16-bit RGB555 or ARGB3444 (`GX_TL_RGB5A3`, value `2`).
    Rgb5a3,
}

/// A raw `GXTlutFmt` value not supported by this codec.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("palette format {0} is not IA8 (0), RGB565 (1), or RGB5A3 (2)")]
pub struct UnsupportedPaletteFormat(pub u32);

impl PaletteFormat {
    /// Converts a raw `GXTlutFmt` numeric value into a [`PaletteFormat`].
    pub const fn from_gx(value: u32) -> Result<Self, UnsupportedPaletteFormat> {
        match value {
            0 => Ok(Self::Ia8),
            1 => Ok(Self::Rgb565),
            2 => Ok(Self::Rgb5a3),
            _ => Err(UnsupportedPaletteFormat(value)),
        }
    }

    /// Returns the raw `GXTlutFmt` numeric value for this format.
    #[must_use]
    pub const fn to_gx(self) -> u32 {
        match self {
            Self::Ia8 => 0,
            Self::Rgb565 => 1,
            Self::Rgb5a3 => 2,
        }
    }

    /// Returns the conventional short name of this palette format.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ia8 => "IA8",
            Self::Rgb565 => "RGB565",
            Self::Rgb5a3 => "RGB5A3",
        }
    }
}

impl TryFrom<u32> for PaletteFormat {
    type Error = UnsupportedPaletteFormat;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_gx(value)
    }
}

impl From<PaletteFormat> for u32 {
    fn from(format: PaletteFormat) -> Self {
        format.to_gx()
    }
}

impl fmt::Display for PaletteFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::{PaletteFormat, TextureFormat, UnsupportedPaletteFormat, UnsupportedTextureFormat};

    #[test]
    fn formats_round_trip_with_gx_values() {
        let supported: Vec<u32> = (0..32)
            .filter(|&value| match TextureFormat::try_from(value) {
                Ok(format) => {
                    assert_eq!(u32::from(format), value, "GX value mismatch for {format}");
                    assert_eq!(TextureFormat::from_gx(value), Ok(format));
                    assert_eq!(format.to_gx(), value);
                    true
                }
                Err(error) => {
                    assert_eq!(error, UnsupportedTextureFormat(value));
                    false
                }
            })
            .collect();
        assert_eq!(supported, [0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 14]);

        for value in 0..3 {
            let format = PaletteFormat::try_from(value).expect("valid GX TLUT format");
            assert_eq!(u32::from(format), value);
            assert_eq!(format.to_gx(), value);
        }
        assert_eq!(PaletteFormat::try_from(3), Err(UnsupportedPaletteFormat(3)));
    }

    #[test]
    fn mipmap_data_size_sums_levels() {
        // 16x16 RGBA8 = 1024, 8x8 = 256, 4x4 = 64 -> 1344 bytes.
        assert_eq!(TextureFormat::Rgba8.mipmap_data_size(16, 16, 3), Ok(1024 + 256 + 64));
        assert_eq!(TextureFormat::Rgba8.mipmap_data_size(16, 16, 0), Ok(0));
    }
}
