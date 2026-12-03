//! C99 / C++17 FFI implementation for [`crate`] (`gx-texture`).
//!
//! Enabled via the opt-in `c-api` feature. Pure C/C++ hosts link the prebuilt
//! `gx-texture-c` (`bindings/c`) static/shared library; Rust-bundling hosts
//! can enable `features = ["c-api"]` and invoke [`crate::export_c_api!`] in
//! their staticlib crate so all `gx_texture_*` and `gx_palette_*` symbols are
//! exported cleanly with zero boilerplate.
//!
//! All public symbols follow the declarations in `include/gx_texture.h`. Every
//! FFI entry point catches panics before crossing the C boundary and writes
//! exclusively into caller-owned buffers.

use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::slice;

pub use crate::C_HEADER;
use crate::{
    DecodeError, DecodeOptions, EncodeError, IntensityAlpha, MAX_PALETTE_ENTRIES, PaletteError, PaletteFormat,
    TexelRect, TextureFormat,
};

/// Raw `GXTexFmt` numeric format identifier.
pub type GxTextureFormat = u32;
/// Raw `GXTlutFmt` numeric palette format identifier.
pub type GxPaletteFormat = u32;
/// Alpha behavior for single-channel intensity formats (`I4`, `I8`).
pub type GxIntensityAlpha = u32;
/// Result code returned by `gx_texture_*` functions (`0` = OK).
pub type GxTextureResult = i32;

/// Operation succeeded.
pub const GX_TEXTURE_OK: GxTextureResult = 0;
/// A required pointer argument was `NULL`.
pub const GX_TEXTURE_ERR_NULL_POINTER: GxTextureResult = -1;
/// Texture format value is not a supported `GXTexFmt`.
pub const GX_TEXTURE_ERR_UNSUPPORTED_TEXTURE_FORMAT: GxTextureResult = -2;
/// Palette format value is not a supported `GXTlutFmt`.
pub const GX_TEXTURE_ERR_UNSUPPORTED_PALETTE_FORMAT: GxTextureResult = -3;
/// An option struct size or enum field had an invalid value.
pub const GX_TEXTURE_ERR_INVALID_OPTION: GxTextureResult = -4;
/// Image dimensions exceed addressable memory.
pub const GX_TEXTURE_ERR_IMAGE_TOO_LARGE: GxTextureResult = -5;
/// Input texel buffer is shorter than required.
pub const GX_TEXTURE_ERR_DATA_LENGTH: GxTextureResult = -6;
/// Caller-provided output buffer has the wrong byte length.
pub const GX_TEXTURE_ERR_OUTPUT_LENGTH: GxTextureResult = -7;
/// Input palette buffer is shorter than required.
pub const GX_TEXTURE_ERR_PALETTE_LENGTH: GxTextureResult = -8;
/// Paletted texture format was used without a palette.
pub const GX_TEXTURE_ERR_MISSING_PALETTE: GxTextureResult = -9;
/// Input RGBA8 pixel buffer length does not equal `width * height * 4`.
pub const GX_TEXTURE_ERR_PIXEL_LENGTH: GxTextureResult = -10;
/// `original` texture buffer passed to `gx_texture_encode_over` has the wrong length.
pub const GX_TEXTURE_ERR_ORIGINAL_LENGTH: GxTextureResult = -11;
/// Requested a zero-entry palette.
pub const GX_TEXTURE_ERR_EMPTY_PALETTE: GxTextureResult = -12;
/// Requested more than `GX_TEXTURE_MAX_PALETTE_ENTRIES` entries.
pub const GX_TEXTURE_ERR_TOO_MANY_PALETTE_ENTRIES: GxTextureResult = -13;
/// Input RGBA8 buffer contained fewer than 4 bytes (no complete pixel).
pub const GX_TEXTURE_ERR_NO_PIXELS: GxTextureResult = -14;
/// Unexpected internal error (panic caught at FFI boundary).
pub const GX_TEXTURE_ERR_INTERNAL: GxTextureResult = -15;

const GX_INTENSITY_ALPHA_OPAQUE: GxIntensityAlpha = 0;
const GX_INTENSITY_ALPHA_REPLICATE: GxIntensityAlpha = 1;

/// Texel dimensions of a single GX storage tile or sub-block.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GxTileSize {
    /// Width of one tile or block in texels.
    pub width: usize,
    /// Height of one tile or block in texels.
    pub height: usize,
}

/// Options controlling how GX texel data is decoded to RGBA8.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GxDecodeOptions {
    /// Must equal `sizeof(GxDecodeOptions)`.
    pub struct_size: usize,
    /// Alpha behavior for `I4` and `I8` (`GX_INTENSITY_ALPHA_*`).
    pub intensity_alpha: GxIntensityAlpha,
}

