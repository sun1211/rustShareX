//! The FFmpeg options window opens on the saved options, Reset keeps the path and the sources, Browse picks the program
//! (FR-31, v4/03 B-1 and D-5).
//!
//! Spec (`$TS` = commit `6f1119d1`): `ffmpeg-options-window.tsx` reads `captureSettings.ffmpegOptions` of the default task settings;
//! its Reset writes the default options but keeps `overrideCLIPath`, `cliPath`, `videoSource` and `audioSource` of the options it
//! loaded ("Reset keeps the FFmpeg path and the sources the user chose"); Browse picks a program through the file dialog and
//! stores it as `cliPath` (`ffmpeg-options-window.test.tsx`: `set captureSettings.ffmpegOptions.cliPath="/opt/ffmpeg"`).
//! The window is the real one over the real recording feature; the OS file dialog is the platform's scripted fake.
//! Covers: [F-REC-03] [S-REC-03]
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_recording::ui::ffmpeg_options::SETTINGS_KEYS;
use sx_feature_recording::ui::window::FfmpegOptionsWindow;
use sx_feature_recording::{RECORDING_EN, Recording, ffmpeg::source::Arch};
use sx_ffmpeg::FfmpegOptions;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer, KernelBuilder, Request};
use sx_platform::fake::ScriptedDialogs;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The settings feature's part: the shared view with the saved FFmpeg options.
struct Config(Value);

impl Feature for Config {
    fn id(&self) -> &'static str {
        "stub_config"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(
            true,
            AppConfigView {
                ffmpeg_options: self.0.clone(),
                ..AppConfigView::default()
            },
        )
    }
}

/// The kernel, the window under test, what it asked for and what it needs to draw.
struct Rig {
    k: TestKernel,
    window: FfmpegOptionsWindow,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
    seen: Vec<Request>,
}

impl Rig {
    fn new(saved: Value, dialogs: &ScriptedDialogs) -> Self {
        let platform = fake_platform();
        let recording = Recording::new(&platform, sx_contracts::os::Os::Macos, Arch::Arm64, String::new());
        let k = TestKernel::with(KernelBuilder::new().add(recording).add(Config(saved)))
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
            window: FfmpegOptionsWindow::new().with_dialogs(Arc::new(dialogs.clone())),
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
            seen: Vec::new(),
        }
    }

    /// One frame of the window over the kernel's state; the commands it asked for are kept, not run.
    fn frame(&mut self, ui: &mut egui::Ui) {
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
        // Every command the frame asked for
        for intent in self.intents.drain() {
            // Only commands matter here
            if let Intent::Run(request) = intent {
                self.seen.push(request);
            }
        }
    }
}

/// The window over `saved` options and the scripted `dialogs`.
fn open(saved: Value, dialogs: &ScriptedDialogs) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), Rig::new(saved, dialogs));
    h.run();
    h
}

/// Clicks the widget `id`.
fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

/// The `settings.set` requests the window sent for `path`, oldest first.
fn writes(h: &Harness<'_, Rig>, path: &str) -> Vec<Value> {
    h.state()
        .seen
        .iter()
        .filter(|r| r.id == "settings.set" && r.params["path"] == json!(path))
        .map(|r| r.params["value"].clone())
        .collect()
}

/// The options as the document stores them: a custom FFmpeg, two chosen sources and the NVIDIA encoder.
fn saved() -> Value {
    json!({
        "OverrideCLIPath": true,
        "CLIPath": "/opt/ffmpeg",
        "VideoSource": "Cam X",
        "AudioSource": "Mic One",
        "VideoCodec": "h264_nvenc",
    })
}

