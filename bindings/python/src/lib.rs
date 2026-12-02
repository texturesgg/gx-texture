//! Python bindings for [`gx_texture`] built with PyO3 (`abi3-py311`).

use std::borrow::Cow;

use pyo3::buffer::PyBuffer;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// Raw `GXTexFmt` texture format supported by `gx_texture`.
#[pyclass(eq, eq_int, frozen, from_py_object, hash, name = "TextureFormat")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(clippy::upper_case_acronyms)]
pub enum PyTextureFormat {
    /// 4-bit intensity (`GX_TF_I4`, value `0`).
    I4 = 0,
    /// 8-bit intensity (`GX_TF_I8`, value `1`).
    I8 = 1,
    /// 4-bit intensity with 4-bit alpha (`GX_TF_IA4`, value `2`).
    IA4 = 2,
    /// 8-bit intensity with 8-bit alpha (`GX_TF_IA8`, value `3`).
    IA8 = 3,
    /// 16-bit RGB565 (`GX_TF_RGB565`, value `4`).
    RGB565 = 4,
    /// 16-bit RGB555 or ARGB3444 (`GX_TF_RGB5A3`, value `5`).
    RGB5A3 = 5,
    /// 32-bit RGBA8 (`GX_TF_RGBA8`, value `6`).
    RGBA8 = 6,
    /// 4-bit color-indexed (`GX_TF_C4`, value `8`).
    CI4 = 8,
    /// 8-bit color-indexed (`GX_TF_C8`, value `9`).
    CI8 = 9,
    /// 14-bit color-indexed in 16-bit words (`GX_TF_C14X2`, value `10`).
    CI14X2 = 10,
    /// GameCube DXT1 block compression (`GX_TF_CMPR`, value `14`).
    CMPR = 14,
}

impl From<PyTextureFormat> for gx_texture::TextureFormat {
    fn from(value: PyTextureFormat) -> Self {
        match value {
            PyTextureFormat::I4 => Self::I4,
            PyTextureFormat::I8 => Self::I8,
            PyTextureFormat::IA4 => Self::Ia4,
            PyTextureFormat::IA8 => Self::Ia8,
            PyTextureFormat::RGB565 => Self::Rgb565,
            PyTextureFormat::RGB5A3 => Self::Rgb5a3,
            PyTextureFormat::RGBA8 => Self::Rgba8,
            PyTextureFormat::CI4 => Self::Ci4,
            PyTextureFormat::CI8 => Self::Ci8,
            PyTextureFormat::CI14X2 => Self::Ci14x2,
            PyTextureFormat::CMPR => Self::Cmpr,
        }
    }
}

impl TryFrom<gx_texture::TextureFormat> for PyTextureFormat {
    type Error = PyErr;

    fn try_from(value: gx_texture::TextureFormat) -> Result<Self, Self::Error> {
        match value {
            gx_texture::TextureFormat::I4 => Ok(Self::I4),
            gx_texture::TextureFormat::I8 => Ok(Self::I8),
            gx_texture::TextureFormat::Ia4 => Ok(Self::IA4),
            gx_texture::TextureFormat::Ia8 => Ok(Self::IA8),
            gx_texture::TextureFormat::Rgb565 => Ok(Self::RGB565),
            gx_texture::TextureFormat::Rgb5a3 => Ok(Self::RGB5A3),
            gx_texture::TextureFormat::Rgba8 => Ok(Self::RGBA8),
            gx_texture::TextureFormat::Ci4 => Ok(Self::CI4),
            gx_texture::TextureFormat::Ci8 => Ok(Self::CI8),
            gx_texture::TextureFormat::Ci14x2 => Ok(Self::CI14X2),
            gx_texture::TextureFormat::Cmpr => Ok(Self::CMPR),
            _ => Err(PyValueError::new_err("unsupported GX texture format")),
        }
    }
}

#[pymethods]
impl PyTextureFormat {
    /// Converts a raw `GXTexFmt` numeric value into a `TextureFormat`.
    #[staticmethod]
    fn from_gx(value: u32) -> PyResult<Self> {
        let fmt = gx_texture::TextureFormat::from_gx(value).map_err(|e| PyValueError::new_err(e.to_string()))?;
        Self::try_from(fmt)
    }

    /// Returns the raw `GXTexFmt` numeric value.
    #[allow(clippy::wrong_self_convention)]
    fn to_gx(&self) -> u32 {
        gx_texture::TextureFormat::from(*self).to_gx()
    }

