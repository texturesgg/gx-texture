//! Pure-Rust codec for Nintendo GameCube and Wii GX textures and palettes.
//!
//! [`TextureFormat`] represents the `GXTexFmt` values supported by this crate
//! (`I4`, `I8`, `IA4`, `IA8`, `RGB565`, `RGB5A3`, `RGBA8`, `CI4`, `CI8`,
//! `CI14X2`, and `CMPR`) and [`PaletteFormat`] represents `GXTlutFmt` (`IA8`,
//! `RGB565`, and `RGB5A3`).
//!
//! All decoded images are row-major RGBA8 (`width * height * 4` bytes, in
//! R, G, B, A channel order). This crate operates strictly on raw byte slices
//! and has no container, file I/O, or GPU dependencies.
//!
//! # Example
//!
//! ```
//! use gx_texture::TextureFormat;
//!
//! let rgba = [255u8, 128, 0, 255].repeat(4 * 4);
//! let encoded = gx_texture::encode(&rgba, 4, 4, TextureFormat::Rgb565, None).unwrap();
//! let decoded = gx_texture::decode(&encoded, 4, 4, TextureFormat::Rgb565, None).unwrap();
//! assert_eq!(decoded.len(), rgba.len());
//! ```

#![cfg_attr(not(feature = "c-api"), forbid(unsafe_code))]

#[forbid(unsafe_code)]
mod decode;
#[forbid(unsafe_code)]
mod encode;
/// Optional C99/C++17 FFI bindings (`c-api` feature).
#[cfg(feature = "c-api")]
pub mod ffi;
#[forbid(unsafe_code)]
mod format;
#[forbid(unsafe_code)]
mod palette;

/// Canonical C99/C++17 header (`include/gx_texture.h`) bundled in the crate
/// tarball so C/C++ and Rust-bundling hosts can emit or include it directly
/// without duplicating ABI declarations.
pub const C_HEADER: &str = include_str!("../include/gx_texture.h");

pub use decode::{
    DecodeError, DecodeOptions, IntensityAlpha, decode, decode_into, decode_palette, decode_palette_into, decode_with,
};
pub use encode::{EncodeError, TexelRect, TextureOverwrite, encode, encode_into, encode_over};
pub use format::{
    PaletteFormat, TextureFormat, TextureSizeError, TileSize, UnsupportedPaletteFormat, UnsupportedTextureFormat,
};
pub use palette::{BuiltPalette, MAX_PALETTE_ENTRIES, PaletteError, build_palette};
