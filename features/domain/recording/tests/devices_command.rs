//! `recording.devices`: the one device catalog every window reads (FR-30, v4/03 B-7 and D-8).
//!
//! Spec (`$TS` = commit `6f1119d1`): `packages/core/src/services/media-device-service.ts` lists the devices once and keeps the
//! catalog until a refresh asks the OS again; the recorder setup bar, the FFmpeg options window and the task settings combos all
//! read that catalog (`recorder-setup`, `ffmpeg-options-window` and `task-settings` list sources). Original:
//! `FFmpegHelper.GetDShowDevices`. The OS listing is a fake source here; the real listing is covered in `media_devices.rs`.
//! Covers: [F-REC-02] [S-REC-03]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use sx_contracts::origin::Origin;
use sx_feature_recording::commands::RecordingState;
use sx_feature_recording::devices::DeviceListingSource;
use sx_feature_recording::{Recording, ffmpeg::source::Arch};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::process::{Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::devices::DeviceListings;

mod common;

/// Two microphones and a camera, as FFmpeg's avfoundation listing prints them.
const LISTING: &str = "[AVFoundation indev @ 0x1] AVFoundation video devices:\n\
[AVFoundation indev @ 0x1] [0] USB Camera\n\
[AVFoundation indev @ 0x1] [1] Capture screen 0\n\
[AVFoundation indev @ 0x1] AVFoundation audio devices:\n\
[AVFoundation indev @ 0x1] [0] Studio Mic\n\
[AVFoundation indev @ 0x1] [1] Headset Mic\n";

/// A listing source that counts how often the OS was asked and can fail.
struct Source {
    asked: AtomicUsize,
    fail: bool,
}

impl DeviceListingSource for Source {
    fn listings(&self) -> PlatformResult<DeviceListings> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        // A listing that cannot be made leaves the catalog as it was
        if self.fail {
            return Err(PlatformError::Io("no listing".into()));
        }
        Ok(DeviceListings {
            avfoundation: Some(LISTING.to_owned()),
            ..DeviceListings::default()
        })
    }
}

/// A kernel with the recording feature over the fake listing `source`.
fn rig(source: Arc<Source>) -> TestKernel {
    let platform = fake_platform();
    let recording = Recording::new(&platform, sx_contracts::os::Os::Macos, Arch::Arm64, String::new())
        .with_listing_source(source);
    TestKernel::with(KernelBuilder::new().add(recording))
        .platform(platform)
        .start()
        .unwrap()
}

/// The state the windows read.
fn state(k: &TestKernel) -> RecordingState {
    k.view().get::<RecordingState>().unwrap().clone()
}