    /// Returns the conventional short name (for example `"CMPR"`).
    #[getter]
    fn name(&self) -> &'static str {
        gx_texture::TextureFormat::from(*self).name()
    }

    /// Returns `True` if this format indexes into a TLUT palette.
    #[getter]
    fn is_paletted(&self) -> bool {
        gx_texture::TextureFormat::from(*self).is_paletted()
    }

    /// Returns the maximum palette entries addressable by this format, or `None`.
    #[getter]
    fn palette_entries(&self) -> Option<usize> {
        gx_texture::TextureFormat::from(*self).palette_entries()
    }

    /// Returns `(width, height)` of one GX storage tile in texels.
    #[getter]
    fn tile_size(&self) -> (usize, usize) {
        let tile = gx_texture::TextureFormat::from(*self).tile_size();
        (tile.width, tile.height)
    }

    /// Returns `(width, height)` of the smallest independently encoded block in texels.
    #[getter]
    fn block_size(&self) -> (usize, usize) {
        let block = gx_texture::TextureFormat::from(*self).block_size();
        (block.width, block.height)
    }

    /// Returns stored bits per texel.
    #[getter]
    fn bits_per_texel(&self) -> u64 {
        gx_texture::TextureFormat::from(*self).bits_per_texel()
    }

    /// Returns the encoded byte length of a single `width` x `height` mip level.
    fn data_size(&self, width: u16, height: u16) -> PyResult<usize> {
        gx_texture::TextureFormat::from(*self)
            .data_size(width, height)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    /// Returns the total encoded byte length of a mipmap chain with `levels` mips.
    fn mipmap_data_size(&self, width: u16, height: u16, levels: u8) -> PyResult<usize> {
        gx_texture::TextureFormat::from(*self)
            .mipmap_data_size(width, height, levels)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }
}

/// Raw `GXTlutFmt` palette format supported by `gx_texture`.
#[pyclass(eq, eq_int, frozen, from_py_object, hash, name = "PaletteFormat")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(clippy::upper_case_acronyms)]
pub enum PyPaletteFormat {
    /// 8-bit intensity with 8-bit alpha (`GX_TL_IA8`, value `0`).
    IA8 = 0,
    /// 16-bit RGB565 (`GX_TL_RGB565`, value `1`).
    RGB565 = 1,
    /// 16-bit RGB555 or ARGB3444 (`GX_TL_RGB5A3`, value `2`).
    RGB5A3 = 2,
}

impl From<PyPaletteFormat> for gx_texture::PaletteFormat {
    fn from(value: PyPaletteFormat) -> Self {
        match value {
            PyPaletteFormat::IA8 => Self::Ia8,
            PyPaletteFormat::RGB565 => Self::Rgb565,
            PyPaletteFormat::RGB5A3 => Self::Rgb5a3,
        }
    }
}

impl TryFrom<gx_texture::PaletteFormat> for PyPaletteFormat {
    type Error = PyErr;

    fn try_from(value: gx_texture::PaletteFormat) -> Result<Self, Self::Error> {
        match value {
            gx_texture::PaletteFormat::Ia8 => Ok(Self::IA8),
            gx_texture::PaletteFormat::Rgb565 => Ok(Self::RGB565),
            gx_texture::PaletteFormat::Rgb5a3 => Ok(Self::RGB5A3),
            _ => Err(PyValueError::new_err("unsupported GX palette format")),
        }
    }
}

#[pymethods]
impl PyPaletteFormat {
    /// Converts a raw `GXTlutFmt` numeric value into a `PaletteFormat`.
    #[staticmethod]
    fn from_gx(value: u32) -> PyResult<Self> {
        let fmt = gx_texture::PaletteFormat::from_gx(value).map_err(|e| PyValueError::new_err(e.to_string()))?;
        Self::try_from(fmt)
    }

    /// Returns the raw `GXTlutFmt` numeric value.
    #[allow(clippy::wrong_self_convention)]
    fn to_gx(&self) -> u32 {
        gx_texture::PaletteFormat::from(*self).to_gx()
    }

    /// Returns the conventional short name (for example `"RGB5A3"`).
    #[getter]
    fn name(&self) -> &'static str {
        gx_texture::PaletteFormat::from(*self).name()
    }
}

/// How `I4` and `I8` textures populate the alpha channel when decoded to RGBA8.
#[pyclass(eq, eq_int, frozen, from_py_object, hash, name = "IntensityAlpha")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(clippy::upper_case_acronyms)]
pub enum PyIntensityAlpha {
    /// Emit opaque alpha (`[i, i, i, 255]`), suitable for image editors and PNG export.
    OPAQUE = 0,
    /// Replicate intensity into alpha (`[i, i, i, i]`), matching GX hardware sampling.
    REPLICATE = 1,
}

impl From<PyIntensityAlpha> for gx_texture::IntensityAlpha {
    fn from(value: PyIntensityAlpha) -> Self {
        match value {
            PyIntensityAlpha::OPAQUE => Self::Opaque,
            PyIntensityAlpha::REPLICATE => Self::Replicate,
        }
    }
}

