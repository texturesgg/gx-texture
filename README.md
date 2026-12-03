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

`gx-texture` is written in Rust and ships first-party bindings in this
repository so native, Python, and web projects can use the same codec without
re-implementing GX tiling, bit replication, or CMPR compression.

| Target | Directory | Notes |
| --- | --- | --- |
| **Rust** | crate root (`gx-texture`) | `#![forbid(unsafe_code)]`, minimal deps (`thiserror` only; optional `parallel` feature via `rayon`), compiles for native and `wasm32-unknown-unknown` |
| **C99 / C++ / Zig / Swift / Go / C#** | [`bindings/c`](bindings/c/README.md) | Single header (`gx_texture.h`), static and shared libraries (`libgx_texture.{a,so,dylib}`, `gx_texture.{lib,dll}`), CMake (`GxTextureConfig.cmake`) and `pkg-config` (`gx-texture.pc`), caller-owned buffers with no allocator coupling |
| **Python 3.11+ (Blender, scripts)** | [`bindings/python`](bindings/python/README.md) | PyO3 `abi3-py311` wheels, accepts any buffer-protocol object (`bytes`, `bytearray`, `memoryview`, NumPy arrays), releases the GIL during encode/decode, includes PEP 561 `.pyi` type stubs |
| **WebAssembly / JS / TypeScript** | [`bindings/wasm`](bindings/wasm/README.md) | `@texturesgg/gx-texture` with `web`, `bundler`, and `nodejs` entrypoints, `.d.ts` definitions, no `SharedArrayBuffer` requirement |

Tagged releases (`v*`) build and attach prebuilt C99 archives (`x86_64-linux`,
`aarch64-macos`, `x86_64-windows`), Python wheels, and the WASM package tarball
to GitHub Releases alongside the crates.io publish.

### C99 ABI (`bindings/c`)

The C ABI is the shared FFI layer for C, C++, Zig (`@cImport`), Swift, Go
(`cgo`), and C# (P/Invoke). Every function writes into caller-provided buffers
and returns a `GxTextureResult` status code (`0` on success), so callers never
need to free library-allocated memory.

```bash
cargo build --release -p gx-texture-c          # add --features parallel for rayon
```

See [`bindings/c/README.md`](bindings/c/README.md) for C, Zig, and C# usage
examples and CMake/`pkg-config` integration.

### Python (`bindings/python`)

Built with PyO3 (`abi3-py311`) and `maturin` with multi-threaded `rayon`
encoding enabled by default:

```bash
cd bindings/python && maturin build --release
```

See [`bindings/python/README.md`](bindings/python/README.md) for API usage.

### WebAssembly / JS / TS (`bindings/wasm`)

Builds `web`, `bundler`, and `nodejs` targets via `wasm-bindgen`:

```bash
./bindings/wasm/build.sh
node --test bindings/wasm/tests/smoke.mjs
```

See [`bindings/wasm/README.md`](bindings/wasm/README.md) for browser and Node.js
usage.

## Features (Rust)

```bash
cargo add gx-texture
# or with multi-threaded rayon encoding:
cargo add gx-texture --features parallel
```

- `parallel` (off by default): enables `rayon` parallelism for block encoding
  and palette refinement.
- `c-api` (off by default): enables the C99/C++17 FFI module (`gx_texture::ffi`)
  and `gx_texture::export_c_api!()` macro for Rust-bundling staticlib hosts
  (paired with the bundled `include/gx_texture.h` / `gx_texture::C_HEADER`).

## License

MIT
