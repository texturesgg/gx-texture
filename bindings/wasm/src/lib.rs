//! WebAssembly / JavaScript / TypeScript bindings for [`gx_texture`].

use wasm_bindgen::prelude::*;

/// Raw `GXTexFmt` texture format supported by `gx-texture`.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureFormat {
    /// 4-bit intensity (`GX_TF_I4`, value `0`).
    I4 = 0,
    /// 8-bit intensity (`GX_TF_I8`, value `1`).
    I8 = 1,
    /// 4-bit intensity with 4-bit alpha (`GX_TF_IA4`, value `2`).
    Ia4 = 2,
    /// 8-bit intensity with 8-bit alpha (`GX_TF_IA8`, value `3`).
    Ia8 = 3,
    /// 16-bit RGB565 (`GX_TF_RGB565`, value `4`).
    Rgb565 = 4,
    /// 16-bit RGB555 or ARGB3444 (`GX_TF_RGB5A3`, value `5`).
    Rgb5a3 = 5,
    /// 32-bit RGBA8 (`GX_TF_RGBA8`, value `6`).
    Rgba8 = 6,
    /// 4-bit color-indexed (`GX_TF_C4`, value `8`).
    Ci4 = 8,
    /// 8-bit color-indexed (`GX_TF_C8`, value `9`).
    Ci8 = 9,
    /// 14-bit color-indexed in 16-bit words (`GX_TF_C14X2`, value `10`).
    Ci14x2 = 10,
    /// GameCube DXT1 block compression (`GX_TF_CMPR`, value `14`).
    Cmpr = 14,
}

impl From<TextureFormat> for gx_texture::TextureFormat {
    fn from(value: TextureFormat) -> Self {
        match value {
            TextureFormat::I4 => Self::I4,
            TextureFormat::I8 => Self::I8,
            TextureFormat::Ia4 => Self::Ia4,
            TextureFormat::Ia8 => Self::Ia8,
            TextureFormat::Rgb565 => Self::Rgb565,
            TextureFormat::Rgb5a3 => Self::Rgb5a3,
            TextureFormat::Rgba8 => Self::Rgba8,
            TextureFormat::Ci4 => Self::Ci4,
            TextureFormat::Ci8 => Self::Ci8,
            TextureFormat::Ci14x2 => Self::Ci14x2,
            TextureFormat::Cmpr => Self::Cmpr,
        }
    }
}

/// Raw `GXTlutFmt` palette format supported by `gx-texture`.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteFormat {
    /// 8-bit intensity with 8-bit alpha (`GX_TL_IA8`, value `0`).
    Ia8 = 0,
    /// 16-bit RGB565 (`GX_TL_RGB565`, value `1`).
    Rgb565 = 1,
    /// 16-bit RGB555 or ARGB3444 (`GX_TL_RGB5A3`, value `2`).
    Rgb5a3 = 2,
}

impl From<PaletteFormat> for gx_texture::PaletteFormat {
    fn from(value: PaletteFormat) -> Self {
        match value {
            PaletteFormat::Ia8 => Self::Ia8,
            PaletteFormat::Rgb565 => Self::Rgb565,
            PaletteFormat::Rgb5a3 => Self::Rgb5a3,
        }
    }
}

/// How `I4` and `I8` textures populate the alpha channel when decoded to RGBA8.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntensityAlpha {
    /// Emit opaque alpha (`[i, i, i, 255]`), suitable for image editors and PNG export.
    Opaque = 0,
    /// Replicate intensity into alpha (`[i, i, i, i]`), matching GX hardware sampling.
    Replicate = 1,
}

impl From<IntensityAlpha> for gx_texture::IntensityAlpha {
    fn from(value: IntensityAlpha) -> Self {
        match value {
            IntensityAlpha::Opaque => Self::Opaque,
            IntensityAlpha::Replicate => Self::Replicate,
        }
    }
}

/// Texel dimensions of a single GX storage tile or sub-block.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileSize {
    /// Width of one tile or block in texels.
    pub width: usize,
    /// Height of one tile or block in texels.
    pub height: usize,
}