/// Half-open rectangle of texels (`[x, x + width)` x `[y, y + height)`).
#[pyclass(eq, frozen, from_py_object, hash, name = "TexelRect")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PyTexelRect {
    /// Left edge in texels.
    #[pyo3(get)]
    pub x: u16,
    /// Top edge in texels.
    #[pyo3(get)]
    pub y: u16,
    /// Width in texels.
    #[pyo3(get)]
    pub width: u16,
    /// Height in texels.
    #[pyo3(get)]
    pub height: u16,
}

#[pymethods]
impl PyTexelRect {
    #[new]
    fn new(x: u16, y: u16, width: u16, height: u16) -> Self {
        Self { x, y, width, height }
    }

    fn __repr__(&self) -> String {
        format!(
            "TexelRect(x={}, y={}, width={}, height={})",
            self.x, self.y, self.width, self.height
        )
    }
}

impl From<PyTexelRect> for gx_texture::TexelRect {
    fn from(rect: PyTexelRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

/// Texture bytes re-encoded over an original, together with block-change counts.
#[pyclass(frozen, name = "TextureOverwrite")]
pub struct PyTextureOverwrite {
    bytes: Vec<u8>,
    /// Total storage blocks in the image.
    #[pyo3(get)]
    pub blocks: usize,
    /// Number of blocks whose encoded bytes changed.
    #[pyo3(get)]
    pub changed_blocks: usize,
}

#[pymethods]
impl PyTextureOverwrite {
    /// Resulting encoded GX texture bytes.
    #[getter]
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.bytes)
    }

    fn __repr__(&self) -> String {
        format!(
            "TextureOverwrite(bytes=<{} bytes>, blocks={}, changed_blocks={})",
            self.bytes.len(),
            self.blocks,
            self.changed_blocks
        )
    }
}

/// A quantized palette (flat RGBA8 bytes) and its big-endian GX TLUT bytes.
#[pyclass(frozen, name = "BuiltPalette")]
pub struct PyBuiltPalette {
    colors: Vec<u8>,
    tlut_bytes: Vec<u8>,
    /// Number of distinct colors in the palette.
    #[pyo3(get)]
    pub count: usize,
}

#[pymethods]
impl PyBuiltPalette {
    /// Decoded RGBA8 colors of the palette (`count * 4` bytes).
    #[getter]
    fn colors<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.colors)
    }

    /// Encoded big-endian 16-bit GX TLUT bytes (`requested_count * 2` bytes).
    #[getter]
    fn tlut_bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.tlut_bytes)
    }

    fn __repr__(&self) -> String {
        format!(
            "BuiltPalette(count={}, tlut_bytes=<{} bytes>)",
            self.count,
            self.tlut_bytes.len()
        )
    }
}

fn extract_bytes<'a, 'py>(py: Python<'py>, obj: &'a Bound<'py, PyAny>) -> PyResult<Cow<'a, [u8]>> {
    if let Ok(b) = obj.cast::<PyBytes>() {
        return Ok(Cow::Borrowed(b.as_bytes()));
    }
    let buffer = PyBuffer::<u8>::get(obj)?;
    Ok(Cow::Owned(buffer.to_vec(py)?))
}

fn extract_palette<'a, 'py>(
    py: Python<'py>,
    palette: Option<&'a Bound<'py, PyAny>>,
) -> PyResult<Option<Cow<'a, [u8]>>> {
    let Some(obj) = palette else {
        return Ok(None);
    };
    let bytes = extract_bytes(py, obj)?;
    if !bytes.len().is_multiple_of(4) {
        return Err(PyValueError::new_err(format!(
            "palette RGBA8 byte length ({}) must be a multiple of 4",
            bytes.len()
        )));
    }
    Ok(Some(bytes))
}

/// Decodes `count` big-endian 16-bit GX TLUT entries into `count * 4` RGBA8 bytes.
#[pyfunction]
fn decode_palette<'py>(
    py: Python<'py>,
    raw: &Bound<'py, PyAny>,
    format: PyPaletteFormat,
    count: u16,
) -> PyResult<Bound<'py, PyBytes>> {
    let raw_bytes = extract_bytes(py, raw)?;
    let fmt = gx_texture::PaletteFormat::from(format);
    let entries = py
        .detach(|| gx_texture::decode_palette(&raw_bytes, fmt, count))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let mut flat = Vec::with_capacity(entries.len() * 4);
    for entry in entries {
        flat.extend_from_slice(&entry);
    }
    Ok(PyBytes::new(py, &flat))
}

