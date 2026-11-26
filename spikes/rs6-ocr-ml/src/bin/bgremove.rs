//! RS6 background-removal timing with `ort` and the u2netp model (the `$TS` runtime takes a user's own `.onnx`).
//! Build twice: `--features ort-static` (library downloaded and linked at build time) and `--features ort-dynamic`
//! (loaded from `ORT_DYLIB_PATH` at run time). Usage: `bgremove <model.onnx> <image.png> [cpu|coreml]`.

use ort::session::Session;
use ort::value::Tensor;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (model, image, provider) = (&args[1], &args[2], args.get(3).map_or("cpu", String::as_str));

    // The environment owns the library: static builds use the linked one, dynamic builds load `ORT_DYLIB_PATH`.
    #[cfg(feature = "ort-dynamic")]
    let environment = ort::environment::init_from(std::env::var("ORT_DYLIB_PATH").expect("ORT_DYLIB_PATH")).expect("dylib").build().expect("environment");
    #[cfg(not(feature = "ort-dynamic"))]
    let environment = ort::environment::init().build().expect("environment");

    let t = Instant::now();
    let mut builder = Session::builder(&environment).expect("builder");
    // CoreML is the macOS GPU/ANE path of the `$TS` runtime (`gpuProviderFor("darwin")`).
    if provider == "coreml" {
        builder = builder.with_execution_providers([ort::ep::CoreML::default().build()]).expect("coreml");
    }
    let mut session = builder.commit_from_file(model).expect("load model");
    let load = t.elapsed();

    // u2netp input: 1x3x320x320, ImageNet mean/std, channels first.
    let rgb = image::open(image).expect("image").resize_exact(320, 320, image::imageops::FilterType::Triangle).into_rgb8();
    let (mean, std) = ([0.485f32, 0.456, 0.406], [0.229f32, 0.224, 0.225]);
    let mut data = vec![0f32; 3 * 320 * 320];
    for (i, px) in rgb.pixels().enumerate() {
        for c in 0..3 {
            data[c * 320 * 320 + i] = (f32::from(px[c]) / 255.0 - mean[c]) / std[c];
        }
    }
    let input_name = session.inputs()[0].name().to_owned();

    let mut times = Vec::new();
    let mut mask_center = 0f32;
    let mut mask_corner = 0f32;
    for run in 0..11 {
        let tensor = Tensor::from_array(([1usize, 3, 320, 320], data.clone())).expect("tensor");
        let t = Instant::now();
        let outputs = session.run(ort::inputs![input_name.as_str() => tensor]).expect("run");
        times.push(t.elapsed());
        if run == 0 {
            // The first output is the fused mask: foreground near 1 in the middle, background near 0 in a corner.
            let (_, mask) = outputs[0].try_extract_tensor::<f32>().expect("mask");
            mask_center = mask[160 * 320 + 160];
            mask_corner = mask[10 * 320 + 10];
        }
    }
    let first = times[0];
    let mut warm = times[1..].to_vec();
    warm.sort();
    println!(
        "provider={provider} load={load:?} first_run={first:?} median_warm={:?} mask_center={mask_center:.2} mask_corner={mask_corner:.2}",
        warm[warm.len() / 2]
    );
}
