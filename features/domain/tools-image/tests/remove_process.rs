//! R-01: the background remover runs a model through the platform's ML runtime.
//!
//! Spec: flow 15 §9 ("input resized to 1024 x 1024 ... model output mask min-max normalized to 0-1, resized back and
//! used as the alpha channel", "Auto tries GPU then CPU") and `$TS apps/desktop/src/imaging/host.ts` (`removeBackground`:
//! the session is kept for the same model and device; an undecodable picture is "The image could not be decoded").
//! The runtime is the platform's `FakeMl` (a model computed in plain Rust); the removal pipeline in front of it is real.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex, PoisonError};
use sx_feature_tools_image::real::PlatformProcess;
use sx_feature_tools_image::remover::RemoveProcess;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::FakeMl;
use sx_platform::ml::{MlDevice, MlInput, MlRuntime, MlSession, ModelSource, Tensor};
use sx_raster::RgbaImage;

/// The model file the tests name.
const MODEL: &str = "/models/halves.onnx";

/// Width and height of the model's square input and mask.
const SIDE: usize = 8;

/// The feeds a model was given: the input name and its dims, in order.
type Feeds = Arc<Mutex<Vec<(String, Vec<usize>)>>>;

/// A model of the 8x8 mask: the left half 0, the right half 1 (already inside 0..1, so only the stretch applies).
/// It records every feed it gets.
fn halves_model(seen: Feeds) -> FakeMl {
    let ml = FakeMl::new();
    ml.register(
        MODEL,
        None,
        MlInput {
            name: "input".to_owned(),
            dimensions: vec![1, 3, SIDE, SIDE],
        },
        Arc::new(move |inputs| {
            // What the pipeline fed: the name and the dims
            let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
            // One entry per fed tensor
            for (name, tensor) in inputs {
                seen.push((name.clone(), tensor.dims.clone()));
            }
            // The mask: columns 0..4 are 0, columns 4..8 are 1
            let data = (0..SIDE * SIDE)
                // The left half of each row is 0
                .map(|i| if i % SIDE < SIDE / 2 { 0.0 } else { 1.0 })
                .collect();
            vec![(
                "mask".to_owned(),
                Tensor {
                    data,
                    dims: vec![1, 1, SIDE, SIDE],
                },
            )]
        }),
    );
    ml
}

/// A runtime in front of another that records the loads and refuses the GPU.
struct Recording {
    inner: FakeMl,
    gpu_works: bool,
    loads: Mutex<Vec<&'static str>>,
}

impl MlRuntime for Recording {
    fn load(&self, model: &ModelSource, device: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
        // The device in the words the assertions use
        let name = if device == MlDevice::Gpu { "gpu" } else { "cpu" };
        self.loads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name);
        // The GPU provider can be missing on a machine
        if device == MlDevice::Gpu && !self.gpu_works {
            return Err(PlatformError::Io("CoreML is not available".to_owned()));
        }
        self.inner.load(model, device)
    }
}

/// A runtime over the halves model.
fn recording(gpu_works: bool) -> Arc<Recording> {
    Arc::new(Recording {
        inner: halves_model(Arc::default()),
        gpu_works,
        loads: Mutex::default(),
    })
}

/// A solid opaque red picture as PNG bytes.
fn red_png(width: u32, height: u32) -> Vec<u8> {
    let data = [255, 0, 0, 255].repeat((width * height) as usize);
    let image = RgbaImage::new(width, height, data).unwrap();
    sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap()
}

/// The pixel at (`x`, `y`) of a PNG.
fn pixel(png: &[u8], x: u32, y: u32) -> [u8; 4] {
    let image = sx_codecs::decode_image(png, false).unwrap();
    let start = ((y * image.width() + x) * 4) as usize;
    let rgba = &image.data()[start..start + 4];
    [rgba[0], rgba[1], rgba[2], rgba[3]]
}

