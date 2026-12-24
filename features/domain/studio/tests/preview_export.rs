//! The preview and the exported file show the same at the same time (plan v8 I-03): one project with every layer, the real FFmpeg.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::cancel::CancelToken;
use sx_feature_studio::export::{ExportJob, FileKind, export};
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::open::read_project;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::process::ProcessRunner;
use sx_raster::RgbaImage;

/// The compared times in milliseconds, as the plan names them.
const TIMES: [u64; 10] = [0, 500, 1200, 2000, 3300, 4000, 5500, 6000, 8000, 9900];
/// The least likeness in dB; what is left is the loss of the encoder.
const LEAST: f64 = 40.0;

/// Brightness of every pixel, then both colour differences of every 2 x 2 pixels (BT.709): what an MP4 holds of a picture. A comparison of red, green
/// and blue would count the halved colour of the format as a difference at every edge.
fn planes(rgba: &[u8], width: usize) -> Vec<f64> {
    let pixels: Vec<[f64; 3]> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| {
            let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(f64::from);
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            [y, (b - y) / 1.8556, (r - y) / 1.5748]
        })
        .collect();
    let rows: Vec<&[[f64; 3]]> = pixels.chunks_exact(width).collect();
    let mut out: Vec<f64> = pixels.iter().map(|pixel| pixel[0]).collect();
    // The mean of four pixels
    for pair in rows.as_chunks::<2>().0.iter() {
        for (upper, lower) in pair[0]
            .as_chunks::<2>()
            .0
            .iter()
            .zip(pair[1].as_chunks::<2>().0.iter())
        {
            let mean =
                |channel: usize| upper.iter().chain(lower).map(|pixel| pixel[channel]).sum::<f64>() / 4.0;
            out.extend([mean(1), mean(2)]);
        }
    }
    out
}

/// Peak signal to noise ratio in dB over everything an MP4 holds of the pictures.
fn likeness(one: &[u8], other: &[u8], width: usize) -> f64 {
    assert_eq!(one.len(), other.len());
    let (one, other) = (planes(one, width), planes(other, width));
    let sum: f64 = one.iter().zip(&other).map(|(a, b)| (a - b).powi(2)).sum();
    10.0 * (255.0 * 255.0 / (sum / one.len() as f64).max(f64::MIN_POSITIVE)).log10()
}

