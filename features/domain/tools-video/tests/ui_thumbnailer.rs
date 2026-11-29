//! Kittests of the video thumbnailer window (S-TOOL-16), ported from `$TS packages/ui-dom/test/video-thumbnailer-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Mutex;
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::ui::host::{PickKind, VideoHost};
use sx_feature_tools_video::ui::thumbnailer::{ThumbnailerUi, render_window};
use sx_feature_tools_video::ui::{Look, VideoCmd};
use sx_feature_tools_video::video_tools::state::JobView;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_tools_data::video::VideoThumbnailOptions;
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// A host that answers like the `$TS` test's `videoTools` service and records what it was asked.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
}

impl VideoHost for FakeHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        self.calls.lock().unwrap().push(format!("pick {kind:?}"));
        // The video picker and the folder picker answer with fixed paths
        match kind {
            PickKind::Video => Some("/v/a.mp4".into()),
            PickKind::Folder | PickKind::Gif | PickKind::SaveVideo | PickKind::SaveGif => Some("/out".into()),
        }
    }
    fn output_for(&self, _input: &str) -> (String, String) {
        (String::new(), String::new())
    }
    fn reveal(&self, path: &str) {
        self.calls.lock().unwrap().push(format!("reveal {path}"));
    }
    fn save_thumbnail_options(&self, options: &VideoThumbnailOptions, last_video: &str) {
        self.calls.lock().unwrap().push(format!(
            "save count={} video={last_video}",
            options.thumbnail_count
        ));
    }
}

/// The form, the job and what the window asked for.
struct Rig {
    form: ThumbnailerUi,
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

fn window(video: Option<&str>) -> Harness<'static, Rig> {
    // The window over default options and an optional starting video
    let form = ThumbnailerUi::new(VideoThumbnailOptions::default(), video.map(str::to_owned));
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 900.0))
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
                host: FakeHost::default(),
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

/// Covers: [F-T-20][S-TOOL-16] shows the saved options; Create needs a video and Browse fills it and remembers it
#[test]
fn shows_the_saved_options_create_needs_a_video_and_browse_remembers_it() {
    // Defaults, then browse
    let mut h = window(None);
    assert_eq!(text(&h, "vth-count"), "9");
    assert!(disabled(&h, "vth-create"));
    click(&mut h, "vth-browse");
    assert_eq!(text(&h, "vth-video"), "/v/a.mp4");
    assert!(!disabled(&h, "vth-create"));
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"save count=9 video=/v/a.mp4".to_string())
    );
}

/// Covers: [F-T-20][S-TOOL-16] number boxes are clamped and saved; the sheet options appear only while combining
#[test]
fn number_boxes_are_clamped_and_the_sheet_options_follow_the_combine_box() {
    // Set up the pieces used below
    // An out-of-range count is typed and committed by leaving the box
    let mut h = window(None);
    h.get_by(|n| n.author_id() == Some("vth-count")).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by(|n| n.author_id() == Some("vth-count")).type_text("500");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.starts_with("save count=100"))
    );
    assert!(has(&h, "vth-sheet-options"));
    click(&mut h, "vth-combine");
    assert!(!has(&h, "vth-sheet-options"));
    click(&mut h, "vth-combine");
    assert!(has(&h, "vth-columns"));
}

/// Covers: [F-T-20][S-TOOL-16] the custom location shows a folder box that gates Create; Browse picks the folder
#[test]
fn the_custom_location_shows_a_folder_box_that_gates_create() {
    // Choose Custom folder with a video
    let mut h = window(Some("/v/a.mp4"));
    assert!(!disabled(&h, "vth-create"));
    assert!(!has(&h, "vth-folder"));
    click(&mut h, "vth-location");
    click(&mut h, "vth-location-opt-2");
    assert!(has(&h, "vth-folder"));
    assert!(disabled(&h, "vth-create"));
    click(&mut h, "vth-folder-browse");
    assert_eq!(text(&h, "vth-folder"), "/out");
    assert!(!disabled(&h, "vth-create"));
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"pick Folder".to_string())
    );
}

/// Covers: [F-T-20][S-TOOL-16] Create runs and reports the created files
#[test]
fn create_runs_and_reports_the_created_files() {
    // A successful result
    let mut h = window(Some("/v/a.mp4"));
    click(&mut h, "vth-create");
    let cmd = h.state().cmds.last().cloned().unwrap();
    assert_eq!(cmd.id, "video_tools.thumbnails");
    assert_eq!(cmd.params["path"], "/v/a.mp4");
    h.state_mut().job = JobView {
        status: "done",
        generation: 1,
        files: vec!["/v/a_Thumbnail.png".into()],
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vth-status"), "Created 1 file(s).");
}

/// Covers: [F-T-20][S-TOOL-16] a failed run shows FFmpeg's message
#[test]
fn a_failed_run_shows_ffmpegs_message() {
    // A failure result
    let mut h = window(Some("/v/a.mp4"));
    click(&mut h, "vth-create");
    h.state_mut().job = JobView {
        status: "failed",
        generation: 1,
        message: Some("No thumbnails were created.".into()),
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vth-status"), "No thumbnails were created.");
}
