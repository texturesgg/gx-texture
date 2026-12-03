/*
 * C99 integration test for libgx_texture and gx_texture.h.
 * Compiled with -std=c99 -Wall -Wextra -Werror -pedantic.
 */

#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "gx_texture.h"

static void test_metadata(void) {
    assert(strcmp(gx_texture_version_string(), "0.3.1") == 0);
    assert(strcmp(gx_texture_result_string(GX_TEXTURE_OK), "ok") == 0);
    assert(strcmp(gx_texture_format_name(GX_TEXTURE_FORMAT_CMPR), "CMPR") == 0);
    assert(gx_texture_format_name(99) == NULL);
    assert(strcmp(gx_palette_format_name(GX_PALETTE_FORMAT_RGB5A3), "RGB5A3") == 0);
    assert(gx_palette_format_name(99) == NULL);

    assert(gx_texture_format_is_paletted(GX_TEXTURE_FORMAT_CI8));
    assert(!gx_texture_format_is_paletted(GX_TEXTURE_FORMAT_CMPR));
    assert(gx_texture_format_palette_entries(GX_TEXTURE_FORMAT_CI4) == 16);
    assert(gx_texture_format_palette_entries(GX_TEXTURE_FORMAT_CI14X2) == 16384);
    assert(gx_texture_format_palette_entries(GX_TEXTURE_FORMAT_RGBA8) == 0);

    GxTileSize tile = {0, 0};
    GxTileSize block = {0, 0};
    assert(gx_texture_format_tile_size(GX_TEXTURE_FORMAT_CMPR, &tile) == GX_TEXTURE_OK);
    assert(tile.width == 8 && tile.height == 8);
    assert(gx_texture_format_block_size(GX_TEXTURE_FORMAT_CMPR, &block) == GX_TEXTURE_OK);
    assert(block.width == 4 && block.height == 4);

    size_t bytes = 0;
    assert(gx_texture_data_size(GX_TEXTURE_FORMAT_RGBA8, 8, 8, &bytes) == GX_TEXTURE_OK);
    assert(bytes == 256);
    assert(gx_texture_mipmap_data_size(GX_TEXTURE_FORMAT_RGBA8, 16, 16, 3, &bytes) == GX_TEXTURE_OK);
    assert(bytes == 1024 + 256 + 64);
}

static void test_intensity_alpha_modes(void) {
    uint8_t raw[32];
    memset(raw, 0, sizeof(raw));
    raw[0] = 0xF0;

    uint8_t opaque[8 * 8 * 4];
    assert(gx_texture_decode(
        raw, sizeof(raw), 8, 8, GX_TEXTURE_FORMAT_I4,
        NULL, 0, NULL, opaque, sizeof(opaque)
    ) == GX_TEXTURE_OK);
    assert(opaque[0] == 255 && opaque[1] == 255 && opaque[2] == 255 && opaque[3] == 255);
    assert(opaque[4] == 0 && opaque[5] == 0 && opaque[6] == 0 && opaque[7] == 255);

    GxDecodeOptions opts = GX_DECODE_OPTIONS_INIT;
    opts.intensity_alpha = GX_INTENSITY_ALPHA_REPLICATE;
    uint8_t replicated[8 * 8 * 4];
    assert(gx_texture_decode(
        raw, sizeof(raw), 8, 8, GX_TEXTURE_FORMAT_I4,
        NULL, 0, &opts, replicated, sizeof(replicated)
    ) == GX_TEXTURE_OK);
    assert(replicated[0] == 255 && replicated[3] == 255);
    assert(replicated[4] == 0 && replicated[7] == 0);
}

static void test_palette_and_encode_over(void) {
    /* 8x8 image with 4 distinct colors. */
    uint8_t rgba[8 * 8 * 4];
    for (int y = 0; y < 8; y++) {
        for (int x = 0; x < 8; x++) {
            size_t idx = (size_t)(y * 8 + x) * 4;
            int q = ((y >= 4) ? 2 : 0) + ((x >= 4) ? 1 : 0);
            rgba[idx + 0] = (uint8_t)(q == 0 ? 255 : (q == 3 ? 255 : 0));
            rgba[idx + 1] = (uint8_t)(q == 1 ? 255 : (q == 3 ? 255 : 0));
            rgba[idx + 2] = (uint8_t)(q == 2 ? 255 : 0);
            rgba[idx + 3] = 255;
        }
    }

    uint8_t pal_rgba[16 * 4];
    uint8_t pal_tlut[16 * 2];
    size_t color_count = 0;
    assert(gx_texture_build_palette(
        rgba, sizeof(rgba), GX_PALETTE_FORMAT_RGB565, 16,
        pal_rgba, sizeof(pal_rgba), pal_tlut, sizeof(pal_tlut), &color_count
    ) == GX_TEXTURE_OK);
    assert(color_count == 4);

    uint8_t decoded_pal[16 * 4];
    assert(gx_texture_decode_palette(
        pal_tlut, sizeof(pal_tlut), GX_PALETTE_FORMAT_RGB565, 16,
        decoded_pal, sizeof(decoded_pal)
    ) == GX_TEXTURE_OK);
    assert(memcmp(decoded_pal, pal_rgba, color_count * 4) == 0);

    size_t ci4_size = 0;
    assert(gx_texture_data_size(GX_TEXTURE_FORMAT_CI4, 8, 8, &ci4_size) == GX_TEXTURE_OK);
    assert(ci4_size == 32);

    uint8_t encoded[32];
    assert(gx_texture_encode(
        rgba, sizeof(rgba), 8, 8, GX_TEXTURE_FORMAT_CI4,
        decoded_pal, 16, encoded, sizeof(encoded)
    ) == GX_TEXTURE_OK);

    uint8_t decoded[8 * 8 * 4];
    assert(gx_texture_decode(
        encoded, sizeof(encoded), 8, 8, GX_TEXTURE_FORMAT_CI4,
        decoded_pal, 16, NULL, decoded, sizeof(decoded)
    ) == GX_TEXTURE_OK);
    assert(memcmp(decoded, rgba, sizeof(rgba)) == 0);

    /* CMPR encode_over with a dirty rect touching only the top-left 4x4 sub-block. */
    uint8_t cmpr[32];
    assert(gx_texture_encode(
        rgba, sizeof(rgba), 8, 8, GX_TEXTURE_FORMAT_CMPR,
        NULL, 0, cmpr, sizeof(cmpr)
    ) == GX_TEXTURE_OK);

    uint8_t edited[8 * 8 * 4];
    memcpy(edited, rgba, sizeof(rgba));
    edited[0] = 0;
    edited[1] = 255;
    edited[2] = 255;

    GxTexelRect dirty = {0, 0, 4, 4};
    GxOverwriteStats stats = {0, 0};
    uint8_t patched[32];
    assert(gx_texture_encode_over(
        cmpr, sizeof(cmpr), edited, sizeof(edited), 8, 8, GX_TEXTURE_FORMAT_CMPR,
        NULL, 0, &dirty, patched, sizeof(patched), &stats
    ) == GX_TEXTURE_OK);
    assert(stats.blocks == 4);
    assert(stats.changed_blocks == 1);
    assert(memcmp(cmpr + 8, patched + 8, 24) == 0);
}

int main(void) {
    test_metadata();
    test_intensity_alpha_modes();
    test_palette_and_encode_over();
    puts("gx_texture C99 smoke test passed");
    return 0;
}
