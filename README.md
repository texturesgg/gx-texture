# `gx-texture`

Pure-Rust, zero-unsafe codec for Nintendo GameCube and Wii GX texture and TLUT
(palette) formats, with first-party C99, Python, and WebAssembly bindings.

Works directly on raw texel and palette bytes, with no container, file I/O, or
GPU dependencies. Compiles for native targets and `wasm32-unknown-unknown`.

## Supported formats

- **Texture formats (`TextureFormat`):** `I4`, `I8`, `IA4`, `IA8`, `RGB565`,
  `RGB5A3`, `RGBA8`, `CI4`, `CI8`, `CI14X2`, and `CMPR` (GameCube DXT1 with
  5/8 + 3/8 blending).
- **Palette formats (`PaletteFormat`):** `IA8`, `RGB565`, `RGB5A3`.

## Capabilities

- **Decode** to row-major RGBA8 (`decode`, `decode_with`, `decode_into`,
  `decode_palette`, `decode_palette_into`). Supports both opaque alpha
  (`[i, i, i, 255]`, for image editing) and GX hardware alpha replication
  (`[i, i, i, i]`, for rendering) on `I4` and `I8`.
- **Encode** from row-major RGBA8 (`encode`, `encode_into`) with exact channel
  quantization, nearest-entry palette matching, and endpoint search +
  least-squares refinement for `CMPR`.
- **Block-preserving overwrite** (`encode_over`): re-encodes only storage blocks
  whose visible pixels changed (optionally restricted to a `TexelRect`), keeping
  untouched blocks byte-identical.
- **Palette quantization** (`build_palette`): median cut with k-means refinement
  in stored palette color space.

## Language bindings

| Language | Location | Artifact |
| --- | --- | --- |
| **Rust** | crate root (`gx-texture`) | Pure Rust, `#![forbid(unsafe_code)]`, optional `parallel` feature (`rayon`) |
| **C99 / C++ / Zig / Swift / Go / C#** | [`bindings/c`](bindings/c/README.md) | `gx_texture.h` + `libgx_texture.{a,so,dylib}` / `gx_texture.{lib,dll}`, CMake & `pkg-config`, caller-owned buffers (no heap frees) |
| **Python (3.11+ / Blender)** | [`bindings/python`](bindings/python/README.md) | PyO3 `abi3-py311` wheels, buffer protocol (`bytes`, `bytearray`, `memoryview`, NumPy), PEP 561 `.pyi` stubs |
| **WebAssembly / JS / TS** | [`bindings/wasm`](bindings/wasm/README.md) | `@texturesgg/gx-texture` (`web`, `bundler`, `nodejs` targets, `.d.ts` types, ~140 KB `.wasm`) |

## Features (Rust)

- `parallel` (off by default): enables `rayon` parallelism for block encoding
  and palette refinement.

## License

MIT
