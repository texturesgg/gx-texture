# `gx-texture` Python bindings

Fast, zero-unsafe Python bindings (PyO3 `abi3-py311` wheels) for `gx-texture`,
designed for Blender add-ons, texture tools, and asset pipelines. Accepts any
Python buffer-protocol object (`bytes`, `bytearray`, `memoryview`, NumPy
arrays) and releases the GIL during encode/decode.

## Usage

```python
import gx_texture as gx

# Decode a CMPR texture to row-major RGBA8 bytes
rgba = gx.decode(cmpr_bytes, width, height, gx.TextureFormat.CMPR)

# Quantize a 16-color RGB5A3 palette and encode CI4
pal = gx.build_palette(rgba, gx.PaletteFormat.RGB5A3, 16)
ci4 = gx.encode(rgba, width, height, gx.TextureFormat.CI4, palette=pal.colors)
```

## Local development

```bash
cd bindings/python
maturin build --release
```
