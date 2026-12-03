import pytest

import gx_texture as gx


def test_format_metadata():
    assert gx.__version__ == "0.3.1"
    assert gx.MAX_PALETTE_ENTRIES == 16384
    assert gx.TextureFormat.from_gx(14) == gx.TextureFormat.CMPR
    assert gx.TextureFormat.CMPR.to_gx() == 14
    assert gx.TextureFormat.CMPR.name == "CMPR"
    assert gx.TextureFormat.CMPR.tile_size == (8, 8)
    assert gx.TextureFormat.CMPR.block_size == (4, 4)
    assert gx.TextureFormat.CMPR.bits_per_texel == 4
    assert gx.TextureFormat.CI8.is_paletted is True
    assert gx.TextureFormat.CI8.palette_entries == 256
    assert gx.TextureFormat.RGBA8.is_paletted is False
    assert gx.TextureFormat.RGBA8.palette_entries is None
    assert gx.TextureFormat.RGBA8.mipmap_data_size(16, 16, 3) == 1024 + 256 + 64
    assert gx.PaletteFormat.from_gx(2) == gx.PaletteFormat.RGB5A3
    assert gx.PaletteFormat.RGB5A3.to_gx() == 2
    assert gx.PaletteFormat.RGB5A3.name == "RGB5A3"

    with pytest.raises(ValueError):
        gx.TextureFormat.from_gx(99)
    with pytest.raises(ValueError):
        gx.PaletteFormat.from_gx(99)


def test_intensity_alpha_and_buffer_inputs():
    raw = bytearray(32)
    raw[0] = 0xF0

    opaque = gx.decode(memoryview(raw), 8, 8, gx.TextureFormat.I4)
    assert opaque[:8] == bytes([255, 255, 255, 255, 0, 0, 0, 255])

    replicated = gx.decode(
        raw,
        8,
        8,
        gx.TextureFormat.I4,
        intensity_alpha=gx.IntensityAlpha.REPLICATE,
    )
    assert replicated[:8] == bytes([255, 255, 255, 255, 0, 0, 0, 0])


def test_palette_roundtrip_and_encode_over():
    rgba = bytearray(8 * 8 * 4)
    for y in range(8):
        for x in range(8):
            idx = (y * 8 + x) * 4
            q = (2 if y >= 4 else 0) + (1 if x >= 4 else 0)
            rgba[idx : idx + 4] = bytes(
                [
                    255 if q in (0, 3) else 0,
                    255 if q in (1, 3) else 0,
                    255 if q == 2 else 0,
                    255,
                ]
            )

    built = gx.build_palette(bytes(rgba), gx.PaletteFormat.RGB565, 16)
    assert built.count == 4
    assert len(built.colors) == 4 * 4
    assert len(built.tlut_bytes) == 16 * 2

    decoded_pal = gx.decode_palette(built.tlut_bytes, gx.PaletteFormat.RGB565, 16)
    assert decoded_pal[: built.count * 4] == built.colors

    ci4 = gx.encode(rgba, 8, 8, gx.TextureFormat.CI4, palette=decoded_pal)
    assert len(ci4) == gx.TextureFormat.CI4.data_size(8, 8)
    assert gx.decode(ci4, 8, 8, gx.TextureFormat.CI4, palette=decoded_pal) == bytes(rgba)

    cmpr = gx.encode(rgba, 8, 8, gx.TextureFormat.CMPR)
    edited = bytearray(rgba)
    edited[0:3] = bytes([0, 255, 255])

    overwrite = gx.encode_over(
        cmpr,
        edited,
        8,
        8,
        gx.TextureFormat.CMPR,
        dirty=gx.TexelRect(0, 0, 4, 4),
    )
    assert overwrite.blocks == 4
    assert overwrite.changed_blocks == 1
    assert overwrite.bytes[8:] == cmpr[8:]


def test_validation_errors():
    with pytest.raises(ValueError):
        gx.decode(b"\x00" * 32, 8, 8, gx.TextureFormat.CI4)
    with pytest.raises(ValueError):
        gx.decode(b"\x00" * 32, 8, 8, gx.TextureFormat.CI4, palette=b"\x00\x00\x00")
    with pytest.raises(ValueError):
        gx.build_palette(b"", gx.PaletteFormat.RGB565, 16)
