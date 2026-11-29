//! Kittests of the video converter window (S-TOOL-14), ported from `$TS packages/ui-dom/test/video-converter-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Mutex;
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::ui::converter::{ConverterUi, render_window};
use sx_feature_tools_video::ui::host::{PickKind, VideoHost};
use sx_feature_tools_video::ui::{Look, VideoCmd};
use sx_feature_tools_video::video_tools::state::JobView;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// A host that answers like the `$TS` test's `videoTools` service and records what it was asked.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
}

impl VideoHost for FakeHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        self.calls.lock().unwrap().push(format!("pick {kind:?}"));
        // Video and folder pickers answer with fixed paths
        match kind {
            PickKind::Video => Some("/in/clip.mkv".into()),
            PickKind::Folder | PickKind::Gif | PickKind::SaveVideo | PickKind::SaveGif => {
                Some("/chosen".into())
            }
        }
    }
    fn output_for(&self, _input: &str) -> (String, String) {
        ("/in".into(), "clip-converted".into())
    }
    fn reveal(&self, path: &str) {
        self.calls.lock().unwrap().push(format!("reveal {path}"));
    }
}

/// The form, the job the kernel would hold and what the window asked for.
struct Rig {
    form: ConverterUi,
    job: JobView,
    host: FakeHost,
    cmds: Vec<VideoCmd>,
}

fn text<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.value().or_else(|| node.label()).unwrap_or_default()
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn window(initial: Option<&str>) -> Harness<'static, Rig> {
    // The window over a rig; an initial file is chosen before the first frame
    let mut form = ConverterUi::default();
    let host = FakeHost::default();
    // The window URL's file is chosen at start
    if let Some(path) = initial {
        form.choose(&host, path.to_owned());
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(720.0, 640.0))
        .build_ui_state(
            |ui, s: &mut Rig| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "video", VIDEO_TOOLS_EN).unwrap();
                // The dark theme the app starts with
                let theme = Theme::new(ThemeMode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let cmds = render_window(ui, &look, &mut s.form, &s.job, &s.host);
                s.cmds.extend(cmds);
            },
            Rig {
                form,
                job: JobView::default(),
                host,
                cmds: Vec::new(),
            },
        );
    h.step();
    h.step();
    h
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.step();
    h.step();
}

fn pick_codec(h: &mut Harness<'_, Rig>, index: usize) {
    // Open the combo, then take the option
    click(h, "vc-codec");
    click(h, &format!("vc-codec-opt-{index}"));
}

/// Covers: [F-T-18][S-TOOL-14] starts empty with the hint and Start disabled; Browse fills the input, folder and name
#[test]
fn starts_empty_with_the_hint_and_start_disabled_browse_fills_the_form() {
    // Open and browse
    let mut h = window(None);
    assert_eq!(text(&h, "vc-status"), "Choose a video to get started.");
    assert!(disabled(&h, "vc-start"));
    click(&mut h, "vc-browse");
    assert_eq!(text(&h, "vc-input"), "/in/clip.mkv");
    assert_eq!(text(&h, "vc-folder"), "/in");
    assert_eq!(text(&h, "vc-output-path"), "/in/clip-converted.mp4");
    assert_eq!(h.state().host.calls.lock().unwrap().as_slice(), ["pick Video"]);
    assert!(!disabled(&h, "vc-start"));
}

/// Covers: [F-T-18][S-TOOL-14] the codec decides the extension and the quality controls
#[test]
fn the_codec_decides_the_extension_and_the_quality_controls() {
    // Set up the pieces used below
    // The initial file, then vp9 (slider, .webm), a hardware codec (bitrate only), gif (none)
    let mut h = window(Some("/in/clip.mkv"));
    assert_eq!(text(&h, "vc-output-path"), "/in/clip-converted.mp4");
    assert!(has(&h, "vc-use-bitrate"));
    pick_codec(&mut h, 9);
    assert_eq!(text(&h, "vc-output-path"), "/in/clip-converted.webm");
    assert!(has(&h, "vc-quality"));
    click(&mut h, "vc-use-bitrate");
    assert!(has(&h, "vc-bitrate"));
    pick_codec(&mut h, 2);
    assert!(!has(&h, "vc-use-bitrate"));
    assert!(has(&h, "vc-bitrate"));
    pick_codec(&mut h, 12);
    assert!(has(&h, "vc-no-quality"));
}

/// Covers: [F-T-18][S-TOOL-14] Start converts with the chosen options, shows the complete message and opens the folder
#[test]
fn start_converts_with_the_chosen_options_and_opens_the_folder() {
    // A successful run with "open folder" on
    let mut h = window(Some("/in/clip.mkv"));
    assert!(!disabled(&h, "vc-start"));
    click(&mut h, "vc-start");
    let cmd = h.state().cmds.last().cloned().unwrap();
    assert_eq!(cmd.id, "video_tools.convert");
    assert_eq!(cmd.params["codec"], 0);
    assert_eq!(cmd.params["input"], "/in/clip.mkv");
    // The kernel finishes the job
    h.state_mut().job = JobView {
        status: "done",
        progress: 100,
        generation: 1,
        files: vec!["/out/clip-converted.mp4".into()],
        message: None,
    };
    h.step();
    h.step();
    assert_eq!(
        text(&h, "vc-status"),
        "Conversion complete: /out/clip-converted.mp4"
    );
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"reveal /in/clip-converted.mp4".to_string())
    );
}

/// Covers: [F-T-18][S-TOOL-14] failure, stop and a missing FFmpeg each show their own message; the folder box and picker work
#[test]
fn failure_stop_and_missing_ffmpeg_each_show_their_message() {
    // A failed run with the folder picked and "open folder" off
    let mut h = window(Some("/in/clip.mkv"));
    click(&mut h, "vc-open-folder");
    click(&mut h, "vc-folder-browse");
    assert_eq!(text(&h, "vc-folder"), "/chosen");
    click(&mut h, "vc-start");
    h.state_mut().job = JobView {
        status: "failed",
        generation: 1,
        message: Some("bad codec".into()),
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vc-status"), "Video conversion failed: bad codec");
    assert!(
        !h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.starts_with("reveal"))
    );
    // A running job shows Stop and the stopping text; the stop is a command
    h.state_mut().job = JobView {
        status: "running",
        generation: 2,
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vc-status"), "Converting video...");
    click(&mut h, "vc-stop");
    assert_eq!(h.state().cmds.last().unwrap().id, "video_tools.stop_convert");
    // A stopped job and a declined FFmpeg download
    h.state_mut().job = JobView {
        status: "stopped",
        generation: 2,
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vc-status"), "Conversion stopped.");
    h.state_mut().job = JobView {
        status: "noffmpeg",
        generation: 3,
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vc-status"), "FFmpeg is unavailable.");
}
