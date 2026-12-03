/*
 * gx_texture.h - C99 ABI for gx-texture
 *
 * GameCube and Wii GX texture and TLUT (palette) codec.
 * All decoded images are row-major RGBA8 (4 bytes per pixel: R, G, B, A).
 * All functions write into caller-owned buffers; no heap frees are required.
 *
 * SPDX-License-Identifier: MIT
 */

#ifndef GX_TEXTURE_H
#define GX_TEXTURE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define GX_TEXTURE_VERSION_MAJOR 0
#define GX_TEXTURE_VERSION_MINOR 3
#define GX_TEXTURE_VERSION_PATCH 1

/* Maximum number of entries a GX palette can hold (GX_TF_C14X2 14-bit index). */
#define GX_TEXTURE_MAX_PALETTE_ENTRIES 16384u

#ifndef GX_TEXTURE_API
#if defined(_WIN32) && !defined(GX_TEXTURE_STATIC)
#if defined(GX_TEXTURE_EXPORTS)
#define GX_TEXTURE_API __declspec(dllexport)
#else
#define GX_TEXTURE_API __declspec(dllimport)
#endif
#else
#define GX_TEXTURE_API
#endif
#endif

/* Raw GXTexFmt values supported by gx-texture. */
typedef uint32_t GxTextureFormat;
enum {
    GX_TEXTURE_FORMAT_I4 = 0,
    GX_TEXTURE_FORMAT_I8 = 1,
    GX_TEXTURE_FORMAT_IA4 = 2,
    GX_TEXTURE_FORMAT_IA8 = 3,
    GX_TEXTURE_FORMAT_RGB565 = 4,
    GX_TEXTURE_FORMAT_RGB5A3 = 5,
    GX_TEXTURE_FORMAT_RGBA8 = 6,
    GX_TEXTURE_FORMAT_CI4 = 8,
    GX_TEXTURE_FORMAT_CI8 = 9,
    GX_TEXTURE_FORMAT_CI14X2 = 10,
    GX_TEXTURE_FORMAT_CMPR = 14
};

/* Raw GXTlutFmt values supported by gx-texture. */
typedef uint32_t GxPaletteFormat;
enum {
    GX_PALETTE_FORMAT_IA8 = 0,
    GX_PALETTE_FORMAT_RGB565 = 1,
    GX_PALETTE_FORMAT_RGB5A3 = 2
};

/* How I4 and I8 textures populate the alpha channel when decoded to RGBA8. */
typedef uint32_t GxIntensityAlpha;
enum {
    /* [i, i, i, 255] - suitable for image editors and PNG export. */
    GX_INTENSITY_ALPHA_OPAQUE = 0,
    /* [i, i, i, i] - matches GameCube and Wii GX hardware sampling. */
    GX_INTENSITY_ALPHA_REPLICATE = 1
};

/* Result codes returned by gx_texture_* functions. 0 indicates success. */
typedef int32_t GxTextureResult;
enum {
    GX_TEXTURE_OK = 0,
    GX_TEXTURE_ERR_NULL_POINTER = -1,
    GX_TEXTURE_ERR_UNSUPPORTED_TEXTURE_FORMAT = -2,
    GX_TEXTURE_ERR_UNSUPPORTED_PALETTE_FORMAT = -3,
    GX_TEXTURE_ERR_INVALID_OPTION = -4,
    GX_TEXTURE_ERR_IMAGE_TOO_LARGE = -5,
    GX_TEXTURE_ERR_DATA_LENGTH = -6,
    GX_TEXTURE_ERR_OUTPUT_LENGTH = -7,
    GX_TEXTURE_ERR_PALETTE_LENGTH = -8,
    GX_TEXTURE_ERR_MISSING_PALETTE = -9,
    GX_TEXTURE_ERR_PIXEL_LENGTH = -10,
    GX_TEXTURE_ERR_ORIGINAL_LENGTH = -11,
    GX_TEXTURE_ERR_EMPTY_PALETTE = -12,
    GX_TEXTURE_ERR_TOO_MANY_PALETTE_ENTRIES = -13,
    GX_TEXTURE_ERR_NO_PIXELS = -14,
    GX_TEXTURE_ERR_INTERNAL = -15
};

/* Texel dimensions of a single GX storage tile or sub-block. */
typedef struct GxTileSize {
    size_t width;
    size_t height;
} GxTileSize;

/* Options controlling how GX texel data is decoded to RGBA8.
 * Always initialize with GX_DECODE_OPTIONS_INIT (or pass NULL for defaults). */
typedef struct GxDecodeOptions {
    size_t struct_size;
    GxIntensityAlpha intensity_alpha;
} GxDecodeOptions;

#define GX_DECODE_OPTIONS_INIT { sizeof(GxDecodeOptions), GX_INTENSITY_ALPHA_OPAQUE }

/* Half-open rectangle of texels: [x, x + width) x [y, y + height). */
typedef struct GxTexelRect {
    uint16_t x;
    uint16_t y;
    uint16_t width;
    uint16_t height;
} GxTexelRect;

/* Block statistics returned by gx_texture_encode_over. */
typedef struct GxOverwriteStats {
    size_t blocks;
    size_t changed_blocks;
} GxOverwriteStats;