/// Half-open rectangle of texels (`[x, x + width)` x `[y, y + height)`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GxTexelRect {
    /// Left edge in texels.
    pub x: u16,
    /// Top edge in texels.
    pub y: u16,
    /// Width in texels.
    pub width: u16,
    /// Height in texels.
    pub height: u16,
}

/// Block statistics written by [`encode_over`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GxOverwriteStats {
    /// Total storage blocks in the image.
    pub blocks: usize,
    /// Number of blocks whose encoded bytes changed.
    pub changed_blocks: usize,
}

const VERSION_CSTR: &CStr = match CStr::from_bytes_with_nul(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()) {
    Ok(s) => s,
    Err(_) => unreachable!(),
};

fn ffi_guard(f: impl FnOnce() -> Result<(), GxTextureResult>) -> GxTextureResult {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => GX_TEXTURE_OK,
        Ok(Err(code)) => code,
        Err(_) => GX_TEXTURE_ERR_INTERNAL,
    }
}

fn parse_texture_format(format: GxTextureFormat) -> Result<TextureFormat, GxTextureResult> {
    TextureFormat::from_gx(format).map_err(|_| GX_TEXTURE_ERR_UNSUPPORTED_TEXTURE_FORMAT)
}

fn parse_palette_format(format: GxPaletteFormat) -> Result<PaletteFormat, GxTextureResult> {
    PaletteFormat::from_gx(format).map_err(|_| GX_TEXTURE_ERR_UNSUPPORTED_PALETTE_FORMAT)
}

fn map_decode_error(error: DecodeError) -> GxTextureResult {
    match error {
        DecodeError::ImageTooLarge(_) => GX_TEXTURE_ERR_IMAGE_TOO_LARGE,
        DecodeError::DataLength { .. } => GX_TEXTURE_ERR_DATA_LENGTH,
        DecodeError::OutputLength { .. } => GX_TEXTURE_ERR_OUTPUT_LENGTH,
        DecodeError::PaletteLength { .. } => GX_TEXTURE_ERR_PALETTE_LENGTH,
        DecodeError::MissingPalette(_) => GX_TEXTURE_ERR_MISSING_PALETTE,
    }
}

fn map_encode_error(error: EncodeError) -> GxTextureResult {
    match error {
        EncodeError::PixelLength { .. } => GX_TEXTURE_ERR_PIXEL_LENGTH,
        EncodeError::OriginalLength { .. } => GX_TEXTURE_ERR_ORIGINAL_LENGTH,
        EncodeError::OutputLength { .. } => GX_TEXTURE_ERR_OUTPUT_LENGTH,
        EncodeError::MissingPalette(_) => GX_TEXTURE_ERR_MISSING_PALETTE,
        EncodeError::ImageTooLarge(_) => GX_TEXTURE_ERR_IMAGE_TOO_LARGE,
    }
}

fn map_palette_error(error: PaletteError) -> GxTextureResult {
    match error {
        PaletteError::Empty => GX_TEXTURE_ERR_EMPTY_PALETTE,
        PaletteError::TooManyEntries { .. } => GX_TEXTURE_ERR_TOO_MANY_PALETTE_ENTRIES,
        PaletteError::NoPixels => GX_TEXTURE_ERR_NO_PIXELS,
    }
}

/// # Safety
/// If `ptr` is non-null and `len > 0`, `ptr` must point to `len` readable bytes
/// valid for the duration of the returned slice.
unsafe fn byte_slice<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], GxTextureResult> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(GX_TEXTURE_ERR_NULL_POINTER);
    }
    if len > isize::MAX as usize {
        return Err(GX_TEXTURE_ERR_DATA_LENGTH);
    }
    // SAFETY: Caller guarantees `ptr` is valid for `len` readable bytes and we checked non-null and bounds.
    Ok(unsafe { slice::from_raw_parts(ptr, len) })
}

/// # Safety
/// If `ptr` is non-null and `len > 0`, `ptr` must point to `len` writable,
/// non-aliased bytes valid for the duration of the returned slice.
unsafe fn byte_slice_mut<'a>(ptr: *mut u8, len: usize) -> Result<&'a mut [u8], GxTextureResult> {
    if len == 0 {
        return Ok(&mut []);
    }
    if ptr.is_null() {
        return Err(GX_TEXTURE_ERR_NULL_POINTER);
    }
    if len > isize::MAX as usize {
        return Err(GX_TEXTURE_ERR_OUTPUT_LENGTH);
    }
    // SAFETY: Caller guarantees `ptr` is valid for `len` writable non-aliased bytes.
    Ok(unsafe { slice::from_raw_parts_mut(ptr, len) })
}