/// Covers: [R-01][F-IMG-REMOVE][FS-15-09] the model's mask becomes the alpha of the picture at the picture's own size:
/// a 300 x 200 picture stays 300 x 200, the left of it is transparent, the right of it keeps its colour.
#[test]
fn the_models_mask_becomes_the_alpha_of_the_picture() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let process = PlatformProcess::new(Arc::new(halves_model(seen.clone())));
    let (png, device) = process.process(&red_png(300, 200), MODEL, "CPU").unwrap();
    let result = sx_codecs::decode_image(&png, false).unwrap();
    // The size of the input, not of the model
    assert_eq!((result.width(), result.height()), (300, 200));
    // Far left: the mask is 0; far right: the mask is 1 and the red is untouched
    assert_eq!(pixel(&png, 10, 100)[3], 0, "left is transparent");
    assert_eq!(pixel(&png, 290, 100), [255, 0, 0, 255], "right keeps its colour");
    assert_eq!(device, "CPU");
    // The model was fed its own input name and its 1x3x8x8 shape
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        [("input".to_owned(), vec![1, 3, SIDE, SIDE])]
    );
}

/// Covers: [R-01][F-IMG-REMOVE] Auto tries the GPU, then the CPU, and names the device that ran; an explicit GPU that
/// fails is an error, not a silent CPU run.
#[test]
fn auto_falls_back_to_the_cpu_and_an_explicit_gpu_does_not() {
    // 1. Auto with a GPU that fails: the CPU runs and the answer says so
    let runtime = recording(false);
    let process = PlatformProcess::new(runtime.clone());
    let (_, device) = process.process(&red_png(40, 30), MODEL, "Auto").unwrap();
    assert_eq!(device, "CPU (GPU unavailable)");
    assert_eq!(runtime.loads.lock().unwrap().as_slice(), ["gpu", "cpu"]);
    // 2. Auto with a GPU that works runs on it
    let process = PlatformProcess::new(recording(true));
    let (_, device) = process.process(&red_png(40, 30), MODEL, "Auto").unwrap();
    assert_eq!(device, "GPU");
    // 3. GPU only, and it fails: the message of the runtime surfaces
    let process = PlatformProcess::new(recording(false));
    let message = process.process(&red_png(40, 30), MODEL, "GPU").unwrap_err();
    assert!(message.contains("CoreML is not available"), "{message}");
}

/// Covers: [R-01][F-IMG-REMOVE] the loaded model is kept while the same file and device are used, and replaced when
/// either changes (`$TS` `cached`).
#[test]
fn the_model_stays_loaded_for_the_same_file_and_device() {
    let runtime = recording(true);
    let process = PlatformProcess::new(runtime.clone());
    let picture = red_png(40, 30);
    // Two removals with the same model and device load once
    process.process(&picture, MODEL, "CPU").unwrap();
    process.process(&picture, MODEL, "CPU").unwrap();
    assert_eq!(runtime.loads.lock().unwrap().as_slice(), ["cpu"]);
    // Another device loads again
    process.process(&picture, MODEL, "GPU").unwrap();
    assert_eq!(runtime.loads.lock().unwrap().as_slice(), ["cpu", "gpu"]);
}

/// Covers: [R-01][F-IMG-REMOVE] a model that is gone and a picture that is broken each give a message, and the next
/// removal still works.
#[test]
fn a_missing_model_and_a_broken_picture_give_messages_and_the_process_stays_usable() {
    let process = PlatformProcess::new(Arc::new(halves_model(Arc::default())));
    let picture = red_png(40, 30);
    // 1. A model file the runtime cannot find
    let message = process.process(&picture, "/models/gone.onnx", "CPU").unwrap_err();
    assert!(message.contains("/models/gone.onnx"), "{message}");
    // 2. Bytes that are no picture
    let message = process.process(&[1, 2, 3], MODEL, "CPU").unwrap_err();
    assert_eq!(message, "The image could not be decoded");
    // 3. The process is still usable
    assert!(process.process(&picture, MODEL, "CPU").is_ok());
}
