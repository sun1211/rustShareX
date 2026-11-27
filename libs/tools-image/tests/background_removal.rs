//! Background removal pre and post processing around an ML session. Ported from `$TS` `[F-T-17]` in
//! `packages/core/test/tools/image-comparer.test.ts` and `apps/desktop/test/background-removal.test.ts`; the real ONNX
//! model (R9-02) is replaced by a session that computes the mean over the channels, like the original's tiny fixture
//! model (the inference is a port, not the thing under test here).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::missing_docs_in_private_items
)]

use std::cell::RefCell;
use sx_codecs::{PngOptions, decode_image, encode_png};
use sx_raster::RgbaImage;
use sx_tools_image::{
    BackgroundRemovalDevice, BackgroundRemovalModel, MODEL_MEAN, MODEL_STANDARD_DEVIATION, MlDevice, MlError,
    MlRuntime, MlSession, RemovalInput, Tensor, ToolError, apply_alpha_mask, create_input_tensor,
    create_mask, format_file_size, load_session, model_display_name, remove_background, resize_for_model,
    resolve_input_shape, resolve_output_shape,
};

fn px(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    [
        image.data()[i],
        image.data()[i + 1],
        image.data()[i + 2],
        image.data()[i + 3],
    ]
}

fn alphas(image: &RgbaImage) -> Vec<u8> {
    image.data().chunks(4).map(|p| p[3]).collect()
}

fn tensor(data: &[f32], dims: &[i64]) -> Tensor {
    Tensor {
        data: data.to_vec(),
        dims: dims.to_vec(),
    }
}

/// White left half, black right half.
fn halves() -> RgbaImage {
    let mut data = Vec::new();
    // Rows, then columns
    for _ in 0..16 {
        for x in 0..16 {
            // White on the left half, black on the right
            let v = if x < 8 { 255 } else { 0 };
            data.extend([v, v, v, 255]);
        }
    }
    RgbaImage::new(16, 16, data).unwrap()
}

/// The fixture model: 1x3x8x8 in, the mean over the channels as a 1x1x8x8 mask.
struct MeanSession {
    calls: RefCell<Vec<(String, Vec<i64>)>>,
}

impl MlSession for MeanSession {
    fn run(&self, input_name: &str, input: &Tensor) -> Result<Vec<Tensor>, MlError> {
        self.calls
            .borrow_mut()
            .push((input_name.to_owned(), input.dims.clone()));
        let plane = 64;
        let mean = (0..plane)
            .map(|i| (input.data[i] + input.data[plane + i] + input.data[2 * plane + i]) / 3.0)
            .collect::<Vec<_>>();
        Ok(vec![tensor(&mean, &[1, 1, 8, 8])])
    }
}

fn mean_session() -> MeanSession {
    MeanSession {
        calls: RefCell::new(Vec::new()),
    }
}

fn input() -> RemovalInput {
    RemovalInput {
        input_name: "input".to_owned(),
        dimensions: vec![1, 3, 8, 8],
    }
}

/// Covers: [F-T-17]
#[test]
fn file_sizes_are_formatted_like_the_original() {
    // Ported: byte, KB, MB, GB
    assert_eq!(format_file_size(512), "512 B");
    assert_eq!(format_file_size(1536), "1.5 KB");
    assert_eq!(format_file_size(1024 * 1024 * 3), "3 MB");
    assert_eq!(format_file_size(1024 * 1024 * 1024 * 9 / 4), "2.3 GB");
    let model = BackgroundRemovalModel {
        file_path: "/m/u2net.onnx".to_owned(),
        file_name: "u2net.onnx".to_owned(),
        file_size: 176_000_000,
    };
    assert_eq!(model_display_name(&model), "u2net.onnx (167.8 MB)");
    // Edge: the boundaries and the largest value (GB is the last unit)
    assert_eq!(format_file_size(0), "0 B");
    assert_eq!(format_file_size(1023), "1023 B");
    assert_eq!(format_file_size(1024), "1 KB");
    assert_eq!(format_file_size(u64::MAX), "17179869184 GB");
}

