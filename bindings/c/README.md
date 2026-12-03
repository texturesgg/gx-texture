# `gx-texture` C99 ABI (`libgx_texture`)

Single-header C99 ABI over `gx-texture`. All functions write directly into
caller-owned buffers with zero allocator coupling, making it straightforward to
consume from C, C++, Zig, Swift, Go, and C#.

## Build from source

```bash
cargo build --release -p gx-texture-c
```

Outputs `target/release/libgx_texture.{a,so,dylib}` (or `gx_texture.{lib,dll}`
on Windows). Header lives at `include/gx_texture.h` (also bundled in the
`gx-texture` crate tarball and exported as `gx_texture::C_HEADER`).

Enable multi-threaded `rayon` encoding with `--features parallel`.

## Quick examples

### C / C++

```c
#include "gx_texture.h"

size_t out_len = 0;
gx_texture_data_size(GX_TEXTURE_FORMAT_CMPR, width, height, &out_len);
uint8_t *cmpr = malloc(out_len);
GxTextureResult rc = gx_texture_encode(
    rgba, (size_t)width * height * 4, width, height,
    GX_TEXTURE_FORMAT_CMPR, NULL, 0, cmpr, out_len
);
```

### Zig

```zig
const gx = @cImport(@cInclude("gx_texture.h"));
var out_len: usize = 0;
if (gx.gx_texture_data_size(gx.GX_TEXTURE_FORMAT_CMPR, width, height, &out_len) != gx.GX_TEXTURE_OK) {
    return error.GxTexture;
}
```

### C# (.NET P/Invoke)

```csharp
[DllImport("gx_texture", CallingConvention = CallingConvention.Cdecl)]
static extern int gx_texture_decode(
    ref byte raw, nuint rawLen, ushort width, ushort height, uint format,
    nint paletteRgba, nuint paletteEntries, nint options,
    ref byte outRgba, nuint outRgbaLen);
```