/// # Safety
/// If `ptr` is non-null and `entries > 0`, `ptr` must point to `entries * 4`
/// readable bytes valid for the duration of the returned slice.
unsafe fn optional_palette_slice<'a>(ptr: *const u8, entries: usize) -> Result<Option<&'a [[u8; 4]]>, GxTextureResult> {
    if ptr.is_null() {
        return if entries == 0 {
            Ok(None)
        } else {
            Err(GX_TEXTURE_ERR_NULL_POINTER)
        };
    }
    let byte_len = entries.checked_mul(4).ok_or(GX_TEXTURE_ERR_PALETTE_LENGTH)?;
    if byte_len > isize::MAX as usize {
        return Err(GX_TEXTURE_ERR_PALETTE_LENGTH);
    }
    if entries == 0 {
        return Ok(Some(&[]));
    }
    // SAFETY: `[u8; 4]` has alignment 1 (same as `u8`), `ptr` is non-null, and caller guarantees `entries * 4` bytes.
    Ok(Some(unsafe { slice::from_raw_parts(ptr.cast::<[u8; 4]>(), entries) }))
}

/// # Safety
/// If `options` is non-null, it must point to a valid, properly aligned `GxDecodeOptions`.
unsafe fn parse_decode_options(options: *const GxDecodeOptions) -> Result<DecodeOptions, GxTextureResult> {
    if options.is_null() {
        return Ok(DecodeOptions::new());
    }
    // SAFETY: Caller guarantees `options` is valid for reading when non-null.
    let opts = unsafe { *options };
    if opts.struct_size != size_of::<GxDecodeOptions>() {
        return Err(GX_TEXTURE_ERR_INVALID_OPTION);
    }
    let intensity_alpha = match opts.intensity_alpha {
        GX_INTENSITY_ALPHA_OPAQUE => IntensityAlpha::Opaque,
        GX_INTENSITY_ALPHA_REPLICATE => IntensityAlpha::Replicate,
        _ => return Err(GX_TEXTURE_ERR_INVALID_OPTION),
    };
    Ok(DecodeOptions::new().with_intensity_alpha(intensity_alpha))
}

/// Returns the library version string (static lifetime, NUL-terminated).
pub extern "C" fn version_string() -> *const c_char {
    VERSION_CSTR.as_ptr()
}

/// Returns a static NUL-terminated description for a [`GxTextureResult`] code.
pub extern "C" fn result_string(result: GxTextureResult) -> *const c_char {
    let text = match result {
        GX_TEXTURE_OK => c"ok",
        GX_TEXTURE_ERR_NULL_POINTER => c"null pointer argument",
        GX_TEXTURE_ERR_UNSUPPORTED_TEXTURE_FORMAT => c"unsupported GX texture format",
        GX_TEXTURE_ERR_UNSUPPORTED_PALETTE_FORMAT => c"unsupported GX palette format",
        GX_TEXTURE_ERR_INVALID_OPTION => c"invalid option value or struct_size",
        GX_TEXTURE_ERR_IMAGE_TOO_LARGE => c"image dimensions exceed addressable memory",
        GX_TEXTURE_ERR_DATA_LENGTH => c"input texel buffer is shorter than required",
        GX_TEXTURE_ERR_OUTPUT_LENGTH => c"output buffer length does not match required size",
        GX_TEXTURE_ERR_PALETTE_LENGTH => c"input palette buffer is shorter than required",
        GX_TEXTURE_ERR_MISSING_PALETTE => c"paletted format requires a palette",
        GX_TEXTURE_ERR_PIXEL_LENGTH => c"input RGBA8 buffer length does not match width * height * 4",
        GX_TEXTURE_ERR_ORIGINAL_LENGTH => c"original texture buffer length does not match format size",
        GX_TEXTURE_ERR_EMPTY_PALETTE => c"palette requires at least one entry",
        GX_TEXTURE_ERR_TOO_MANY_PALETTE_ENTRIES => c"palette entry count exceeds maximum (16384)",
        GX_TEXTURE_ERR_NO_PIXELS => c"input RGBA8 buffer has no complete pixels",
        GX_TEXTURE_ERR_INTERNAL => c"internal error",
        _ => c"unknown error",
    };
    text.as_ptr()
}