/// Covers: [F-T-17]
#[test]
fn shapes_are_read_channels_first_or_last_and_dynamic_dimensions_fall_back() {
    // Ported: shapes of common models
    let shape = resolve_input_shape(&[1, 3, 320, 256]);
    assert_eq!(
        (shape.width, shape.height, shape.channels_last),
        (256, 320, false)
    );
    let shape = resolve_input_shape(&[1, 512, 384, 3]);
    assert_eq!((shape.width, shape.height, shape.channels_last), (384, 512, true));
    let shape = resolve_input_shape(&[-1, 3, -1, -1]);
    assert_eq!(
        (shape.width, shape.height, shape.channels_last),
        (1024, 1024, false)
    );
    let shape = resolve_input_shape(&[3, 10, 10]);
    assert_eq!(
        (shape.width, shape.height, shape.channels_last),
        (1024, 1024, false)
    );
    // Edge: a zero dimension is dynamic, a huge one is clamped by the caller, none of it panics
    let shape = resolve_input_shape(&[1, 3, 0, 0]);
    assert_eq!((shape.width, shape.height), (1024, 1024));
    assert_eq!(resolve_input_shape(&[]).width, 1024);
    // Output shapes
    let out = |dims: &[i64]| {
        let s = resolve_output_shape(dims);
        (s.width, s.height)
    };
    assert_eq!(out(&[1, 1, 4, 6]), (6, 4));
    assert_eq!(out(&[1, 4, 6, 1]), (6, 4));
    assert_eq!(out(&[4, 6]), (6, 4));
    assert_eq!(out(&[5]), (1, 1));
    assert_eq!(out(&[]), (1, 1));
}

/// Covers: [F-T-17]
#[test]
fn the_input_tensor_is_normalized_in_the_requested_layout() {
    // Ported: a 2x1 picture, one white and one black pixel
    let image = RgbaImage::new(2, 1, vec![255, 255, 255, 255, 0, 0, 0, 255]).unwrap();
    let first = create_input_tensor(&image, false);
    assert_eq!(first.dims, vec![1, 3, 1, 2]);
    let near = |a: f32, b: f64| assert!((f64::from(a) - b).abs() < 1e-5, "{a} vs {b}");
    near(first.data[0], (1.0 - 0.485) / 0.229);
    near(first.data[1], (0.0 - 0.485) / 0.229);
    near(first.data[2], (1.0 - 0.456) / 0.224);
    near(first.data[4], (1.0 - 0.406) / 0.225);
    let last = create_input_tensor(&image, true);
    assert_eq!(last.dims, vec![1, 1, 2, 3]);
    near(last.data[0], (1.0 - 0.485) / 0.229);
    near(last.data[3], (0.0 - 0.485) / 0.229);
    // Ported: a half transparent pixel is scaled back from its premultiplied value
    let half = create_input_tensor(&RgbaImage::new(1, 1, vec![200, 100, 50, 128]).unwrap(), false);
    let premultiplied = (200 * 128 + 127) / 255;
    near(
        half.data[0],
        (f64::from(premultiplied as f32 * (255.0_f32 / 128.0)) / 255.0 - 0.485) / 0.229,
    );
    // The constants are the ImageNet values in single precision
    assert_eq!(MODEL_MEAN, [0.485_f32, 0.456, 0.406]);
    assert_eq!(MODEL_STANDARD_DEVIATION, [0.229_f32, 0.224, 0.225]);
    // Edge: a fully transparent pixel is black (premultiplied zero), and 1xN works
    let clear = create_input_tensor(&RgbaImage::new(1, 3, [9, 9, 9, 0].repeat(3)).unwrap(), true);
    near(clear.data[0], (0.0 - 0.485) / 0.229);
    assert_eq!(clear.data.len(), 9);
}

