//! Background removal around an ML model: input shape from the model, ImageNet normalisation, the output tensor as an alpha
//! mask and the mask applied to the picture. The inference itself stays behind [`MlRuntime`] (the ONNX runtime is R9-02).
//!
//! Original: `BackgroundRemovalService`. Ported from: `$TS packages/core/src/features/tools/background-removal/pre-post.ts`.

use crate::draw::{draw_image_rect, render_surface, with_raster_image};
use crate::error::ToolError;
use crate::geometry::Rect;
use sx_raster::{BlendMode, Paint, RgbaImage, Sampling};
use thiserror::Error;

/// Original: `Mean` (ImageNet), single precision.
pub const MODEL_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
/// Original: `StandardDeviation` (ImageNet), single precision.
pub const MODEL_STANDARD_DEVIATION: [f32; 3] = [0.229, 0.224, 0.225];

/// The input size used when the model leaves a dimension dynamic.
const FALLBACK_SIZE: u32 = 1024;

/// A failure reported by the model runtime.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct MlError(pub String);

/// Original: `BackgroundRemovalModel`: a model file shown as "name (size)".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundRemovalModel {
    /// Full path of the model file.
    pub file_path: String,
    /// Name of the file.
    pub file_name: String,
    /// Size in bytes.
    pub file_size: u64,
}

/// Original: `FormatFileSize`: B / KB / MB / GB with 1024 steps; whole bytes, one decimal otherwise (a trailing ".0" is dropped).
pub fn format_file_size(size: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = size as f64;
    let mut unit = 0;
    // Step up while the value is at least 1024
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let name = UNITS.get(unit).copied().unwrap_or("GB");
    // Bytes are whole numbers
    if unit == 0 {
        return format!("{size} {name}");
    }
    // One decimal, ties rounded up like `toFixed(1)`
    let tenths = (value * 10.0 + 0.5).floor() as u64;
    // A trailing ".0" is dropped
    if tenths.is_multiple_of(10) {
        format!("{} {name}", tenths / 10)
    } else {
        format!("{}.{} {name}", tenths / 10, tenths % 10)
    }
}

/// Original: the model list entry text.
pub fn model_display_name(model: &BackgroundRemovalModel) -> String {
    format!("{} ({})", model.file_name, format_file_size(model.file_size))
}

/// The picture size and layout a model wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputShape {
    /// Input width.
    pub width: u32,
    /// Input height.
    pub height: u32,
    /// True for (batch, height, width, channels).
    pub channels_last: bool,
}

/// A dimension, or 1024 when it is dynamic (zero or negative) or too large to be a size.
fn dimension_or_fallback(value: i64) -> u32 {
    u32::try_from(value)
        .ok()
        .filter(|v| *v > 0)
        .unwrap_or(FALLBACK_SIZE)
}

/// Original: `ResolveInputShape`: 1024 x 1024 channels-first unless the model says better; -1 / 0 dimensions are dynamic.
pub fn resolve_input_shape(dimensions: &[i64]) -> InputShape {
    let fallback = InputShape {
        width: FALLBACK_SIZE,
        height: FALLBACK_SIZE,
        channels_last: false,
    };
    // Only 4-D inputs are understood
    let [_, d1, d2, d3] = dimensions else {
        return fallback;
    };
    // Channels sit at index 1 unless only index 3 has three of them
    let channels_last = *d1 != 3 && *d3 == 3;
    // Which dimensions are height and width depends on the layout
    let (height, width) = if channels_last { (*d1, *d2) } else { (*d2, *d3) };
    InputShape {
        width: dimension_or_fallback(width),
        height: dimension_or_fallback(height),
        channels_last,
    }
}

/// A float tensor.
#[derive(Clone, Debug, PartialEq)]
pub struct Tensor {
    /// Values in row-major order.
    pub data: Vec<f32>,
    /// Dimensions.
    pub dims: Vec<i64>,
}

/// One channel as the model wants it: unpremultiplied, scaled to 0..1, normalised.
fn normalize(premultiplied: u8, scale: f32, channel: usize) -> f32 {
    let value = (f32::from(premultiplied) * scale).min(255.0) / 255.0;
    let mean = MODEL_MEAN.get(channel).copied().unwrap_or(0.0);
    let deviation = MODEL_STANDARD_DEVIATION.get(channel).copied().unwrap_or(1.0);
    (value - mean) / deviation
}

