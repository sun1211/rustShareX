//! The windows that offer devices read the one catalog and ask for it (FR-30, v4/03 B-7 and D-8).
//!
//! Spec (`$TS` = commit `6f1119d1`): `packages/ui-dom/src/features/recording/recorder-setup.tsx` lists the microphones, system
//! audio devices and cameras the media device service found; its Refresh button asks the service for a fresh listing
//! (`refresh(true)`); `ffmpeg-options-window.tsx` shows the same list and the same refresh. A window that opens before anything
//! was listed asks once. These tests run the real windows over the real recording feature (fake OS listing).
//! Covers: [F-REC-02] [F-REC-21] [S-REC-02] [S-REC-03]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use sx_feature_recording::commands::RecordingState;
use sx_feature_recording::devices::DeviceListingSource;
use sx_feature_recording::ui::window::{FfmpegOptionsWindow, RecorderSetupWindow};
use sx_feature_recording::{RECORDING_EN, Recording, ffmpeg::source::Arch};
use sx_kernel::KernelBuilder;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::bundle::Platform;
use sx_platform::error::PlatformResult;
use sx_platform::fake::MemoryFileSystem;
use sx_platform::process::{Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::devices::DeviceListings;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Two microphones and a camera, as FFmpeg's avfoundation listing prints them.
const LISTING: &str = "[AVFoundation indev @ 0x1] AVFoundation video devices:\n\
[AVFoundation indev @ 0x1] [0] USB Camera\n\
[AVFoundation indev @ 0x1] AVFoundation audio devices:\n\
[AVFoundation indev @ 0x1] [0] Studio Mic\n\
[AVFoundation indev @ 0x1] [1] Headset Mic\n";

/// The fake OS listing: it counts how often it was asked and waits until the test opens its gate, so a test can look at the
/// windows while the OS is still listing.
struct Source {
    asked: AtomicUsize,
    open: AtomicBool,
}

impl DeviceListingSource for Source {
    fn listings(&self) -> PlatformResult<DeviceListings> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let start = Instant::now();
        // Wait for the test's go (at most 5 s, so a test that forgets it still ends)
        while !self.open.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(DeviceListings {
            avfoundation: Some(LISTING.to_owned()),
            ..DeviceListings::default()
        })
    }
}

/// The kernel, the window under test and what it needs to draw.
struct Rig<W> {
    k: TestKernel,
    window: W,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
    asked: Arc<Source>,
}

/// The FFmpeg of the app's own folder (Linux layout of the fake platform).
const APP_FFMPEG: &str = "/test/data/ffmpeg/ffmpeg";

/// A program that prints FFmpeg's banner, and the encoder list (with one hardware encoder) when it is asked for `-encoders`.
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

mod common;

impl<W: WindowContent> Rig<W> {
    fn new(window: W) -> Self {
        Self::with_encoders(window, false)
    }

    /// The rig over a Linux disk whose FFmpeg lists encoders when `encoders`, over a Mac without any FFmpeg otherwise.
    fn with_encoders(window: W, encoders: bool) -> Self {
        let asked = Arc::new(Source {
            asked: AtomicUsize::new(0),
            open: AtomicBool::new(false),
        });
        let mut platform: Platform = fake_platform();
        // The disk and the programs: an FFmpeg that lists encoders on Linux, or none on a Mac
        let os = match encoders {
            true => {
                let fs = MemoryFileSystem::new();
                fs.seed(std::path::Path::new(APP_FFMPEG), b"x");
                platform.fs = Arc::new(fs);
                platform.process = Arc::new(EncoderRunner);
                sx_contracts::os::Os::Linux
            }
            false => sx_contracts::os::Os::Macos,
        };
        // The feature over that platform, listing devices from the fake source
        let recording = Recording::new(&platform, os, Arch::X64, String::new())
            .with_listing_source(Arc::clone(&asked) as Arc<dyn DeviceListingSource>);
        let k = TestKernel::with(KernelBuilder::new().add(recording))
            .platform(platform)
            .start()
            .unwrap();
        let mut i18n = I18n::new();
        // The window's strings
        for (feature, ftl) in [("kernel", KERNEL_EN), ("recording", RECORDING_EN)] {
            i18n.add_resource("en", feature, ftl).unwrap();
        }
        Self {
            k,
            window,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
            asked,
        }
    }

    /// One frame of the window over the kernel's current state. What the window asked for in an earlier frame runs first, as the
    /// shell does at the start of the next frame.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // The commands of the last frame, then whatever the listing job posted meanwhile
        for intent in self.intents.drain() {
            // Only commands matter here
            if let Intent::Run(request) = intent {
                self.k
                    .dispatch_as(request.origin, &request.id, request.params)
                    .unwrap();
            }
        }
        // What the listing job posted so far, without waiting for it (the shell does not wait either)
        self.k.dispatcher().pump(256);
        sx_ui_kit::icons::install(ui.ctx());
        sx_ui_kit::fonts::install(ui.ctx());
        let view = self.k.view();
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
    }
}

fn harness<W: WindowContent + 'static>(window: W) -> Harness<'static, Rig<W>> {
    Harness::builder()
        .with_size(egui::vec2(900.0, 520.0))
        .build_ui_state(|ui, rig: &mut Rig<W>| rig.frame(ui), Rig::new(window))
}