/// Returns the conventional short name of a texture format, or `NULL` if unsupported.
pub extern "C" fn format_name(format: GxTextureFormat) -> *const c_char {
    let Ok(fmt) = TextureFormat::from_gx(format) else {
        return ptr::null();
    };
    let name = match fmt {
        TextureFormat::I4 => c"I4",
        TextureFormat::I8 => c"I8",
        TextureFormat::Ia4 => c"IA4",
        TextureFormat::Ia8 => c"IA8",
        TextureFormat::Rgb565 => c"RGB565",
        TextureFormat::Rgb5a3 => c"RGB5A3",
        TextureFormat::Rgba8 => c"RGBA8",
        TextureFormat::Ci4 => c"CI4",
        TextureFormat::Ci8 => c"CI8",
        TextureFormat::Ci14x2 => c"CI14X2",
        TextureFormat::Cmpr => c"CMPR",
    };
    name.as_ptr()
}

/// Returns the conventional short name of a palette format, or `NULL` if unsupported.
pub extern "C" fn palette_format_name(format: GxPaletteFormat) -> *const c_char {
    let Ok(fmt) = PaletteFormat::from_gx(format) else {
        return ptr::null();
    };
    let name = match fmt {
        PaletteFormat::Ia8 => c"IA8",
        PaletteFormat::Rgb565 => c"RGB565",
        PaletteFormat::Rgb5a3 => c"RGB5A3",
    };
    name.as_ptr()
}

/// Returns `true` if `format` indexes into a TLUT palette.
pub extern "C" fn format_is_paletted(format: GxTextureFormat) -> bool {
    TextureFormat::from_gx(format).is_ok_and(TextureFormat::is_paletted)
}

/// Returns the maximum palette entries addressable by `format`, or `0`.
pub extern "C" fn format_palette_entries(format: GxTextureFormat) -> usize {
    TextureFormat::from_gx(format)
        .ok()
        .and_then(TextureFormat::palette_entries)
        .unwrap_or(0)
}

/// Writes the GX storage tile dimensions for `format` into `out_size`.
///
/// # Safety
/// `out_size` must be a valid, aligned writable pointer to `GxTileSize`.
pub unsafe extern "C" fn format_tile_size(format: GxTextureFormat, out_size: *mut GxTileSize) -> GxTextureResult {
    ffi_guard(|| {
        if out_size.is_null() {
            return Err(GX_TEXTURE_ERR_NULL_POINTER);
        }
        let tile = parse_texture_format(format)?.tile_size();
        // SAFETY: Checked `out_size` is non-null; caller guarantees valid writable memory.
        unsafe {
            *out_size = GxTileSize {
                width: tile.width,
                height: tile.height,
            };
        }
        Ok(())
    })
}

/// Writes the smallest independently encoded block dimensions for `format` into `out_size`.
///
/// # Safety
/// `out_size` must be a valid, aligned writable pointer to `GxTileSize`.
pub unsafe extern "C" fn format_block_size(format: GxTextureFormat, out_size: *mut GxTileSize) -> GxTextureResult {
    ffi_guard(|| {
        if out_size.is_null() {
            return Err(GX_TEXTURE_ERR_NULL_POINTER);
        }
        let block = parse_texture_format(format)?.block_size();
        // SAFETY: Checked `out_size` is non-null; caller guarantees valid writable memory.
        unsafe {
            *out_size = GxTileSize {
                width: block.width,
                height: block.height,
            };
        }
        Ok(())
    })
}

/// Computes the encoded byte length of one `width` x `height` mip level.
///
/// # Safety
/// `out_bytes` must be a valid, aligned writable pointer to `usize`.
pub unsafe extern "C" fn data_size(
    format: GxTextureFormat,
    width: u16,
    height: u16,
    out_bytes: *mut usize,
) -> GxTextureResult {
    ffi_guard(|| {
        if out_bytes.is_null() {
            return Err(GX_TEXTURE_ERR_NULL_POINTER);
        }
        let bytes = parse_texture_format(format)?
            .data_size(width, height)
            .map_err(|_| GX_TEXTURE_ERR_IMAGE_TOO_LARGE)?;
        // SAFETY: Checked `out_bytes` is non-null; caller guarantees valid writable memory.
        unsafe { *out_bytes = bytes };
        Ok(())
    })
}

/// Computes the total encoded byte length of a mipmap chain with `levels` mips.
///
/// # Safety
/// `out_bytes` must be a valid, aligned writable pointer to `usize`.
pub unsafe extern "C" fn mipmap_data_size(
    format: GxTextureFormat,
    width: u16,
    height: u16,
    levels: u8,
    out_bytes: *mut usize,
) -> GxTextureResult {
    ffi_guard(|| {
        if out_bytes.is_null() {
            return Err(GX_TEXTURE_ERR_NULL_POINTER);
        }
        let bytes = parse_texture_format(format)?
            .mipmap_data_size(width, height, levels)
            .map_err(|_| GX_TEXTURE_ERR_IMAGE_TOO_LARGE)?;
        // SAFETY: Checked `out_bytes` is non-null; caller guarantees valid writable memory.
        unsafe { *out_bytes = bytes };
        Ok(())
    })
}

