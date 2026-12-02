import assert from "node:assert/strict";
import { createRequire } from "node:module";
import test from "node:test";

const require = createRequire(import.meta.url);
const gx = require("../pkg/nodejs/gx_texture.js");

test("format metadata and sizing", () => {
  assert.equal(gx.textureFormatName(gx.TextureFormat.Cmpr), "CMPR");
  assert.equal(gx.paletteFormatName(gx.PaletteFormat.Rgb5a3), "RGB5A3");
  assert.equal(gx.isPaletted(gx.TextureFormat.Ci8), true);
  assert.equal(gx.paletteEntries(gx.TextureFormat.Ci8), 256);
  assert.equal(gx.paletteEntries(gx.TextureFormat.Rgba8), undefined);
  assert.equal(gx.bitsPerTexel(gx.TextureFormat.Cmpr), 4);

  const tile = gx.tileSize(gx.TextureFormat.Cmpr);
  const block = gx.blockSize(gx.TextureFormat.Cmpr);
  assert.equal(tile.width, 8);
  assert.equal(tile.height, 8);
  assert.equal(block.width, 4);
  assert.equal(block.height, 4);

  assert.equal(gx.dataSize(gx.TextureFormat.Rgba8, 8, 8), 256);
  assert.equal(gx.mipmapDataSize(gx.TextureFormat.Rgba8, 16, 16, 3), 1024 + 256 + 64);
});

test("intensity alpha modes", () => {
  const raw = new Uint8Array(32);
  raw[0] = 0xf0;

  const opaque = gx.decode(raw, 8, 8, gx.TextureFormat.I4);
  assert.deepEqual(Array.from(opaque.slice(0, 8)), [255, 255, 255, 255, 0, 0, 0, 255]);

  const replicated = gx.decode(
    raw,
    8,
    8,
    gx.TextureFormat.I4,
    undefined,
    gx.IntensityAlpha.Replicate,
  );
  assert.deepEqual(Array.from(replicated.slice(0, 8)), [255, 255, 255, 255, 0, 0, 0, 0]);
});

test("palette quantization, CI4 round-trip, and CMPR encodeOver", () => {
  const rgba = new Uint8Array(8 * 8 * 4);
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 8; x++) {
      const idx = (y * 8 + x) * 4;
      const q = (y >= 4 ? 2 : 0) + (x >= 4 ? 1 : 0);
      rgba[idx + 0] = q === 0 || q === 3 ? 255 : 0;
      rgba[idx + 1] = q === 1 || q === 3 ? 255 : 0;
      rgba[idx + 2] = q === 2 ? 255 : 0;
      rgba[idx + 3] = 255;
    }
  }

  const built = gx.buildPalette(rgba, gx.PaletteFormat.Rgb565, 16);
  assert.equal(built.count, 4);
  assert.equal(built.colors.length, 4 * 4);
  assert.equal(built.tlutBytes.length, 16 * 2);

  const decodedPal = gx.decodePalette(built.tlutBytes, gx.PaletteFormat.Rgb565, 16);
  assert.deepEqual(decodedPal.slice(0, built.count * 4), built.colors);

  const ci4 = gx.encode(rgba, 8, 8, gx.TextureFormat.Ci4, decodedPal);
  assert.equal(ci4.length, gx.dataSize(gx.TextureFormat.Ci4, 8, 8));
  assert.deepEqual(gx.decode(ci4, 8, 8, gx.TextureFormat.Ci4, decodedPal), rgba);

  const cmpr = gx.encode(rgba, 8, 8, gx.TextureFormat.Cmpr);
  const edited = new Uint8Array(rgba);
  edited[0] = 0;
  edited[1] = 255;
  edited[2] = 255;

  const overwrite = gx.encodeOver(
    cmpr,
    edited,
    8,
    8,
    gx.TextureFormat.Cmpr,
    undefined,
    new gx.TexelRect(0, 0, 4, 4),
  );
  assert.equal(overwrite.blocks, 4);
  assert.equal(overwrite.changedBlocks, 1);
  assert.deepEqual(overwrite.bytes.slice(8), cmpr.slice(8));
});

test("validation errors throw", () => {
  assert.throws(() => gx.decode(new Uint8Array(32), 8, 8, gx.TextureFormat.Ci4));
  assert.throws(() => gx.decode(new Uint8Array(32), 8, 8, gx.TextureFormat.Ci4, new Uint8Array(3)));
  assert.throws(() => gx.buildPalette(new Uint8Array(0), gx.PaletteFormat.Rgb565, 16));
});