/// Steps frames until `done` holds (10 s at most); the listing runs on a job between them.
fn until<W: WindowContent + 'static>(
    h: &mut Harness<'_, Rig<W>>,
    what: &str,
    done: impl Fn(&Harness<'_, Rig<W>>) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(10);
    // One frame, look, wait a moment for the job
    loop {
        h.step();
        // Done
        if done(h) {
            return;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Steps frames until the bar or window has been asked for and has shown a finished listing (`lists` listings in all).
fn listed<W: WindowContent + 'static>(h: &mut Harness<'_, Rig<W>>, lists: u32) {
    // The OS may answer now
    h.state().asked.open.store(true, Ordering::SeqCst);
    until(h, "the listing", |h| {
        h.state().k.view().get::<RecordingState>().unwrap().device_lists >= lists
    });
    // One more frame draws the answer
    h.step();
}

/// Whether the widget `id` is disabled.
fn disabled<W>(h: &Harness<'_, Rig<W>>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

/// Covers: [F-REC-02] [F-REC-21] [S-REC-02] the setup bar opens with nothing listed, asks for the catalog once and then offers the
/// microphones: the microphone button is disabled before and enabled after.
#[test]
fn the_setup_bar_asks_for_the_catalog_and_lists_the_microphones() {
    let mut h = harness(RecorderSetupWindow::new());
    h.step();
    // Nothing is listed before the answer
    assert!(
        disabled(&h, "rec-setup-microphone"),
        "a microphone is offered before the listing"
    );
    listed(&mut h, 1);
    // The two microphones came from the OS exactly once
    assert!(
        !disabled(&h, "rec-setup-microphone"),
        "the listed microphones are not offered"
    );
    assert_eq!(h.state().asked.asked.load(Ordering::SeqCst), 1);
}

/// Covers: [F-REC-21] [S-REC-02] the bar's Refresh asks the OS again (a fresh listing), the open alone does not.
#[test]
fn the_refresh_button_of_the_setup_bar_lists_again() {
    let mut h = harness(RecorderSetupWindow::new());
    listed(&mut h, 1);
    assert_eq!(h.state().asked.asked.load(Ordering::SeqCst), 1);
    // The microphone's panel has the Refresh button
    h.get_by(|n| n.author_id() == Some("rec-setup-microphone-panel"))
        .click();
    h.step();
    h.get_by(|n| n.author_id() == Some("rec-setup-microphone-refresh"))
        .click();
    listed(&mut h, 2);
    assert_eq!(
        h.state().asked.asked.load(Ordering::SeqCst),
        2,
        "Refresh did not list again"
    );
}

/// Covers: [F-REC-02] [S-REC-03] the FFmpeg options window shows the same catalog (its status line counts the devices) and
/// does not list again when the bar already did.
#[test]
fn the_ffmpeg_options_window_shows_the_catalog_the_bar_listed() {
    let mut h = harness(FfmpegOptionsWindow::new());
    h.step();
    // Nothing is listed before the answer
    assert!(h.query_by_label("Looking for capture devices...").is_some());
    listed(&mut h, 1);
    // Two microphones and a camera, listed once
    assert!(h.query_by_label("3 capture devices found.").is_some());
    assert_eq!(h.state().asked.asked.load(Ordering::SeqCst), 1);
}

/// Covers: [F-REC-02] [S-REC-03] the FFmpeg options window's Refresh asks the OS again and shows "Looking" until it answers.
#[test]
fn the_refresh_button_of_the_ffmpeg_options_window_lists_again() {
    let mut h = harness(FfmpegOptionsWindow::new());
    listed(&mut h, 1);
    assert_eq!(h.state().asked.asked.load(Ordering::SeqCst), 1);
    // The gate closes again, so the second listing can be looked at while it runs
    h.state().asked.open.store(false, Ordering::SeqCst);
    h.get_by(|n| n.author_id() == Some("fo-refresh")).click();
    h.step();
    h.step();
    // The window says it is looking again
    assert!(h.query_by_label("Looking for capture devices...").is_some());
    listed(&mut h, 2);
    assert_eq!(
        h.state().asked.asked.load(Ordering::SeqCst),
        2,
        "Refresh did not list again"
    );
    assert!(h.query_by_label("3 capture devices found.").is_some());
}

/// The labels of the entries of the open video encoder combo, in order.
fn codec_labels<W: WindowContent + 'static>(h: &Harness<'_, Rig<W>>) -> Vec<String> {
    let mut labels = Vec::new();
    // The entries are numbered from 0 until one is missing
    while let Some(entry) =
        h.query_by(|n| n.author_id() == Some(&format!("fo-video-codec-opt-{}", labels.len())))
    {
        labels.push(entry.accesskit_node().label().unwrap_or_default().to_owned());
    }
    labels
}

/// Covers: [F-REC-13] [S-REC-03] the FFmpeg options window offers a hardware codec only when the FFmpeg lists its encoder: NVIDIA
/// encoding is in the video encoder combo with the encoder list and not without it.
#[test]
fn the_ffmpeg_options_window_offers_the_hardware_codecs_the_encoder_list_names() {
    // The labels of the video encoder combo after the listing, for a disk with and without an FFmpeg that lists encoders
    let mut labels = Vec::new();
    // One window per disk
    for encoders in [true, false] {
        let mut h = Harness::builder()
            .with_size(egui::vec2(900.0, 700.0))
            .build_ui_state(
                |ui, rig: &mut Rig<FfmpegOptionsWindow>| rig.frame(ui),
                Rig::with_encoders(FfmpegOptionsWindow::new(), encoders),
            );
        listed(&mut h, 1);
        h.get_by(|n| n.author_id() == Some("fo-tab-video")).click();
        h.step();
        h.get_by(|n| n.author_id() == Some("fo-video-codec")).click();
        // The entries are drawn in a popup one frame after the click
        h.step();
        h.step();
        labels.push(codec_labels(&h).iter().any(|l| l == "H.264 NVIDIA encoding"));
    }
    assert_eq!(
        labels,
        [true, false],
        "the hardware codec follows the encoder list"
    );
}
