//! Native tests of the Linux devices, system audio, OCR and ONNX runtime (R8-02, D5) against the real programs.
//!
//! What the machine lacks (a sound server, `tesseract`, `ORT_DYLIB_PATH`) is said on stderr instead of tested.
//! Run: `cargo test -p sx-platform --features native-tests`.

// A test module of its own cfg: the test-only allowances apply here, and stderr is how a skip is reported
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use super::LinuxPlatform;
use crate::contract;
use crate::error::PlatformError;
use crate::media::SystemAudio;
use crate::ml::{MlDevice, MlRuntime, ModelSource, Tensor};
use crate::ocr::{OcrEngine, OcrOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sx_contracts::cancel::CancelToken;
use sx_contracts::image::{EncodedImage, ImageFormat};

/// A file of the repository's `fixtures`.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

/// A program answers with success.
fn works(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// The picture of the `$TS` OCR test.
fn hello() -> EncodedImage {
    EncodedImage {
        bytes: std::fs::read(fixture("ocr/ocr-hello.png")).unwrap().into(),
        format: ImageFormat::Png,
    }
}

/// English with the pre-scale the OCR window uses.
fn english() -> OcrOptions {
    OcrOptions {
        language: "eng".into(),
        scale_factor: Some(2.0),
        ..OcrOptions::default()
    }
}

/// Covers: [F-REC-17] the device lists are well formed, with or without a sound server.
#[test]
fn devices_pass_the_contract_suite() {
    contract::media_devices(&LinuxPlatform);
}

/// Covers: [F-REC-17] system audio is refused as `Unsupported` without a sound server; with one it delivers 48 kHz stereo of 16
/// bits (192000 bytes a second), stops, and stays at its end.
#[test]
fn system_audio_is_48_khz_stereo() {
    // Nobody to record from
    if !works("pactl", &["info"]) {
        eprintln!("NOT VERIFIED: no sound server; only the refusal is checked");
        contract::system_audio(&LinuxPlatform, None);
        // Nothing to record without a sound server
        return;
    }
    let mut stream = LinuxPlatform.start().unwrap();
    let mut buf = [0; 4096];
    // The clock starts with the first sound
    assert!(stream.read(&mut buf).unwrap() > 0);
    let (start, mut bytes) = (Instant::now(), 0);
    // Two seconds of audio
    while start.elapsed() < Duration::from_secs(2) {
        bytes += stream.read(&mut buf).unwrap();
    }
    let rate = bytes as f64 / start.elapsed().as_secs_f64();
    assert!((172_800.0..=211_200.0).contains(&rate), "{rate} bytes per second");
    stream.stop().unwrap();
    stream.stop().unwrap();
    assert_eq!(stream.read(&mut buf).unwrap(), 0);
}

/// Covers: [F-OCR-CONTRACT] the shared suite and the text of the `$TS` fixture (ADR 0014).
#[test]
fn ocr_reads_the_fixture() {
    // The program is a package of the distribution
    if !works("tesseract", &["--version"]) {
        eprintln!("NOT VERIFIED: tesseract is not installed");
        assert!(matches!(
            LinuxPlatform.languages(),
            Err(PlatformError::NotFound(_))
        ));
        // Nothing to read with without the program
        return;
    }
    contract::ocr_engine(&LinuxPlatform, &hello(), "eng");
    let read = |options: &OcrOptions| LinuxPlatform.recognize(&hello(), options, &CancelToken::default());
    // Without the case: Tesseract reads the capital X as a small one at every scale (ADR 0014 measured 93.9 %, not 100 %)
    let text = |options: &OcrOptions| read(options).unwrap().text.to_lowercase();
    assert_eq!(text(&english()), "hello sharex\nocr test 123");
    // A folder without the pack changes nothing; the installed data is used
    let elsewhere = OcrOptions {
        data_folder: Some(fixture("ocr")),
        ..english()
    };
    assert_eq!(text(&elsewhere), "hello sharex\nocr test 123");
    // The code is a file name: a path is no language
    let path = OcrOptions {
        language: "../eng".into(),
        ..english()
    };
    assert!(matches!(read(&path), Err(PlatformError::Invalid(_))));
    // A broken picture is an error, not an empty text
    let broken = EncodedImage {
        bytes: b"not a png".to_vec().into(),
        format: ImageFormat::Png,
    };
    // With and without the pre-scale
    for scale_factor in [None, Some(2.0)] {
        let options = OcrOptions {
            scale_factor,
            ..english()
        };
        assert!(
            LinuxPlatform
                .recognize(&broken, &options, &CancelToken::default())
                .is_err()
        );
    }
}

/// Covers: [F-ML-CONTRACT] the shared suite and the mean the fixture model computes (`$TS` `onnx-ml-runtime.test.ts`).
#[test]
fn onnx_runs_the_fixture_model() {
    let source = |name: &str, sha256: Option<&str>| ModelSource {
        id: name.into(),
        path: Some(fixture("models").join(name).to_string_lossy().into_owned()),
        url: None,
        sha256: sha256.map(str::to_owned),
    };
    let (good, missing) = (source("tiny-mask.onnx", None), source("missing.onnx", None));
    let bad = source("tiny-mask.onnx", Some(&"0".repeat(64)));
    // The refusals need no library
    assert!(matches!(
        LinuxPlatform.load(&bad, MlDevice::Cpu),
        Err(PlatformError::Invalid(_))
    ));
    // The library is supplied by the owner of the machine
    if std::env::var_os("ORT_DYLIB_PATH").is_none() {
        eprintln!("NOT VERIFIED: ORT_DYLIB_PATH is not set");
        return;
    }
    contract::ml_runtime(&LinuxPlatform, &good, &missing, Some(&bad));
    // Channels of 0, 0.5 and 1 have the mean 0.5 everywhere
    let mut session = LinuxPlatform.load(&good, MlDevice::Cpu).unwrap();
    let data = [0.0, 0.5, 1.0].iter().flat_map(|v| [*v; 64]).collect();
    let input = Tensor {
        data,
        dims: vec![1, 3, 8, 8],
    };
    let answers = session.run(&[("input".into(), input)]).unwrap();
    assert_eq!(answers[0].0, "mask");
    assert_eq!(answers[0].1.dims, [1, 1, 8, 8]);
    assert!(answers[0].1.data.iter().all(|v| (v - 0.5).abs() < 1e-6));
}
