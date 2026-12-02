# `@texturesgg/gx-texture` (WebAssembly / JS / TypeScript)

Single-threaded WebAssembly build of `gx-texture` with full TypeScript
definitions. Ships `web`, `bundler`, and `nodejs` entrypoints with no
`SharedArrayBuffer` requirement.

## Usage

### Browser (ESM)

```ts
import init, { TextureFormat, decode } from "@texturesgg/gx-texture/web";

await init();
const rgba = decode(cmprBytes, width, height, TextureFormat.Cmpr);
```

### Node.js

```js
const { TextureFormat, encode, decode } = require("@texturesgg/gx-texture");
const cmpr = encode(rgba, width, height, TextureFormat.Cmpr);
```

## Build from source

```bash
./bindings/wasm/build.sh
node --test bindings/wasm/tests/smoke.mjs
```
