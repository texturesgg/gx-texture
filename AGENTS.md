# AGENTS.md

Standalone MIT-licensed Rust crate (`texturesgg/gx-texture`) for encoding,
decoding, and quantizing GameCube and Wii GX textures and TLUT palettes, with
C99, Python, and WebAssembly bindings.

## Policy

- License: MIT (`Saavylab LLC`). Keep the crate standalone with no references to
  internal repositories or other `texturesgg` crates.
- Changes land via branch + PR (agents may merge once CI is green) or direct
  commits to `main` after local checks pass.
- `v*` release tags and registry publishing are owner-only.

## Layout & conventions

- Root crate (`gx-texture`): `#![cfg_attr(not(feature = "c-api"), forbid(unsafe_code))]`
  with `#[forbid(unsafe_code)]` on every non-FFI module and `#![warn(missing_docs)]`.
  Keep default dependencies minimal (`thiserror` only), `rayon` opt-in behind
  `parallel`, and C99/C++17 FFI (`src/ffi.rs` + `export_c_api!()` + `C_HEADER`
  from root `include/gx_texture.h`) opt-in behind `c-api` so
  `wasm32-unknown-unknown` builds cleanly with zero `unsafe`.
- `bindings/c` (`gx-texture-c`, workspace member): thin `staticlib`/`cdylib`
  re-exporting `gx_texture::export_c_api!()` paired with root `include/gx_texture.h`.
- `bindings/python` (`gx-texture-py`, standalone mini-workspace): PyO3 `abi3-py311`
  wheel with `#![forbid(unsafe_code)]`, PEP 561 stubs, and `pytest` tests.
- `bindings/wasm` (`gx-texture-wasm`, standalone mini-workspace): `wasm-bindgen`
  package (`web`, `bundler`, `nodejs`) with `#![forbid(unsafe_code)]` and
  `node --test` tests.
- `rustfmt.toml` sets `max_width = 120`.
- When bumping the version, update root `Cargo.toml`, `bindings/c/Cargo.toml`,
  `include/gx_texture.h`, `bindings/python/{Cargo.toml,pyproject.toml}`,
  and `bindings/wasm/{Cargo.toml,package.json}` together.

## Verification

```bash
# Rust core + C99 ABI
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --no-default-features --target wasm32-unknown-unknown -- -D warnings
cargo test --locked --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo package --locked

# Python wheel + pytest
(cd bindings/python && cargo clippy --locked --all-targets --features extension-module -- -D warnings && maturin build --release --locked --out dist)

# WASM + Node.js tests
(cd bindings/wasm && cargo clippy --locked --target wasm32-unknown-unknown --all-targets -- -D warnings && ./build.sh && node --test tests/smoke.mjs)
```
