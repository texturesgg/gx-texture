"""GameCube and Wii GX texture and TLUT codec."""

from ._gx_texture import (
    MAX_PALETTE_ENTRIES,
    BuiltPalette,
    IntensityAlpha,
    PaletteFormat,
    TexelRect,
    TextureFormat,
    TextureOverwrite,
    __version__,
    build_palette,
    decode,
    decode_palette,
    encode,
    encode_over,
)

__all__ = [
    "MAX_PALETTE_ENTRIES",
    "BuiltPalette",
    "IntensityAlpha",
    "PaletteFormat",
    "TexelRect",
    "TextureFormat",
    "TextureOverwrite",
    "__version__",
    "build_palette",
    "decode",
    "decode_palette",
    "encode",
    "encode_over",
]