/// Asks for the catalog and waits until no listing is under way any more.
fn ask(k: &mut TestKernel, fresh: bool) {
    k.dispatch_as(Origin::Ui, "recording.devices", json!({ "fresh": fresh }))
        .unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    // The job answers on its own thread; settle runs what it posted
    loop {
        k.settle().unwrap();
        // Done
        if !state(k).listing {
            return;
        }
        assert!(Instant::now() < end, "the listing did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Covers: [F-REC-02] the catalog lists the two microphones and the camera and no screen as a camera.
#[test]
fn the_catalog_lists_the_devices_the_os_reports() {
    let source = Arc::new(Source {
        asked: AtomicUsize::new(0),
        fail: false,
    });
    let mut k = rig(Arc::clone(&source));
    // Nothing is listed before somebody asks
    assert!(state(&k).devices.is_none());
    ask(&mut k, false);
    assert_eq!(state(&k).device_lists, 1);
    let catalog = state(&k).devices.expect("listed");
    let mics: Vec<&str> = catalog.microphones.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(mics, ["Studio Mic", "Headset Mic"]);
    assert_eq!(catalog.cameras.len(), 1);
    assert_eq!(source.asked.load(Ordering::SeqCst), 1);
}

/// Covers: [F-REC-02] a window that opens later does not make the OS list again; Refresh does.
#[test]
fn a_second_ask_is_served_from_the_catalog_and_refresh_asks_the_os_again() {
    let source = Arc::new(Source {
        asked: AtomicUsize::new(0),
        fail: false,
    });
    let mut k = rig(Arc::clone(&source));
    ask(&mut k, false);
    // A second window asking: the catalog is there, the OS is not asked again
    k.dispatch_as(Origin::Ui, "recording.devices", json!({})).unwrap();
    k.settle().unwrap();
    assert_eq!(
        source.asked.load(Ordering::SeqCst),
        1,
        "listed again without a refresh"
    );
    // Refresh: a new listing
    ask(&mut k, true);
    assert_eq!(source.asked.load(Ordering::SeqCst), 2);
    assert_eq!(state(&k).device_lists, 2);
}

/// Covers: [F-REC-02] failure path: a listing that fails leaves no catalog and no listing under way, so the next ask tries again.
#[test]
fn a_failed_listing_leaves_no_catalog_and_the_next_ask_tries_again() {
    let source = Arc::new(Source {
        asked: AtomicUsize::new(0),
        fail: true,
    });
    let mut k = rig(Arc::clone(&source));
    ask(&mut k, false);
    // The windows keep their empty-list text
    assert!(state(&k).devices.is_none());
    assert!(!state(&k).listing);
    ask(&mut k, false);
    assert_eq!(source.asked.load(Ordering::SeqCst), 2);
}

/// Covers: [F-REC-02] the devices are user content: names stay out of the inspectable state.
#[test]
fn the_device_names_stay_out_of_the_inspected_state() {
    let source = Arc::new(Source {
        asked: AtomicUsize::new(0),
        fail: false,
    });
    let mut k = rig(source);
    ask(&mut k, false);
    // The text the control channel's `state.inspect` would show
    let shown = serde_json::to_string(&state(&k)).unwrap();
    assert!(!shown.contains("Studio Mic"), "{shown}");
}

/// The FFmpeg of the app's own folder (Linux layout of the fake platform).
const APP_FFMPEG: &str = "/test/data/ffmpeg/ffmpeg";

/// A program that prints FFmpeg's banner, and the encoder list when it is asked for `-encoders`.
struct EncoderRunner;

impl ProcessRunner for EncoderRunner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        // `-encoders` lists; every other call (the `-version` probe) prints the banner
        let text = match request.args.iter().any(|a| a == "-encoders") {
            true => " V....D libx264              H.264\n V....D h264_nvenc           NVIDIA NVENC H.264\n",
            false => "ffmpeg version 6.1.1 Copyright (c) 2000-2023 the FFmpeg developers",
        };
        Ok(Box::new(common::Done(ProcessOutput {
            code: Some(0),
            stdout: text.as_bytes().to_vec(),
            stderr: Vec::new(),
        })))
    }
}

/// A Linux kernel whose disk holds an FFmpeg when `installed`, and whose listing is the fake `source`.
fn rig_with_ffmpeg(installed: bool) -> TestKernel {
    let fs = MemoryFileSystem::new();
    // The app's own copy, when there is one
    if installed {
        fs.seed(std::path::Path::new(APP_FFMPEG), b"x");
    }
    let mut platform: Platform = fake_platform();
    platform.fs = Arc::new(fs);
    platform.process = Arc::new(EncoderRunner);
    let source = Arc::new(Source {
        asked: AtomicUsize::new(0),
        fail: false,
    });
    let recording = Recording::new(&platform, sx_contracts::os::Os::Linux, Arch::X64, String::new())
        .with_listing_source(source);
    TestKernel::with(KernelBuilder::new().add(recording))
        .platform(platform)
        .start()
        .unwrap()
}

/// Covers: [F-REC-02] [S-REC-03] the listing also reads the encoders of the FFmpeg it found: the options window offers a hardware
/// codec only when its encoder is listed.
#[test]
fn the_catalog_lists_the_encoders_of_the_ffmpeg_it_found() {
    let mut k = rig_with_ffmpeg(true);
    ask(&mut k, false);
    // The two encoders of the scripted `-encoders` output
    let encoders = state(&k).encoders.expect("the encoders are listed");
    let mut names: Vec<&str> = encoders.iter().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["h264_nvenc", "libx264"]);
}

/// Covers: [F-REC-02] without an FFmpeg there are no encoders to list, and the devices still are (Linux asks the OS itself).
#[test]
fn without_an_ffmpeg_there_are_no_encoders_and_the_devices_are_still_listed() {
    let mut k = rig_with_ffmpeg(false);
    ask(&mut k, false);
    assert!(state(&k).encoders.is_none());
    assert!(state(&k).devices.is_some());
}