/* Returns the library version string (e.g. "0.3.1"). Static lifetime. */
GX_TEXTURE_API const char *gx_texture_version_string(void);

/* Returns a human-readable description for a GxTextureResult code. Static lifetime. */
GX_TEXTURE_API const char *gx_texture_result_string(GxTextureResult result);

/* Returns the conventional short name of a texture format (e.g. "CMPR"), or NULL if unsupported. */
GX_TEXTURE_API const char *gx_texture_format_name(GxTextureFormat format);

/* Returns the conventional short name of a palette format (e.g. "RGB5A3"), or NULL if unsupported. */
GX_TEXTURE_API const char *gx_palette_format_name(GxPaletteFormat format);

/* Returns true if the format indexes into a TLUT palette (CI4, CI8, CI14X2). */
GX_TEXTURE_API bool gx_texture_format_is_paletted(GxTextureFormat format);

/* Returns the maximum palette entries addressable by format, or 0 if non-paletted or unsupported. */
GX_TEXTURE_API size_t gx_texture_format_palette_entries(GxTextureFormat format);

/* Writes the GX storage tile dimensions for format into out_size. */
GX_TEXTURE_API GxTextureResult gx_texture_format_tile_size(
    GxTextureFormat format,
    GxTileSize *out_size
);

/* Writes the smallest independently encoded block dimensions for format into out_size. */
GX_TEXTURE_API GxTextureResult gx_texture_format_block_size(
    GxTextureFormat format,
    GxTileSize *out_size
);

/* Computes the encoded byte length of one width x height mip level. */
GX_TEXTURE_API GxTextureResult gx_texture_data_size(
    GxTextureFormat format,
    uint16_t width,
    uint16_t height,
    size_t *out_bytes
);

/* Computes the total encoded byte length of a mipmap chain with levels mips (levels == 0 -> 0). */
GX_TEXTURE_API GxTextureResult gx_texture_mipmap_data_size(
    GxTextureFormat format,
    uint16_t width,
    uint16_t height,
    uint8_t levels,
    size_t *out_bytes
);

/* Decodes count big-endian 16-bit GX TLUT entries into count * 4 bytes of RGBA8. */
GX_TEXTURE_API GxTextureResult gx_texture_decode_palette(
    const uint8_t *raw,
    size_t raw_len,
    GxPaletteFormat format,
    uint16_t count,
    uint8_t *out_rgba,
    size_t out_rgba_len
);

/* Decodes GX texel bytes into width * height * 4 bytes of row-major RGBA8.
 * palette_rgba may be NULL (with palette_entries == 0) for direct formats.
 * options may be NULL to use defaults (GX_INTENSITY_ALPHA_OPAQUE). */
GX_TEXTURE_API GxTextureResult gx_texture_decode(
    const uint8_t *raw,
    size_t raw_len,
    uint16_t width,
    uint16_t height,
    GxTextureFormat format,
    const uint8_t *palette_rgba,
    size_t palette_entries,
    const GxDecodeOptions *options,
    uint8_t *out_rgba,
    size_t out_rgba_len
);

/* Encodes width * height * 4 bytes of row-major RGBA8 into GX texel bytes.
 * out_raw_len must equal gx_texture_data_size(format, width, height).
 * palette_rgba may be NULL (with palette_entries == 0) for direct formats. */
GX_TEXTURE_API GxTextureResult gx_texture_encode(
    const uint8_t *rgba,
    size_t rgba_len,
    uint16_t width,
    uint16_t height,
    GxTextureFormat format,
    const uint8_t *palette_rgba,
    size_t palette_entries,
    uint8_t *out_raw,
    size_t out_raw_len
);

/* Re-encodes rgba over original, keeping the original bytes of every storage block
 * whose visible pixels decode unchanged.
 * dirty may be NULL to check all blocks; out_stats may be NULL.
 * out_raw must not overlap original or rgba. */
GX_TEXTURE_API GxTextureResult gx_texture_encode_over(
    const uint8_t *original,
    size_t original_len,
    const uint8_t *rgba,
    size_t rgba_len,
    uint16_t width,
    uint16_t height,
    GxTextureFormat format,
    const uint8_t *palette_rgba,
    size_t palette_entries,
    const GxTexelRect *dirty,
    uint8_t *out_raw,
    size_t out_raw_len,
    GxOverwriteStats *out_stats
);

/* Quantizes row-major RGBA8 pixels into a palette of at most max_entries entries.
 * - out_rgba (optional): receives *out_color_count * 4 RGBA8 bytes; if non-NULL,
 *   out_rgba_len must be at least max_entries * 4.
 * - out_tlut (optional): receives max_entries * 2 big-endian GX TLUT bytes; if non-NULL,
 *   out_tlut_len must be at least max_entries * 2.
 * - out_color_count (optional): receives the actual number of distinct colors (<= max_entries). */
GX_TEXTURE_API GxTextureResult gx_texture_build_palette(
    const uint8_t *rgba,
    size_t rgba_len,
    GxPaletteFormat format,
    size_t max_entries,
    uint8_t *out_rgba,
    size_t out_rgba_len,
    uint8_t *out_tlut,
    size_t out_tlut_len,
    size_t *out_color_count
);

#ifdef __cplusplus
}
#endif

#endif /* GX_TEXTURE_H */
