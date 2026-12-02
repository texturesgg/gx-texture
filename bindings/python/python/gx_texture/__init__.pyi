import sys
from typing import Optional

if sys.version_info >= (3, 12):
    from collections.abc import Buffer
else:
    from typing_extensions import Buffer

__version__: str
MAX_PALETTE_ENTRIES: int

class TextureFormat:
    I4: TextureFormat
    I8: TextureFormat
    IA4: TextureFormat
    IA8: TextureFormat
    RGB565: TextureFormat
    RGB5A3: TextureFormat
    RGBA8: TextureFormat
    CI4: TextureFormat
    CI8: TextureFormat
    CI14X2: TextureFormat
    CMPR: TextureFormat

    @staticmethod
    def from_gx(value: int) -> TextureFormat: ...
    def to_gx(self) -> int: ...
    @property
    def name(self) -> str: ...
    @property
    def is_paletted(self) -> bool: ...
    @property
    def palette_entries(self) -> Optional[int]: ...
    @property
    def tile_size(self) -> tuple[int, int]: ...
    @property
    def block_size(self) -> tuple[int, int]: ...
    @property
    def bits_per_texel(self) -> int: ...
    def data_size(self, width: int, height: int) -> int: ...
    def mipmap_data_size(self, width: int, height: int, levels: int) -> int: ...

class PaletteFormat:
    IA8: PaletteFormat
    RGB565: PaletteFormat
    RGB5A3: PaletteFormat

    @staticmethod
    def from_gx(value: int) -> PaletteFormat: ...
    def to_gx(self) -> int: ...
    @property
    def name(self) -> str: ...

class IntensityAlpha:
    OPAQUE: IntensityAlpha
    REPLICATE: IntensityAlpha

class TexelRect:
    x: int
    y: int
    width: int
    height: int
    def __init__(self, x: int, y: int, width: int, height: int) -> None: ...

class TextureOverwrite:
    @property
    def bytes(self) -> bytes: ...
    @property
    def blocks(self) -> int: ...
    @property
    def changed_blocks(self) -> int: ...

class BuiltPalette:
    @property
    def colors(self) -> bytes: ...
    @property
    def tlut_bytes(self) -> bytes: ...
    @property
    def count(self) -> int: ...

def decode_palette(raw: Buffer, format: PaletteFormat, count: int) -> bytes: ...
def decode(
    raw: Buffer,
    width: int,
    height: int,
    format: TextureFormat,
    *,
    palette: Optional[Buffer] = None,
    intensity_alpha: IntensityAlpha = IntensityAlpha.OPAQUE,
) -> bytes: ...
def encode(
    rgba: Buffer,
    width: int,
    height: int,
    format: TextureFormat,
    *,
    palette: Optional[Buffer] = None,
) -> bytes: ...
def encode_over(
    original: Buffer,
    rgba: Buffer,
    width: int,
    height: int,
    format: TextureFormat,
    *,
    palette: Optional[Buffer] = None,
    dirty: Optional[TexelRect] = None,
) -> TextureOverwrite: ...
def build_palette(rgba: Buffer, format: PaletteFormat, count: int) -> BuiltPalette: ...