/// The preview at `ms`, after a seek.
fn preview(hub: &StudioHub, ms: u64) -> RgbaImage {
    hub.seek(ms);
    let limit = Instant::now() + Duration::from_secs(20);
    // The worker needs a moment
    loop {
        // The picture asked for, not the one before
        if let Some(preview) = hub.preview().filter(|preview| preview.time_ms == ms) {
            return (*preview.picture).clone();
        }
        assert!(Instant::now() < limit, "no picture at {ms} ms");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// IT-I03-1: background with blur, shadow and corners, crop, cursor with trail, click effect and idle hiding, camera with motion blur, webcam,
/// text, arrow and blur annotations and captions are the same in the preview and in the file.
/// Covers: [F-RL-EX-01]
#[test]
fn the_file_is_the_preview_at_ten_times() {
    let places = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ];
    // Nothing to test without FFmpeg, and the log says so
    let Some(ffmpeg) = places.into_iter().find(|path| Path::new(path).is_file()) else {
        eprintln!("skipped: no ffmpeg installed");
        return;
    };
    let folder = std::env::temp_dir().join(format!("sx-studio-same-{}", std::process::id()));
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio");
    std::fs::create_dir_all(&folder).unwrap();
    // The telemetry belongs to a recording by its name
    for (from, to) in [
        ("screen-720p30-10s.mkv", "a.mkv"),
        ("clicks.cursor.json", "a.mkv.cursor.json"),
        ("webcam-320x240-10s.mkv", "webcam.mkv"),
    ] {
        std::fs::copy(fixtures.join(from), folder.join(to)).unwrap();
    }
    // From 4.2 s on the pointer rests, so that it is hidden at 8 s
    let telemetry = folder.join("a.mkv.cursor.json");
    let mut samples: serde_json::Value = serde_json::from_slice(&std::fs::read(&telemetry).unwrap()).unwrap();
    let mut place = (json!(0.3), json!(0.6));
    // Every later sample stays at the last place
    for sample in samples["samples"].as_array_mut().unwrap() {
        // The last place before that time stays
        if sample["timeMs"].as_f64().unwrap() < 4200.0 {
            place = (sample["cx"].clone(), sample["cy"].clone());
        }
        (sample["cx"], sample["cy"]) = place.clone();
        // A click would show the pointer again
        if sample["timeMs"].as_f64().unwrap() >= 4200.0 {
            sample["interactionType"] = json!("move");
        }
    }
    std::fs::write(&telemetry, samples.to_string()).unwrap();
    // The committed project, longer and with the layers it has not
    let text = std::fs::read_to_string(fixtures.join("project-v1.sxstudio")).unwrap();
    let mut stored: serde_json::Value = serde_json::from_str(&text).unwrap();
    stored["videoPath"] = json!("a.mkv");
    let editor = &mut stored["editor"];
    editor["backgroundBlur"] = json!(4);
    editor["cropRegion"] = json!({ "x": 0.05, "y": 0.05, "width": 0.9, "height": 0.9 });
    editor["clipRegions"] = json!([
        { "id": "clip-1", "startMs": 0, "endMs": 4000, "sourceStartMs": 0, "speed": 1 },
        { "id": "clip-2", "startMs": 4000, "endMs": 10000, "sourceStartMs": 4000, "speed": 1 }
    ]);
    editor["webcam"]["sourcePath"] = json!(folder.join("webcam.mkv"));
    editor["autoCaptionSettings"] = json!({ "enabled": true });
    editor["annotationRegions"] = json!([
        { "id": "text-1", "startMs": 1000, "endMs": 3500, "type": "text", "content": "Hello", "position": { "x": 50, "y": 50 },
          "size": { "width": 30, "height": 20 }, "zIndex": 1, "trackIndex": 0 },
        { "id": "arrow-1", "startMs": 3000, "endMs": 6500, "type": "figure", "content": "", "position": { "x": 20, "y": 30 },
          "size": { "width": 20, "height": 20 }, "zIndex": 2, "trackIndex": 0 },
        { "id": "blur-1", "startMs": 5000, "endMs": 9000, "type": "blur", "content": "", "position": { "x": 60, "y": 20 },
          "size": { "width": 20, "height": 20 }, "zIndex": 3, "trackIndex": 0 }
    ]);
    let path = folder.join("a.sxstudio");
    std::fs::write(&path, stored.to_string()).unwrap();
    let mut project = read_project(&NativeFileSystem, &path.to_string_lossy()).unwrap();
    let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
    let hub = StudioHub::new(
        Arc::clone(&runner),
        Arc::new(NativeFileSystem),
        Arc::new(|_| None),
    );
    hub.open(ffmpeg, &mut project).unwrap();
    let output = folder.join("a.mp4");
    let job = ExportJob {
        ffmpeg: ffmpeg.to_owned(),
        project,
        // The size of the preview
        longest: Some(960),
        fps: 30,
        output: output.to_string_lossy().into_owned(),
        captions: false,
        kind: FileKind::Mp4(sx_ffmpeg::Packing::Steady),
    };
    export(
        &runner,
        &NativeFileSystem,
        &job,
        &CancelToken::default(),
        &mut |_| (),
    )
    .unwrap();
    let file = sx_feature_studio::decode::FrameSource::open(runner, ffmpeg, &output).unwrap();
    let found = TIMES.map(|ms| {
        let shown = preview(&hub, ms);
        let written = file.frame_at(ms, (shown.width(), shown.height())).unwrap();
        // For a look at what differs
        if let Some(folder) = std::env::var_os("SX_KEEP_PICTURES") {
            let both = [("preview", shown.data()), ("file", written.rgba.as_slice())];
            // The preview and the file side by side
            for (name, data) in both {
                let picture = RgbaImage::new(shown.width(), shown.height(), data.to_vec()).unwrap();
                let png = sx_codecs::encode_png(&picture, &sx_codecs::PngOptions::default()).unwrap();
                std::fs::write(
                    Path::new(&folder).join(format!("{ms:05}-{name}.png")),
                    png.bytes.unwrap(),
                )
                .unwrap();
            }
        }
        (ms, likeness(shown.data(), &written.rgba, shown.width() as usize))
    });
    eprintln!("dB at each time: {found:.1?}");
    // Every time, not their mean
    for (ms, db) in found {
        assert!(db >= LEAST, "at {ms} ms only {db:.1} dB, of {found:.1?}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}