/// Decodes `count` big-endian 16-bit GX TLUT entries into `count * 4` bytes of RGBA8.
///
/// # Safety
/// `raw` must be valid for `raw_len` readable bytes (or `NULL` when `raw_len == 0`).
/// `out_rgba` must be valid for `out_rgba_len` writable non-aliased bytes (or `NULL` when `out_rgba_len == 0`).
pub unsafe extern "C" fn decode_palette(
    raw: *const u8,
    raw_len: usize,
    format: GxPaletteFormat,
    count: u16,
    out_rgba: *mut u8,
    out_rgba_len: usize,
) -> GxTextureResult {
    ffi_guard(|| {
        let fmt = parse_palette_format(format)?;
        let expected_out = usize::from(count).checked_mul(4).ok_or(GX_TEXTURE_ERR_OUTPUT_LENGTH)?;
        if out_rgba_len != expected_out {
            return Err(GX_TEXTURE_ERR_OUTPUT_LENGTH);
        }
        // SAFETY: Caller upholds buffer validity contract.
        let raw_slice = unsafe { byte_slice(raw, raw_len)? };
        // SAFETY: Caller upholds non-aliased writable buffer contract.
        let out_bytes = unsafe { byte_slice_mut(out_rgba, out_rgba_len)? };
        // SAFETY: `[u8; 4]` has alignment 1 and `out_bytes.len() == usize::from(count) * 4`.
        let out_entries =
            unsafe { slice::from_raw_parts_mut(out_bytes.as_mut_ptr().cast::<[u8; 4]>(), usize::from(count)) };
        crate::decode_palette_into(raw_slice, fmt, out_entries).map_err(map_decode_error)
    })
}

/// Decodes GX texel bytes into `width * height * 4` bytes of row-major RGBA8.
///
/// # Safety
/// All non-null pointers must be valid for their declared byte lengths, and
/// `out_rgba` must not overlap input buffers.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn decode(
    raw: *const u8,
    raw_len: usize,
    width: u16,
    height: u16,
    format: GxTextureFormat,
    palette_rgba: *const u8,
    palette_entries: usize,
    options: *const GxDecodeOptions,
    out_rgba: *mut u8,
    out_rgba_len: usize,
) -> GxTextureResult {
    ffi_guard(|| {
        let fmt = parse_texture_format(format)?;
        // SAFETY: Caller upholds validity of `options` when non-null.
        let opts = unsafe { parse_decode_options(options)? };
        // SAFETY: Caller upholds validity of `raw`.
        let raw_slice = unsafe { byte_slice(raw, raw_len)? };
        // SAFETY: Caller upholds validity of `palette_rgba`.
        let palette = unsafe { optional_palette_slice(palette_rgba, palette_entries)? };
        // SAFETY: Caller upholds non-aliased writable `out_rgba`.
        let out_slice = unsafe { byte_slice_mut(out_rgba, out_rgba_len)? };
        crate::decode_into(raw_slice, width, height, fmt, palette, opts, out_slice).map_err(map_decode_error)
    })
}

/// Encodes `width * height * 4` bytes of row-major RGBA8 into GX texel bytes.
///
/// # Safety
/// All non-null pointers must be valid for their declared byte lengths, and
/// `out_raw` must not overlap input buffers.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn encode(
    rgba: *const u8,
    rgba_len: usize,
    width: u16,
    height: u16,
    format: GxTextureFormat,
    palette_rgba: *const u8,
    palette_entries: usize,
    out_raw: *mut u8,
    out_raw_len: usize,
) -> GxTextureResult {
    ffi_guard(|| {
        let fmt = parse_texture_format(format)?;
        // SAFETY: Caller upholds validity of `rgba`.
        let rgba_slice = unsafe { byte_slice(rgba, rgba_len)? };
        // SAFETY: Caller upholds validity of `palette_rgba`.
        let palette = unsafe { optional_palette_slice(palette_rgba, palette_entries)? };
        // SAFETY: Caller upholds non-aliased writable `out_raw`.
        let out_slice = unsafe { byte_slice_mut(out_raw, out_raw_len)? };
        crate::encode_into(rgba_slice, width, height, fmt, palette, out_slice).map_err(map_encode_error)
    })
}

