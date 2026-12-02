# AGENTS.md

Standalone MIT-licensed Rust crate (`texturesgg/gx-texture`) for encoding,
decoding, and quantizing GameCube and Wii GX textures and TLUT palettes.

## Policy

- License: MIT (`Saavylab LLC`). Keep the crate standalone with no references to
  internal repositories or other `texturesgg` crates.
- Changes land via branch + PR (agents may merge once CI is green) or direct
  commits to `main` after local checks pass.
- `v*` release tags and crates.io publishing are owner-only.

## Conventions

- `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`.
- `rustfmt.toml` sets `max_width = 120`.
- Keep default dependencies minimal (`thiserror` only) and `rayon` opt-in behind
  the `parallel` feature so `wasm32-unknown-unknown` builds cleanly by default.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo clippy --locked --no-default-features --target wasm32-unknown-unknown -- -D warnings
cargo test --locked --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo package --locked
```