/// Original: `CreateInputTensor`: RGB normalised with the ImageNet mean and deviation. The original reads premultiplied
/// pixels and scales them back by 255 / alpha (partially transparent pixels only); reproduced from the premultiplied bytes.
pub fn create_input_tensor(image: &RgbaImage, channels_last: bool) -> Tensor {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let pixels = width * height;
    let mut values = vec![0.0_f32; pixels * 3];
    let pixel_data = image.data();
    // Each pixel fills three entries
    for (p, pixel) in pixel_data.as_chunks::<4>().0.iter().enumerate() {
        let alpha = pixel.get(3).copied().unwrap_or(255);
        // Partially transparent pixels are scaled back from their premultiplied value
        let scale = if alpha > 0 && alpha < 255 {
            255.0_f32 / f32::from(alpha)
        } else {
            1.0
        };
        // Each of the three colour channels
        for channel in 0..3 {
            let straight = u16::from(pixel.get(channel).copied().unwrap_or(0));
            let premultiplied = ((straight * u16::from(alpha) + 127) / 255) as u8;
            let value = normalize(premultiplied, scale, channel);
            // Channels-last interleaves, channels-first keeps three planes
            let index = if channels_last {
                p * 3 + channel
            } else {
                channel * pixels + p
            };
            // Stay inside the buffer
            if let Some(slot) = values.get_mut(index) {
                *slot = value;
            }
        }
    }
    let (h, w) = (i64::from(image.height()), i64::from(image.width()));
    Tensor {
        data: values,
        // The dimensions follow the layout
        dims: if channels_last {
            vec![1, h, w, 3]
        } else {
            vec![1, 3, h, w]
        },
    }
}

/// The mask size of an output tensor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputShape {
    /// Mask width.
    pub width: i64,
    /// Mask height.
    pub height: i64,
}

/// Original: `ResolveOutputShape`: the mask width and height from the output dimensions.
pub fn resolve_output_shape(dimensions: &[i64]) -> OutputShape {
    let n = dimensions.len();
    let at = |from_end: usize| n.checked_sub(from_end).and_then(|i| dimensions.get(i)).copied();
    // Four or more dimensions: a trailing 1 behind a larger third-from-last makes the layout channels-last
    if n >= 4 {
        let (last, third, second) = (at(1).unwrap_or(1), at(3).unwrap_or(1), at(2).unwrap_or(1));
        let channels_last = last == 1 && third > 1;
        // The layout decides which of the two is the height
        return OutputShape {
            // Third-from-last is the height when channels are last
            height: if channels_last { third } else { second },
            // Otherwise the width is the last dimension
            width: if channels_last { second } else { last },
        };
    }
    // Two or three: height then width at the end
    if n >= 2 {
        return OutputShape {
            height: at(2).unwrap_or(1),
            width: at(1).unwrap_or(1),
        };
    }
    OutputShape { width: 1, height: 1 }
}

/// Original: `CreateMaskBitmap`: values below zero are logits and go through a sigmoid; the values are then stretched to 0..1
/// between their minimum and maximum and written as the alpha of a black image (rounded half to even).
pub fn create_mask(output: &Tensor) -> Result<RgbaImage, ToolError> {
    let shape = resolve_output_shape(&output.dims);
    // A zero or negative size cannot hold a mask
    if shape.width <= 0 || shape.height <= 0 {
        return Err(ToolError::Mask("The ONNX model returned an invalid mask size."));
    }
    // A size that does not fit 32 bits cannot be a mask either
    let (Ok(width), Ok(height)) = (u32::try_from(shape.width), u32::try_from(shape.height)) else {
        // Same message as a zero size
        return Err(ToolError::Mask("The ONNX model returned an invalid mask size."));
    };
    // Fewer values than pixels (an overflowing count is certainly more than the model returned)
    let pixels = (width as usize).checked_mul(height as usize);
    // The model must have returned a value for every pixel
    let Some(pixels) = pixels.filter(|p| *p <= output.data.len()) else {
        // Report what is missing
        return Err(ToolError::Mask("The ONNX model returned an incomplete mask."));
    };
    let mut values: Vec<f32> = output.data.iter().take(pixels).copied().collect();
    let range_of = |v: &[f32]| {
        v.iter()
            .fold((f32::MAX, -f32::MAX), |(lo, hi), x| (lo.min(*x), hi.max(*x)))
    };
    let (mut min, mut max) = range_of(&values);
    // Negative outputs are logits: squash them with a sigmoid and measure the range again
    if min < 0.0 {
        // Computed in double precision like the original, stored as single
        for v in &mut values {
            *v = (1.0 / (1.0 + (-f64::from(*v)).exp())) as f32;
        }
        (min, max) = range_of(&values);
    }
    let range = (max - min).max(0.000_001);
    let mut data = Vec::with_capacity(pixels * 4);
    // Alpha is the normalised value; colours stay black
    for v in &values {
        let t = ((*v - min) / range).clamp(0.0, 1.0);
        let alpha = (f64::from(t) * 255.0).round_ties_even();
        data.extend([0, 0, 0, alpha as u8]);
    }
    Ok(RgbaImage::new(width, height, data)?)
}