/// Re-encodes `rgba` over `original`, keeping unchanged storage blocks byte-identical.
///
/// # Safety
/// All non-null pointers must be valid for their declared byte lengths, and
/// `out_raw` must not overlap `original` or `rgba`.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn encode_over(
    original: *const u8,
    original_len: usize,
    rgba: *const u8,
    rgba_len: usize,
    width: u16,
    height: u16,
    format: GxTextureFormat,
    palette_rgba: *const u8,
    palette_entries: usize,
    dirty: *const GxTexelRect,
    out_raw: *mut u8,
    out_raw_len: usize,
    out_stats: *mut GxOverwriteStats,
) -> GxTextureResult {
    ffi_guard(|| {
        let fmt = parse_texture_format(format)?;
        let expected_out = fmt
            .data_size(width, height)
            .map_err(|_| GX_TEXTURE_ERR_IMAGE_TOO_LARGE)?;
        if out_raw_len != expected_out {
            return Err(GX_TEXTURE_ERR_OUTPUT_LENGTH);
        }
        // SAFETY: Caller upholds validity of `original`, `rgba`, `palette_rgba`, `out_raw`.
        let orig_slice = unsafe { byte_slice(original, original_len)? };
        let rgba_slice = unsafe { byte_slice(rgba, rgba_len)? };
        let palette = unsafe { optional_palette_slice(palette_rgba, palette_entries)? };
        let out_slice = unsafe { byte_slice_mut(out_raw, out_raw_len)? };
        let dirty_rect = if dirty.is_null() {
            None
        } else {
            // SAFETY: Caller guarantees `dirty` is valid when non-null.
            let r = unsafe { *dirty };
            Some(TexelRect {
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
            })
        };
        let overwrite = crate::encode_over(orig_slice, rgba_slice, width, height, fmt, palette, dirty_rect)
            .map_err(map_encode_error)?;
        out_slice.copy_from_slice(&overwrite.bytes);
        if !out_stats.is_null() {
            // SAFETY: Checked `out_stats` is non-null; caller guarantees valid writable memory.
            unsafe {
                *out_stats = GxOverwriteStats {
                    blocks: overwrite.blocks,
                    changed_blocks: overwrite.changed_blocks,
                };
            }
        }
        Ok(())
    })
}

/// Quantizes `rgba` into a palette of at most `max_entries` entries.
///
/// # Safety
/// `rgba` must be valid for `rgba_len` readable bytes. Any non-null output
/// buffer (`out_rgba`, `out_tlut`, `out_color_count`) must be valid writable
/// non-aliased memory for its declared byte length.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn build_palette(
    rgba: *const u8,
    rgba_len: usize,
    format: GxPaletteFormat,
    max_entries: usize,
    out_rgba: *mut u8,
    out_rgba_len: usize,
    out_tlut: *mut u8,
    out_tlut_len: usize,
    out_color_count: *mut usize,
) -> GxTextureResult {
    ffi_guard(|| {
        let fmt = parse_palette_format(format)?;
        if max_entries == 0 {
            return Err(GX_TEXTURE_ERR_EMPTY_PALETTE);
        }
        if max_entries > MAX_PALETTE_ENTRIES {
            return Err(GX_TEXTURE_ERR_TOO_MANY_PALETTE_ENTRIES);
        }
        // Fail fast on undersized caller output buffers before running median cut.
        let required_rgba = max_entries * 4;
        let required_tlut = max_entries * 2;
        if !out_rgba.is_null() && out_rgba_len < required_rgba {
            return Err(GX_TEXTURE_ERR_OUTPUT_LENGTH);
        }
        if !out_tlut.is_null() && out_tlut_len < required_tlut {
            return Err(GX_TEXTURE_ERR_OUTPUT_LENGTH);
        }
        // SAFETY: Caller upholds validity of `rgba`.
        let rgba_slice = unsafe { byte_slice(rgba, rgba_len)? };
        let built = crate::build_palette(rgba_slice, fmt, max_entries).map_err(map_palette_error)?;
        if !out_rgba.is_null() {
            // SAFETY: Checked `out_rgba` non-null and `out_rgba_len >= max_entries * 4 >= built.colors.len() * 4`.
            let dst = unsafe { byte_slice_mut(out_rgba, built.colors.len() * 4)? };
            dst.as_chunks_mut::<4>().0.copy_from_slice(&built.colors);
        }
        if !out_tlut.is_null() {
            // SAFETY: Checked `out_tlut` non-null and `out_tlut_len >= max_entries * 2 == built.tlut_bytes.len()`.
            let dst = unsafe { byte_slice_mut(out_tlut, built.tlut_bytes.len())? };
            dst.copy_from_slice(&built.tlut_bytes);
        }
        if !out_color_count.is_null() {
            // SAFETY: Checked `out_color_count` non-null; caller guarantees valid writable memory.
            unsafe { *out_color_count = built.colors.len() };
        }
        Ok(())
    })
}

