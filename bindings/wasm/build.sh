#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

cargo build --release --target wasm32-unknown-unknown --locked

WASM="target/wasm32-unknown-unknown/release/gx_texture_wasm.wasm"
rm -rf pkg
mkdir -p pkg/web pkg/bundler pkg/nodejs

wasm-bindgen --target web --out-dir pkg/web --out-name gx_texture "$WASM"
wasm-bindgen --target bundler --out-dir pkg/bundler --out-name gx_texture "$WASM"
wasm-bindgen --target nodejs --out-dir pkg/nodejs --out-name gx_texture "$WASM"

cp package.json README.md ../../LICENSE pkg/