/// Original: `ResizeBitmap`: Catmull-Rom; the same size is copied.
pub fn resize_for_model(image: &RgbaImage, width: u32, height: u32) -> Result<RgbaImage, ToolError> {
    // The same size needs no drawing
    if image.width() == width && image.height() == height {
        return Ok(image.clone());
    }
    let whole = |w: u32, h: u32| Rect {
        x: 0.0,
        y: 0.0,
        width: f64::from(w),
        height: f64::from(h),
    };
    render_surface(width, height, |surface| {
        draw_image_rect(
            surface,
            image,
            whole(image.width(), image.height()),
            whole(width, height),
            Sampling::CatmullRom,
        )
    })
}

/// Original: `ApplyAlphaMask`: the picture keeps its colours and its alpha is multiplied by the mask's alpha (DstIn).
pub fn apply_alpha_mask(source: &RgbaImage, mask: &RgbaImage) -> Result<RgbaImage, ToolError> {
    render_surface(source.width(), source.height(), |surface| {
        with_raster_image(source, |raster| {
            surface.draw_image(raster, 0.0, 0.0, None)?;
            Ok(())
        })?;
        // The mask keeps only the destination where it is opaque
        let paint = Paint {
            blend_mode: BlendMode::DstIn,
            ..Paint::default()
        };
        with_raster_image(mask, |raster| {
            surface.draw_image(raster, 0.0, 0.0, Some(&paint))?;
            Ok(())
        })
    })
}

/// An inference session.
pub trait MlSession {
    /// Runs the model with the named input tensor and returns its outputs in order.
    fn run(&self, input_name: &str, input: &Tensor) -> Result<Vec<Tensor>, MlError>;
}

/// The input tensor of the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovalInput {
    /// Name of the model's first input tensor.
    pub input_name: String,
    /// Its dimensions (-1 or 0 for dynamic ones).
    pub dimensions: Vec<i64>,
}

/// Original: `RunModel`: resize to the model input, normalise, run, make the mask from the first output, resize it to the
/// picture and apply it.
pub fn remove_background<S: MlSession + ?Sized>(
    source: &RgbaImage,
    session: &S,
    input: &RemovalInput,
) -> Result<RgbaImage, ToolError> {
    let shape = resolve_input_shape(&input.dimensions);
    let resized = resize_for_model(source, shape.width, shape.height)?;
    let tensor = create_input_tensor(&resized, shape.channels_last);
    let outputs = session.run(&input.input_name, &tensor)?;
    // The model returned nothing usable
    let Some(first) = outputs.first() else {
        return Err(ToolError::Mask(
            "The ONNX model did not return a usable output tensor.",
        ));
    };
    let mask = create_mask(first)?;
    apply_alpha_mask(source, &resize_for_model(&mask, source.width(), source.height())?)
}

/// Original: `BackgroundRemovalDevice`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundRemovalDevice {
    /// GPU when it works, else CPU.
    Auto,
    /// GPU only.
    Gpu,
    /// CPU only.
    Cpu,
}

/// The device a session is loaded on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MlDevice {
    /// GPU provider.
    Gpu,
    /// CPU provider.
    Cpu,
}

/// Loads model sessions.
pub trait MlRuntime {
    /// The session type of this runtime.
    type Session: MlSession;

    /// Loads the model on the device.
    fn load(&self, model: &str, device: MlDevice) -> Result<Self::Session, MlError>;
}

/// A loaded session and what the window shows about it.
pub struct LoadedSession<S> {
    /// The session.
    pub session: S,
    /// "CPU", "GPU" or "CPU (GPU unavailable)".
    pub execution_device: String,
}

/// Original: `CreateSession`: CPU on request, GPU on request (errors surface), Auto tries the GPU and falls back to the CPU.
pub fn load_session<R: MlRuntime>(
    runtime: &R,
    model: &str,
    device: BackgroundRemovalDevice,
) -> Result<LoadedSession<R::Session>, MlError> {
    let loaded = |session, name: &str| LoadedSession {
        session,
        execution_device: name.to_owned(),
    };
    // Explicit devices, then Auto
    match device {
        BackgroundRemovalDevice::Cpu => Ok(loaded(runtime.load(model, MlDevice::Cpu)?, "CPU")),
        BackgroundRemovalDevice::Gpu => Ok(loaded(runtime.load(model, MlDevice::Gpu)?, "GPU")),
        BackgroundRemovalDevice::Auto => match runtime.load(model, MlDevice::Gpu) {
            Ok(session) => Ok(loaded(session, "GPU")),
            // The GPU failed: the CPU takes over
            Err(_) => Ok(loaded(
                runtime.load(model, MlDevice::Cpu)?,
                "CPU (GPU unavailable)",
            )),
        },
    }
}