/// Defines and exports all 15 `#[unsafe(no_mangle)]` `gx_texture_*` and
/// `gx_palette_*` C99 ABI symbols in the invoking crate.
///
/// Invoke this once in a `staticlib`/`cdylib` crate (such as `gx-texture-c`
/// or a single-staticlib C/Rust game host) so every symbol is exported cleanly
/// on Linux, macOS, and Windows DLL/LIB targets without duplicating FFI code.
#[macro_export]
macro_rules! export_c_api {
    () => {
        /// Returns the library version string (static lifetime, NUL-terminated).
        #[unsafe(no_mangle)]
        pub extern "C" fn gx_texture_version_string() -> *const ::std::ffi::c_char {
            $crate::ffi::version_string()
        }

        /// Returns a static NUL-terminated description for a `GxTextureResult` code.
        #[unsafe(no_mangle)]
        pub extern "C" fn gx_texture_result_string(result: $crate::ffi::GxTextureResult) -> *const ::std::ffi::c_char {
            $crate::ffi::result_string(result)
        }

        /// Returns the conventional short name of a texture format, or `NULL` if unsupported.
        #[unsafe(no_mangle)]
        pub extern "C" fn gx_texture_format_name(format: $crate::ffi::GxTextureFormat) -> *const ::std::ffi::c_char {
            $crate::ffi::format_name(format)
        }

        /// Returns the conventional short name of a palette format, or `NULL` if unsupported.
        #[unsafe(no_mangle)]
        pub extern "C" fn gx_palette_format_name(format: $crate::ffi::GxPaletteFormat) -> *const ::std::ffi::c_char {
            $crate::ffi::palette_format_name(format)
        }

        /// Returns `true` if `format` indexes into a TLUT palette.
        #[unsafe(no_mangle)]
        pub extern "C" fn gx_texture_format_is_paletted(format: $crate::ffi::GxTextureFormat) -> bool {
            $crate::ffi::format_is_paletted(format)
        }

        /// Returns the maximum palette entries addressable by `format`, or `0`.
        #[unsafe(no_mangle)]
        pub extern "C" fn gx_texture_format_palette_entries(format: $crate::ffi::GxTextureFormat) -> usize {
            $crate::ffi::format_palette_entries(format)
        }

        /// Writes the GX storage tile dimensions for `format` into `out_size`.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::format_tile_size`].
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn gx_texture_format_tile_size(
            format: $crate::ffi::GxTextureFormat,
            out_size: *mut $crate::ffi::GxTileSize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe { $crate::ffi::format_tile_size(format, out_size) }
        }

        /// Writes the smallest independently encoded block dimensions for `format` into `out_size`.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::format_block_size`].
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn gx_texture_format_block_size(
            format: $crate::ffi::GxTextureFormat,
            out_size: *mut $crate::ffi::GxTileSize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe { $crate::ffi::format_block_size(format, out_size) }
        }

        /// Computes the encoded byte length of one `width` x `height` mip level.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::data_size`].
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn gx_texture_data_size(
            format: $crate::ffi::GxTextureFormat,
            width: u16,
            height: u16,
            out_bytes: *mut usize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe { $crate::ffi::data_size(format, width, height, out_bytes) }
        }

        /// Computes the total encoded byte length of a mipmap chain with `levels` mips.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::mipmap_data_size`].
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn gx_texture_mipmap_data_size(
            format: $crate::ffi::GxTextureFormat,
            width: u16,
            height: u16,
            levels: u8,
            out_bytes: *mut usize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe { $crate::ffi::mipmap_data_size(format, width, height, levels, out_bytes) }
        }

        /// Decodes `count` big-endian 16-bit GX TLUT entries into `count * 4` bytes of RGBA8.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::decode_palette`].
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn gx_texture_decode_palette(
            raw: *const u8,
            raw_len: usize,
            format: $crate::ffi::GxPaletteFormat,
            count: u16,
            out_rgba: *mut u8,
            out_rgba_len: usize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe { $crate::ffi::decode_palette(raw, raw_len, format, count, out_rgba, out_rgba_len) }
        }

        /// Decodes GX texel bytes into `width * height * 4` bytes of row-major RGBA8.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::decode`].
        #[unsafe(no_mangle)]
        #[allow(clippy::too_many_arguments)]
        pub unsafe extern "C" fn gx_texture_decode(
            raw: *const u8,
            raw_len: usize,
            width: u16,
            height: u16,
            format: $crate::ffi::GxTextureFormat,
            palette_rgba: *const u8,
            palette_entries: usize,
            options: *const $crate::ffi::GxDecodeOptions,
            out_rgba: *mut u8,
            out_rgba_len: usize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe {
                $crate::ffi::decode(
                    raw,
                    raw_len,
                    width,
                    height,
                    format,
                    palette_rgba,
                    palette_entries,
                    options,
                    out_rgba,
                    out_rgba_len,
                )
            }
        }

        /// Encodes `width * height * 4` bytes of row-major RGBA8 into GX texel bytes.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::encode`].
        #[unsafe(no_mangle)]
        #[allow(clippy::too_many_arguments)]
        pub unsafe extern "C" fn gx_texture_encode(
            rgba: *const u8,
            rgba_len: usize,
            width: u16,
            height: u16,
            format: $crate::ffi::GxTextureFormat,
            palette_rgba: *const u8,
            palette_entries: usize,
            out_raw: *mut u8,
            out_raw_len: usize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe {
                $crate::ffi::encode(
                    rgba,
                    rgba_len,
                    width,
                    height,
                    format,
                    palette_rgba,
                    palette_entries,
                    out_raw,
                    out_raw_len,
                )
            }
        }

        /// Re-encodes `rgba` over `original`, keeping unchanged storage blocks byte-identical.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::encode_over`].
        #[unsafe(no_mangle)]
        #[allow(clippy::too_many_arguments)]
        pub unsafe extern "C" fn gx_texture_encode_over(
            original: *const u8,
            original_len: usize,
            rgba: *const u8,
            rgba_len: usize,
            width: u16,
            height: u16,
            format: $crate::ffi::GxTextureFormat,
            palette_rgba: *const u8,
            palette_entries: usize,
            dirty: *const $crate::ffi::GxTexelRect,
            out_raw: *mut u8,
            out_raw_len: usize,
            out_stats: *mut $crate::ffi::GxOverwriteStats,
        ) -> $crate::ffi::GxTextureResult {
            unsafe {
                $crate::ffi::encode_over(
                    original,
                    original_len,
                    rgba,
                    rgba_len,
                    width,
                    height,
                    format,
                    palette_rgba,
                    palette_entries,
                    dirty,
                    out_raw,
                    out_raw_len,
                    out_stats,
                )
            }
        }

        /// Quantizes `rgba` into a palette of at most `max_entries` entries.
        ///
        /// # Safety
        /// See [`gx_texture::ffi::build_palette`].
        #[unsafe(no_mangle)]
        #[allow(clippy::too_many_arguments)]
        pub unsafe extern "C" fn gx_texture_build_palette(
            rgba: *const u8,
            rgba_len: usize,
            format: $crate::ffi::GxPaletteFormat,
            max_entries: usize,
            out_rgba: *mut u8,
            out_rgba_len: usize,
            out_tlut: *mut u8,
            out_tlut_len: usize,
            out_color_count: *mut usize,
        ) -> $crate::ffi::GxTextureResult {
            unsafe {
                $crate::ffi::build_palette(
                    rgba,
                    rgba_len,
                    format,
                    max_entries,
                    out_rgba,
                    out_rgba_len,
                    out_tlut,
                    out_tlut_len,
                    out_color_count,
                )
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_handles_null_and_invalid_inputs() {
        unsafe {
            assert_eq!(data_size(14, 16, 16, ptr::null_mut()), GX_TEXTURE_ERR_NULL_POINTER);
            let mut size = 0;
            assert_eq!(
                data_size(99, 16, 16, &mut size),
                GX_TEXTURE_ERR_UNSUPPORTED_TEXTURE_FORMAT
            );
            let bad_opts = GxDecodeOptions {
                struct_size: 1,
                intensity_alpha: GX_INTENSITY_ALPHA_OPAQUE,
            };
            let mut out = [0u8; 64];
            let raw = [0u8; 32];
            assert_eq!(
                decode(
                    raw.as_ptr(),
                    raw.len(),
                    4,
                    4,
                    6,
                    ptr::null(),
                    0,
                    &bad_opts,
                    out.as_mut_ptr(),
                    out.len(),
                ),
                GX_TEXTURE_ERR_INVALID_OPTION
            );
        }
    }

    #[test]
    fn c_header_contains_matching_version() {
        let ver = env!("CARGO_PKG_VERSION");
        let parts: Vec<&str> = ver.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(C_HEADER.contains(&format!("#define GX_TEXTURE_VERSION_MAJOR {}", parts[0])));
        assert!(C_HEADER.contains(&format!("#define GX_TEXTURE_VERSION_MINOR {}", parts[1])));
        assert!(C_HEADER.contains(&format!("#define GX_TEXTURE_VERSION_PATCH {}", parts[2])));
    }
}