/// Decodes GX texel bytes into row-major RGBA8 (`width * height * 4` bytes).
#[pyfunction]
#[pyo3(signature = (raw, width, height, format, *, palette=None, intensity_alpha=PyIntensityAlpha::OPAQUE))]
fn decode<'py>(
    py: Python<'py>,
    raw: &Bound<'py, PyAny>,
    width: u16,
    height: u16,
    format: PyTextureFormat,
    palette: Option<&Bound<'py, PyAny>>,
    intensity_alpha: PyIntensityAlpha,
) -> PyResult<Bound<'py, PyBytes>> {
    let raw_bytes = extract_bytes(py, raw)?;
    let pal_bytes = extract_palette(py, palette)?;
    let fmt = gx_texture::TextureFormat::from(format);
    let options = gx_texture::DecodeOptions::new().with_intensity_alpha(intensity_alpha.into());
    let decoded = py
        .detach(|| {
            let pal_slice = pal_bytes.as_deref().map(|b| b.as_chunks::<4>().0);
            gx_texture::decode_with(&raw_bytes, width, height, fmt, pal_slice, options)
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(PyBytes::new(py, &decoded))
}

/// Encodes row-major RGBA8 pixels (`width * height * 4` bytes) into GX texel bytes.
#[pyfunction]
#[pyo3(signature = (rgba, width, height, format, *, palette=None))]
fn encode<'py>(
    py: Python<'py>,
    rgba: &Bound<'py, PyAny>,
    width: u16,
    height: u16,
    format: PyTextureFormat,
    palette: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyBytes>> {
    let rgba_bytes = extract_bytes(py, rgba)?;
    let pal_bytes = extract_palette(py, palette)?;
    let fmt = gx_texture::TextureFormat::from(format);
    let encoded = py
        .detach(|| {
            let pal_slice = pal_bytes.as_deref().map(|b| b.as_chunks::<4>().0);
            gx_texture::encode(&rgba_bytes, width, height, fmt, pal_slice)
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(PyBytes::new(py, &encoded))
}

/// Re-encodes `rgba` over `original`, keeping unchanged storage blocks byte-identical.
#[pyfunction]
#[pyo3(signature = (original, rgba, width, height, format, *, palette=None, dirty=None))]
#[allow(clippy::too_many_arguments)]
fn encode_over<'py>(
    py: Python<'py>,
    original: &Bound<'py, PyAny>,
    rgba: &Bound<'py, PyAny>,
    width: u16,
    height: u16,
    format: PyTextureFormat,
    palette: Option<&Bound<'py, PyAny>>,
    dirty: Option<PyTexelRect>,
) -> PyResult<PyTextureOverwrite> {
    let orig_bytes = extract_bytes(py, original)?;
    let rgba_bytes = extract_bytes(py, rgba)?;
    let pal_bytes = extract_palette(py, palette)?;
    let fmt = gx_texture::TextureFormat::from(format);
    let dirty_rect = dirty.map(gx_texture::TexelRect::from);
    let overwrite = py
        .detach(|| {
            let pal_slice = pal_bytes.as_deref().map(|b| b.as_chunks::<4>().0);
            gx_texture::encode_over(&orig_bytes, &rgba_bytes, width, height, fmt, pal_slice, dirty_rect)
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(PyTextureOverwrite {
        bytes: overwrite.bytes,
        blocks: overwrite.blocks,
        changed_blocks: overwrite.changed_blocks,
    })
}

/// Quantizes row-major RGBA8 pixels into a palette of at most `count` entries.
#[pyfunction]
fn build_palette<'py>(
    py: Python<'py>,
    rgba: &Bound<'py, PyAny>,
    format: PyPaletteFormat,
    count: usize,
) -> PyResult<PyBuiltPalette> {
    let rgba_bytes = extract_bytes(py, rgba)?;
    let fmt = gx_texture::PaletteFormat::from(format);
    let built = py
        .detach(|| gx_texture::build_palette(&rgba_bytes, fmt, count))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let count = built.colors.len();
    let mut flat = Vec::with_capacity(count * 4);
    for entry in built.colors {
        flat.extend_from_slice(&entry);
    }
    Ok(PyBuiltPalette {
        colors: flat,
        tlut_bytes: built.tlut_bytes,
        count,
    })
}

#[pymodule]
fn _gx_texture(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("MAX_PALETTE_ENTRIES", gx_texture::MAX_PALETTE_ENTRIES)?;
    m.add_class::<PyTextureFormat>()?;
    m.add_class::<PyPaletteFormat>()?;
    m.add_class::<PyIntensityAlpha>()?;
    m.add_class::<PyTexelRect>()?;
    m.add_class::<PyTextureOverwrite>()?;
    m.add_class::<PyBuiltPalette>()?;
    m.add_function(wrap_pyfunction!(decode, m)?)?;
    m.add_function(wrap_pyfunction!(decode_palette, m)?)?;
    m.add_function(wrap_pyfunction!(encode, m)?)?;
    m.add_function(wrap_pyfunction!(encode_over, m)?)?;
    m.add_function(wrap_pyfunction!(build_palette, m)?)?;
    Ok(())
}
