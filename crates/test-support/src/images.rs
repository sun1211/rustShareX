//! RGBA image type, PNG codec and the tolerance comparison of the golden harness (R3-02).
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/` `compareImages`.

/// Why an image could not be built, decoded or compared.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImageError {
    /// The pixel buffer length is not `width * height * 4`.
    #[error("pixel buffer holds {actual} bytes, {width}x{height} RGBA needs {expected}")]
    BadBuffer {
        /// Declared width.
        width: u32,
        /// Declared height.
        height: u32,
        /// Bytes required for the declared size.
        expected: usize,
        /// Bytes supplied.
        actual: usize,
    },
    /// The two images have different dimensions, so no pixel comparison is meaningful.
    #[error(
        "size mismatch: actual {actual_width}x{actual_height}, expected {expected_width}x{expected_height}"
    )]
    SizeMismatch {
        /// Width of the image under test.
        actual_width: u32,
        /// Height of the image under test.
        actual_height: u32,
        /// Width of the golden.
        expected_width: u32,
        /// Height of the golden.
        expected_height: u32,
    },
    /// The PNG stream is malformed or uses an unsupported layout.
    #[error("png: {0}")]
    Png(String),
}

/// An 8-bit RGBA image, rows top to bottom, straight (non-premultiplied) alpha.
#[derive(Clone, PartialEq, Eq)]
pub struct Rgba {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl std::fmt::Debug for Rgba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Print the size only: dumping the pixels would flood a failing assertion.
        write!(f, "Rgba({}x{})", self.width, self.height)
    }
}

impl Rgba {
    /// Wraps `data`, which must hold exactly `width * height * 4` bytes.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Self, ImageError> {
        let expected = (width as usize) * (height as usize) * 4;
        // A wrong length would make every later pixel index lie.
        if data.len() != expected {
            return Err(ImageError::BadBuffer {
                width,
                height,
                expected,
                actual: data.len(),
            });
        }
        Ok(Self { width, height, data })
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The raw RGBA bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Number of pixels.
    pub fn pixel_count(&self) -> usize {
        (self.width as usize) * (self.height as usize)
    }
}

/// How far an image may drift from its golden and still pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    /// A channel counts as differing when it moves by more than this.
    pub max_channel_delta: u8,
    /// Share of pixels (0.0 to 1.0) allowed to differ.
    pub max_differing_ratio: f64,
}

impl Tolerance {
    /// Integer and LUT effects: bit-exact (RF-30).
    pub const EXACT: Tolerance = Tolerance {
        max_channel_delta: 0,
        max_differing_ratio: 0.0,
    };

    /// Float-accumulating effects: one level per channel, at most 0.1% of pixels (RF-30).
    pub const FLOAT: Tolerance = Tolerance {
        max_channel_delta: 1,
        max_differing_ratio: 0.001,
    };
}

/// The measured distance between two images of equal size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diff {
    /// Largest per-channel difference over all pixels.
    pub max_channel_delta: u8,
    /// Pixels with at least one channel beyond the tolerance's channel delta.
    pub differing_pixels: usize,
    /// Pixels compared.
    pub total_pixels: usize,
    /// Peak signal-to-noise ratio in dB; infinite for identical images.
    pub psnr: f64,
    /// First differing pixel `(x, y)` in row order, if any.
    pub first_difference: Option<(u32, u32)>,
}

impl Diff {
    /// Share of pixels that differ, 0.0 for an empty image.
    pub fn differing_ratio(&self) -> f64 {
        // An empty image has nothing that can differ.
        if self.total_pixels == 0 {
            return 0.0;
        }
        self.differing_pixels as f64 / self.total_pixels as f64
    }

    /// True when the differing share stays within the tolerance.
    pub fn within(&self, tolerance: Tolerance) -> bool {
        self.differing_ratio() <= tolerance.max_differing_ratio
    }
}

/// Measures `actual` against `expected`; pixels differ when a channel moves by more than the tolerance delta.
pub fn compare_images(actual: &Rgba, expected: &Rgba, tolerance: Tolerance) -> Result<Diff, ImageError> {
    // Different dimensions cannot be compared pixel by pixel.
    if actual.width != expected.width || actual.height != expected.height {
        return Err(ImageError::SizeMismatch {
            actual_width: actual.width,
            actual_height: actual.height,
            expected_width: expected.width,
            expected_height: expected.height,
        });
    }
    let mut max_delta = 0u8;
    let mut differing = 0usize;
    let mut squared_sum = 0u64;
    let mut first = None;
    // Walk both buffers one pixel (four channels) at a time.
    for (index, (a, e)) in actual
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.data.as_chunks::<4>().0)
        .enumerate()
    {
        let mut pixel_max = 0u8;
        // Compare the four channels of this pixel.
        for (ca, ce) in a.iter().zip(e) {
            let delta = ca.abs_diff(*ce);
            pixel_max = pixel_max.max(delta);
            squared_sum += u64::from(delta) * u64::from(delta);
        }
        max_delta = max_delta.max(pixel_max);
        // Only a channel beyond the tolerated delta marks the pixel as differing.
        if pixel_max > tolerance.max_channel_delta {
            differing += 1;
            // Remember where the first miss is, for the failure message.
            if first.is_none() {
                let width = actual.width.max(1) as usize;
                first = Some(((index % width) as u32, (index / width) as u32));
            }
        }
    }
    let samples = actual.data.len() as f64;
    // PSNR = 10 * log10(255^2 / MSE); zero error is infinite quality.
    let psnr = if squared_sum == 0 {
        f64::INFINITY
    } else {
        10.0 * (255.0_f64 * 255.0 / (squared_sum as f64 / samples)).log10()
    };
    Ok(Diff {
        max_channel_delta: max_delta,
        differing_pixels: differing,
        total_pixels: actual.pixel_count(),
        psnr,
        first_difference: first,
    })
}

/// Builds the diff picture: pixels beyond the tolerance are opaque red, the rest a dimmed grey of the golden.
pub fn diff_image(actual: &Rgba, expected: &Rgba, tolerance: Tolerance) -> Result<Rgba, ImageError> {
    // Same size rule as the comparison.
    if actual.width != expected.width || actual.height != expected.height {
        return Err(ImageError::SizeMismatch {
            actual_width: actual.width,
            actual_height: actual.height,
            expected_width: expected.width,
            expected_height: expected.height,
        });
    }
    let mut out = Vec::with_capacity(actual.data.len());
    // One output pixel per input pixel.
    for (a, e) in actual
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.data.as_chunks::<4>().0)
    {
        let worst = a.iter().zip(e).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        // Beyond the tolerance: paint it red so it stands out.
        if worst > tolerance.max_channel_delta {
            out.extend_from_slice(&[255, 0, 0, 255]);
        } else {
            // Within tolerance: a quarter-brightness grey of the golden keeps the context visible.
            let grey = ((u32::from(e[0]) + u32::from(e[1]) + u32::from(e[2])) / 12) as u8;
            out.extend_from_slice(&[grey, grey, grey, 255]);
        }
    }
    Rgba::new(actual.width, actual.height, out)
}

/// Decodes a PNG of any colour type into 8-bit RGBA.
pub fn decode_png(bytes: &[u8]) -> Result<Rgba, ImageError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // Expand palettes and low bit depths, and strip 16-bit samples down to 8.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| ImageError::Png(e.to_string()))?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|e| ImageError::Png(e.to_string()))?;
    buffer.truncate(info.buffer_size());
    // Normalise every layout to RGBA.
    let data = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => buffer.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        // EXPAND removes palettes, so this is unreachable for a conforming decoder.
        png::ColorType::Indexed => return Err(ImageError::Png("palette was not expanded".to_owned())),
    };
    Rgba::new(info.width, info.height, data)
}

/// Encodes the image as an 8-bit RGBA PNG.
pub fn encode_png(image: &Rgba) -> Result<Vec<u8>, ImageError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| ImageError::Png(e.to_string()))?;
    writer
        .write_image_data(&image.data)
        .map_err(|e| ImageError::Png(e.to_string()))?;
    // Finish the stream so the IEND chunk is written before the buffer is used.
    writer.finish().map_err(|e| ImageError::Png(e.to_string()))?;
    Ok(out)
}