/// Covers: [F-T-17]
#[test]
fn the_output_becomes_an_alpha_mask_with_a_sigmoid_for_negative_values() {
    // Ported: a plain 0..1 map, stretched to 0..255
    let plain = create_mask(&tensor(&[0.0, 0.5, 1.0, 0.25], &[1, 1, 2, 2])).unwrap();
    assert_eq!(alphas(&plain), vec![0, 128, 255, 64]);
    assert_eq!(&px(&plain, 0, 0)[..3], &[0, 0, 0]);
    // Ported: logits squash to ~0 and ~1, then stretch
    assert_eq!(
        alphas(&create_mask(&tensor(&[-10.0, 10.0], &[1, 2])).unwrap()),
        vec![0, 255]
    );
    // The sigmoid is visible in the middle value: stretching the raw logits would give 191 (found by a mutation check)
    assert_eq!(
        alphas(&create_mask(&tensor(&[-4.0, -1.0, 0.0], &[1, 3])).unwrap()),
        vec![0, 133, 255]
    );
    // Ported: a flat map has no range, everything is 0
    assert_eq!(
        alphas(&create_mask(&tensor(&[0.7, 0.7], &[1, 2])).unwrap()),
        vec![0, 0]
    );
    // Failure paths
    assert_eq!(
        create_mask(&tensor(&[1.0], &[2, 2])).unwrap_err(),
        ToolError::Mask("The ONNX model returned an incomplete mask.")
    );
    assert_eq!(
        create_mask(&tensor(&[1.0], &[0, 2])).unwrap_err(),
        ToolError::Mask("The ONNX model returned an invalid mask size.")
    );
    // Edge: absurd dimensions are an error, not an allocation
    assert!(create_mask(&tensor(&[1.0], &[1, 1, 100_000, 100_000])).is_err());
    assert!(create_mask(&tensor(&[1.0], &[i64::MAX, i64::MAX])).is_err());
    // Edge: 1xN
    assert_eq!(
        alphas(&create_mask(&tensor(&[0.0, 1.0, 0.5], &[1, 3])).unwrap()),
        vec![0, 255, 128]
    );
}

/// Covers: [F-T-17]
#[test]
fn resizing_for_the_model_copies_the_same_size_and_the_mask_multiplies_the_alpha() {
    let source = halves();
    // Same size is an exact copy
    assert_eq!(resize_for_model(&source, 16, 16).unwrap().data(), source.data());
    let small = resize_for_model(&source, 8, 8).unwrap();
    assert_eq!((small.width(), small.height()), (8, 8));
    assert_eq!(px(&small, 1, 4), [255, 255, 255, 255]);
    // The mask: opaque keeps, transparent removes, half halves
    let mask = RgbaImage::new(
        16,
        16,
        [0, 0, 0, 255]
            .repeat(128)
            .into_iter()
            .chain([0, 0, 0, 0].repeat(128))
            .collect(),
    )
    .unwrap();
    let cut = apply_alpha_mask(&source, &mask).unwrap();
    assert_eq!(px(&cut, 5, 3), [255, 255, 255, 255]);
    assert_eq!(px(&cut, 5, 12)[3], 0);
    let half = apply_alpha_mask(
        &source,
        &RgbaImage::new(16, 16, [0, 0, 0, 128].repeat(256)).unwrap(),
    )
    .unwrap();
    assert!(px(&half, 2, 2)[3].abs_diff(128) <= 1);
    // Edge: a zero target is an error
    assert!(resize_for_model(&source, 0, 4).is_err());
}

/// Covers: [F-T-17][FS-15-09]
#[test]
fn removing_the_background_keeps_the_white_half_and_clears_the_black_half() {
    // Scenario: the fixture model sees the 16x16 picture resized to 8x8
    let session = mean_session();
    let result = remove_background(&halves(), &session, &input()).unwrap();
    assert_eq!((result.width(), result.height()), (16, 16));
    // Alpha follows the mask: high on the white side, low on the black side
    assert!(px(&result, 2, 8)[3] > 200);
    assert!(px(&result, 13, 8)[3] < 55);
    // The model got the named input in its own shape
    assert_eq!(session.calls.borrow()[0], ("input".to_owned(), vec![1, 3, 8, 8]));
}