/// Half-open rectangle of texels (`[x, x + width)` x `[y, y + height)`).
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[wasm_bindgen]
impl TexelRect {
    /// Creates a new texel rectangle.
    #[wasm_bindgen(constructor)]
    pub fn new(x: u16, y: u16, width: u16, height: u16) -> Self {
        Self { x, y, width, height }
    }
}

impl From<&TexelRect> for gx_texture::TexelRect {
    fn from(rect: &TexelRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

/// Texture bytes re-encoded over an original, together with block-change counts.
#[wasm_bindgen]
pub struct TextureOverwrite {
    bytes: Vec<u8>,
    /// Total storage blocks in the image.
    pub blocks: usize,
    /// Number of blocks whose encoded bytes changed.
    #[wasm_bindgen(js_name = changedBlocks)]
    pub changed_blocks: usize,
}

#[wasm_bindgen]
impl TextureOverwrite {
    /// Resulting encoded GX texture bytes.
    #[wasm_bindgen(getter)]
    pub fn bytes(&self) -> Vec<u8> {
        self.bytes.clone()
    }
}

/// A quantized palette (flat RGBA8 bytes) and its big-endian GX TLUT bytes.
#[wasm_bindgen]
pub struct BuiltPalette {
    colors: Vec<u8>,
    tlut_bytes: Vec<u8>,
    /// Number of distinct colors in the palette.
    pub count: usize,
}

#[wasm_bindgen]
impl BuiltPalette {
    /// Decoded RGBA8 colors of the palette (`count * 4` bytes).
    #[wasm_bindgen(getter)]
    pub fn colors(&self) -> Vec<u8> {
        self.colors.clone()
    }

    /// Encoded big-endian 16-bit GX TLUT bytes (`requestedCount * 2` bytes).
    #[wasm_bindgen(getter, js_name = tlutBytes)]
    pub fn tlut_bytes(&self) -> Vec<u8> {
        self.tlut_bytes.clone()
    }
}

fn parse_palette(palette: Option<&[u8]>) -> Result<Option<&[[u8; 4]]>, JsError> {
    let Some(bytes) = palette else {
        return Ok(None);
    };
    if !bytes.len().is_multiple_of(4) {
        return Err(JsError::new(&format!(
            "palette RGBA8 byte length ({}) must be a multiple of 4",
            bytes.len()
        )));
    }
    Ok(Some(bytes.as_chunks::<4>().0))
}

/// Returns the conventional short name of a texture format (for example `"CMPR"`).
#[wasm_bindgen(js_name = textureFormatName)]
pub fn texture_format_name(format: TextureFormat) -> String {
    gx_texture::TextureFormat::from(format).name().to_owned()
}

/// Returns the conventional short name of a palette format (for example `"RGB5A3"`).
#[wasm_bindgen(js_name = paletteFormatName)]
pub fn palette_format_name(format: PaletteFormat) -> String {
    gx_texture::PaletteFormat::from(format).name().to_owned()
}

/// Returns `true` if `format` indexes into a TLUT palette.
#[wasm_bindgen(js_name = isPaletted)]
pub fn is_paletted(format: TextureFormat) -> bool {
    gx_texture::TextureFormat::from(format).is_paletted()
}

/// Returns the maximum palette entries addressable by `format`, or `undefined`.
#[wasm_bindgen(js_name = paletteEntries)]
pub fn palette_entries(format: TextureFormat) -> Option<usize> {
    gx_texture::TextureFormat::from(format).palette_entries()
}

/// Returns the GX storage tile dimensions for `format`.
#[wasm_bindgen(js_name = tileSize)]
pub fn tile_size(format: TextureFormat) -> TileSize {
    let tile = gx_texture::TextureFormat::from(format).tile_size();
    TileSize {
        width: tile.width,
        height: tile.height,
    }
}

/// Returns the smallest independently encoded block dimensions for `format`.
#[wasm_bindgen(js_name = blockSize)]
pub fn block_size(format: TextureFormat) -> TileSize {
    let block = gx_texture::TextureFormat::from(format).block_size();
    TileSize {
        width: block.width,
        height: block.height,
    }
}

/// Returns stored bits per texel for `format`.
#[wasm_bindgen(js_name = bitsPerTexel)]
pub fn bits_per_texel(format: TextureFormat) -> u32 {
    gx_texture::TextureFormat::from(format).bits_per_texel() as u32
}

/// Computes the encoded byte length of a single `width` x `height` mip level.
#[wasm_bindgen(js_name = dataSize)]
pub fn data_size(format: TextureFormat, width: u16, height: u16) -> Result<usize, JsError> {
    gx_texture::TextureFormat::from(format)
        .data_size(width, height)
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Computes the total encoded byte length of a mipmap chain with `levels` mips.
#[wasm_bindgen(js_name = mipmapDataSize)]
pub fn mipmap_data_size(format: TextureFormat, width: u16, height: u16, levels: u8) -> Result<usize, JsError> {
    gx_texture::TextureFormat::from(format)
        .mipmap_data_size(width, height, levels)
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Decodes `count` big-endian 16-bit GX TLUT entries into `count * 4` RGBA8 bytes.
#[wasm_bindgen(js_name = decodePalette)]
pub fn decode_palette(raw: &[u8], format: PaletteFormat, count: u16) -> Result<Vec<u8>, JsError> {
    let entries = gx_texture::decode_palette(raw, format.into(), count).map_err(|e| JsError::new(&e.to_string()))?;
    let mut flat = Vec::with_capacity(entries.len() * 4);
    for entry in entries {
        flat.extend_from_slice(&entry);
    }
    Ok(flat)
}

/// Decodes GX texel bytes into row-major RGBA8 (`width * height * 4` bytes).
#[wasm_bindgen]
pub fn decode(
    raw: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<Vec<u8>>,
    #[wasm_bindgen(js_name = intensityAlpha)] intensity_alpha: Option<IntensityAlpha>,
) -> Result<Vec<u8>, JsError> {
    let pal = parse_palette(palette.as_deref())?;
    let options = gx_texture::DecodeOptions::new().with_intensity_alpha(
        intensity_alpha
            .map(gx_texture::IntensityAlpha::from)
            .unwrap_or(gx_texture::IntensityAlpha::Opaque),
    );
    gx_texture::decode_with(raw, width, height, format.into(), pal, options).map_err(|e| JsError::new(&e.to_string()))
}

/// Encodes row-major RGBA8 pixels (`width * height * 4` bytes) into GX texel bytes.
#[wasm_bindgen]
pub fn encode(
    rgba: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<Vec<u8>>,
) -> Result<Vec<u8>, JsError> {
    let pal = parse_palette(palette.as_deref())?;
    gx_texture::encode(rgba, width, height, format.into(), pal).map_err(|e| JsError::new(&e.to_string()))
}

/// Re-encodes `rgba` over `original`, keeping unchanged storage blocks byte-identical.
#[wasm_bindgen(js_name = encodeOver)]
#[allow(clippy::too_many_arguments)]
pub fn encode_over(
    original: &[u8],
    rgba: &[u8],
    width: u16,
    height: u16,
    format: TextureFormat,
    palette: Option<Vec<u8>>,
    dirty: Option<TexelRect>,
) -> Result<TextureOverwrite, JsError> {
    let pal = parse_palette(palette.as_deref())?;
    let dirty_rect = dirty.as_ref().map(gx_texture::TexelRect::from);
    let overwrite = gx_texture::encode_over(original, rgba, width, height, format.into(), pal, dirty_rect)
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(TextureOverwrite {
        bytes: overwrite.bytes,
        blocks: overwrite.blocks,
        changed_blocks: overwrite.changed_blocks,
    })
}

/// Quantizes row-major RGBA8 pixels into a palette of at most `count` entries.
#[wasm_bindgen(js_name = buildPalette)]
pub fn build_palette(rgba: &[u8], format: PaletteFormat, count: usize) -> Result<BuiltPalette, JsError> {
    let built = gx_texture::build_palette(rgba, format.into(), count).map_err(|e| JsError::new(&e.to_string()))?;
    let count = built.colors.len();
    let mut flat = Vec::with_capacity(count * 4);
    for entry in built.colors {
        flat.extend_from_slice(&entry);
    }
    Ok(BuiltPalette {
        colors: flat,
        tlut_bytes: built.tlut_bytes,
        count,
    })
}