/// Covers: [F-REC-03] [S-REC-03] the window shows the saved options, not the defaults: the custom path is on and typed in, and the
/// NVIDIA panel stands for the saved codec.
#[test]
fn the_ffmpeg_options_window_shows_the_saved_options() {
    let mut h = open(saved(), &ScriptedDialogs::new());
    // The sources tab: the path box holds the saved path and the custom path switch is on
    let path = h.get_by(|n| n.author_id() == Some("fo-path"));
    assert_eq!(path.accesskit_node().value().as_deref(), Some("/opt/ffmpeg"));
    assert_eq!(
        h.get_by(|n| n.author_id() == Some("fo-custom-path"))
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    // The video tab: the panel of the saved codec
    click(&mut h, "fo-tab-video");
    assert!(
        h.query_by(|n| n.author_id() == Some("fo-nvenc")).is_some(),
        "the saved codec has no panel"
    );
}

/// Covers: [F-REC-03] [S-REC-03] Reset restores the encoding options and keeps the FFmpeg path and the two sources that were saved.
#[test]
fn reset_keeps_the_saved_cli_path_and_sources() {
    let mut h = open(saved(), &ScriptedDialogs::new());
    click(&mut h, "fo-reset");
    click(&mut h, "fo-reset-confirm-button");
    let all = writes(&h, "DefaultTaskSettings.CaptureSettings.FFmpegOptions");
    assert_eq!(all.len(), 1, "Reset writes the options once: {all:?}");
    // What is kept is the saved path and sources; the codec is the default again
    let written: FfmpegOptions = serde_json::from_value(all[0].clone()).unwrap();
    assert!(written.override_cli_path);
    assert_eq!(written.cli_path, "/opt/ffmpeg");
    assert_eq!(written.video_source, "Cam X");
    assert_eq!(written.audio_source, "Mic One");
    assert_eq!(written.video_codec, FfmpegOptions::default().video_codec);
}

/// Covers: [F-REC-03] [S-REC-03] Reset writes the options under the settings file's own keys (`CLIPath`, `VideoCodec`, …): a key in
/// another spelling would sit beside the one a later edit of a single option writes, and the file would hold two of them.
#[test]
fn reset_writes_the_settings_files_own_keys() {
    let mut h = open(saved(), &ScriptedDialogs::new());
    click(&mut h, "fo-reset");
    click(&mut h, "fo-reset-confirm-button");
    let all = writes(&h, "DefaultTaskSettings.CaptureSettings.FFmpegOptions");
    let object = all[0].as_object().expect("the options are an object");
    // The saved path is under the file's key, and the other spelling is not there
    assert_eq!(object.get("CLIPath"), Some(&json!("/opt/ffmpeg")));
    assert!(
        !object.contains_key("cliPath"),
        "the wire name of the path is written: {object:?}"
    );
    // Every key is one the settings file uses
    for key in object.keys() {
        assert!(
            SETTINGS_KEYS.iter().any(|(_, file_key)| file_key == key),
            "`{key}` is not a key of the settings file"
        );
    }
    // And no option is left out
    assert_eq!(object.len(), SETTINGS_KEYS.len());
}

/// Covers: [F-REC-03] [S-REC-03] Browse… asks the file dialog for the program and stores the picked file as the path; a cancelled
/// dialog stores nothing.
#[test]
fn browse_sets_the_picked_path_and_a_cancelled_dialog_sets_nothing() {
    let dialogs = ScriptedDialogs::new();
    let mut h = open(saved(), &dialogs);
    // 1. A cancelled dialog (nothing scripted) changes nothing
    click(&mut h, "fo-browse");
    let path = "DefaultTaskSettings.CaptureSettings.FFmpegOptions.CLIPath";
    assert!(writes(&h, path).is_empty(), "a cancelled dialog wrote a path");
    // 2. A picked program becomes the path
    dialogs.answer_open(vec![PathBuf::from("/usr/local/bin/ffmpeg")]);
    click(&mut h, "fo-browse");
    assert_eq!(writes(&h, path), vec![json!("/usr/local/bin/ffmpeg")]);
    // 3. The dialog was asked for twice, for an FFmpeg program
    let shown = dialogs.shown();
    assert_eq!(shown.len(), 2);
    assert!(
        shown[0].title.contains("FFmpeg"),
        "the dialog's title: {:?}",
        shown[0].title
    );
}