/// Covers: [F-T-17][FS-15-09]
#[test]
fn a_real_png_file_goes_through_the_removal_and_back_to_a_file() {
    // Scenario: file in, file out
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let input_path = dir.join("bg_in.png");
    let output_path = dir.join("bg_out.png");
    // The picture is written, read and decoded like a user's file
    let png = encode_png(&halves(), &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    std::fs::write(&input_path, png).unwrap();
    let source = decode_image(&std::fs::read(&input_path).unwrap(), true).unwrap();
    // The removal runs on the decoded file
    let result = remove_background(&source, &mean_session(), &input()).unwrap();
    // The result goes back to a file
    let bytes = encode_png(&result, &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    std::fs::write(&output_path, bytes).unwrap();
    let back = decode_image(&std::fs::read(&output_path).unwrap(), false).unwrap();
    assert_eq!(back.data(), result.data());
    std::fs::remove_file(input_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

struct FixedSession(Vec<Tensor>);

impl MlSession for FixedSession {
    fn run(&self, _: &str, _: &Tensor) -> Result<Vec<Tensor>, MlError> {
        Ok(self.0.clone())
    }
}

struct FailingSession;

impl MlSession for FailingSession {
    fn run(&self, _: &str, _: &Tensor) -> Result<Vec<Tensor>, MlError> {
        Err(MlError("boom".to_owned()))
    }
}

/// Covers: [F-T-17]
#[test]
fn unusable_model_results_are_typed_errors() {
    let source = halves();
    // Failure paths: no output, an incomplete output, a failing model
    assert_eq!(
        remove_background(&source, &FixedSession(vec![]), &input()).unwrap_err(),
        ToolError::Mask("The ONNX model did not return a usable output tensor.")
    );
    assert!(matches!(
        remove_background(
            &source,
            &FixedSession(vec![tensor(&[1.0], &[1, 1, 4, 4])]),
            &input()
        ),
        Err(ToolError::Mask(_))
    ));
    assert_eq!(
        remove_background(&source, &FailingSession, &input()).unwrap_err(),
        ToolError::Ml(MlError("boom".to_owned()))
    );
}

/// A runtime whose GPU provider can be switched off; records the devices it was asked for.
struct Runtime {
    gpu_works: bool,
    asked: RefCell<Vec<MlDevice>>,
}

impl MlRuntime for Runtime {
    type Session = FailingSession;

    fn load(&self, _model: &str, device: MlDevice) -> Result<FailingSession, MlError> {
        self.asked.borrow_mut().push(device);
        // Only the GPU request can fail
        if device == MlDevice::Gpu && !self.gpu_works {
            return Err(MlError("no gpu".to_owned()));
        }
        Ok(FailingSession)
    }
}

/// Covers: [F-T-17]
#[test]
fn auto_tries_the_gpu_and_falls_back_while_explicit_gpu_errors_surface() {
    let cpu_only = Runtime {
        gpu_works: false,
        asked: RefCell::new(Vec::new()),
    };
    // Auto falls back and reports it
    let loaded = load_session(&cpu_only, "m", BackgroundRemovalDevice::Auto).unwrap();
    assert_eq!(loaded.execution_device, "CPU (GPU unavailable)");
    assert_eq!(*cpu_only.asked.borrow(), vec![MlDevice::Gpu, MlDevice::Cpu]);
    // CPU asks only the CPU
    cpu_only.asked.borrow_mut().clear();
    assert_eq!(
        load_session(&cpu_only, "m", BackgroundRemovalDevice::Cpu)
            .unwrap()
            .execution_device,
        "CPU"
    );
    assert_eq!(*cpu_only.asked.borrow(), vec![MlDevice::Cpu]);
    // An explicit GPU request surfaces the error
    assert_eq!(
        load_session(&cpu_only, "m", BackgroundRemovalDevice::Gpu).err(),
        Some(MlError("no gpu".to_owned()))
    );
    // With a working GPU, Auto uses it
    let both = Runtime {
        gpu_works: true,
        asked: RefCell::new(Vec::new()),
    };
    assert_eq!(
        load_session(&both, "m", BackgroundRemovalDevice::Auto)
            .unwrap()
            .execution_device,
        "GPU"
    );
}
