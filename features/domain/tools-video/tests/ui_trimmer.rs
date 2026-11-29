//! Kittests of the video trimmer window (S-TOOL-15), ported from `$TS packages/ui-dom/test/video-trim-player-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Mutex;
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::trimmer::{TrimmerState, TrimmerStatus};
use sx_feature_tools_video::ui::host::{PickKind, VideoHost};
use sx_feature_tools_video::ui::trimmer::{TrimmerUi, render_window};
use sx_feature_tools_video::ui::{Look, VideoCmd};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_tools_data::video::format_trim_time;
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// A host that answers like the `$TS` test's `videoTools` service and records what it was asked.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
}

impl VideoHost for FakeHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        self.calls.lock().unwrap().push(format!("pick {kind:?}"));
        // The save picker answers with the cut's path, the open picker with the clip
        match kind {
            PickKind::SaveVideo => Some("/v/cut.mp4".into()),
            PickKind::Video | PickKind::Folder | PickKind::Gif | PickKind::SaveGif => {
                Some("/v/clip.mp4".into())
            }
        }
    }
    fn output_for(&self, _input: &str) -> (String, String) {
        (String::new(), String::new())
    }
    fn reveal(&self, path: &str) {
        self.calls.lock().unwrap().push(format!("reveal {path}"));
    }
}

/// What the kernel holds, the boxes and what the window asked for.
struct Rig {
    form: TrimmerUi,
    state: TrimmerState,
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

/// An opened 10 s clip, all selected.
fn opened() -> TrimmerState {
    TrimmerState {
        input: Some("/v/clip.mp4".into()),
        output: "/v/cut.mp4".into(),
        opened: true,
        duration: 10.0,
        end: 10.0,
        start_text: format_trim_time(0.0),
        end_text: format_trim_time(10.0),
        ..TrimmerState::default()
    }
}

fn window(state: TrimmerState) -> Harness<'static, Rig> {
    // Set up the pieces used below
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 400.0))
        .build_ui_state(
            |ui, s: &mut Rig| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "video", VIDEO_TOOLS_EN).unwrap();
                let theme = Theme::new(ThemeMode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let cmds = render_window(ui, &look, &mut s.form, &s.state, &s.host);
                s.cmds.extend(cmds);
            },
            Rig {
                form: TrimmerUi::default(),
                state,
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

/// Types into a time box and presses Enter.
fn enter_time(h: &mut Harness<'_, Rig>, id: &str, value: &str) {
    // Set up the pieces used below
    h.get_by(|n| n.author_id() == Some(id)).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by(|n| n.author_id() == Some(id)).type_text(value);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

/// Covers: [F-T-19][S-TOOL-15] an opened video selects all of it, Lossless is the default and Save is available
#[test]
fn opens_a_video_with_everything_selected_lossless_and_save_available() {
    // Set up the pieces used below
    // The state after the probe answered
    let mut h = window(opened());
    assert_eq!(text(&h, "vt-end"), "00:10.000");
    assert_eq!(text(&h, "vt-start"), "00:00.000");
    assert_eq!(text(&h, "vt-duration"), "Duration: 00:10.000");
    assert!(text(&h, "vt-mode-hint").contains("Copies the original streams"));
    click(&mut h, "vt-reencode");
    assert_eq!(h.state().cmds.last().unwrap().id, "video_trimmer.set_precise");
    assert_eq!(h.state().cmds.last().unwrap().params["precise"], true);
    h.state_mut().state.precise = true;
    h.step();
    h.step();
    assert!(text(&h, "vt-mode-hint").contains("H.264 / AAC MP4"));
    assert!(!disabled(&h, "vt-save"));
}

/// Covers: [F-T-19][S-TOOL-15] typed times commit on Enter, bad text reverts, Reset restores the whole clip
#[test]
fn typed_times_commit_on_enter_bad_text_reverts_and_reset_restores_the_clip() {
    // A good time is sent to the kernel
    let mut h = window(opened());
    enter_time(&mut h, "vt-start", "2.5");
    let cmd = h.state().cmds.last().unwrap().clone();
    assert_eq!(
        (cmd.id, cmd.params["field"].clone(), cmd.params["text"].clone()),
        ("video_trimmer.set_time", "start".into(), "2.5".into())
    );
    // The kernel answers with the formatted time and the shorter selection
    h.state_mut().state.start = 2.5;
    h.state_mut().state.start_text = "00:02.500".into();
    h.step();
    h.step();
    assert_eq!(text(&h, "vt-start"), "00:02.500");
    assert_eq!(text(&h, "vt-duration"), "Duration: 00:07.500");
    // Garbage is sent too, and the box shows the last good value again
    enter_time(&mut h, "vt-end", "nonsense");
    assert_eq!(h.state().cmds.last().unwrap().params["text"], "nonsense");
    assert_eq!(text(&h, "vt-end"), "00:10.000");
    click(&mut h, "vt-reset");
    let cmd = h.state().cmds.last().unwrap().clone();
    assert_eq!(
        (cmd.id, cmd.params["start"].clone(), cmd.params["end"].clone()),
        ("video_trimmer.select", 0.0.into(), 10.0.into())
    );
}

/// Covers: [F-T-19][S-TOOL-15] Save asks for a file, cuts, reports Saved and enables Show output folder
#[test]
fn save_asks_for_a_file_cuts_reports_saved_and_enables_show_folder() {
    // Save picks the output, then starts the cut
    let mut h = window(opened());
    assert!(disabled(&h, "vt-show-folder"));
    click(&mut h, "vt-save");
    let ids: Vec<_> = h.state().cmds.iter().map(|c| c.id).collect();
    assert_eq!(ids, ["video_trimmer.set_output", "video_trimmer.start"]);
    assert_eq!(h.state().cmds[0].params["path"], "/v/cut.mp4");
    h.state_mut().state.status = TrimmerStatus::Saved;
    h.step();
    h.step();
    assert_eq!(text(&h, "vt-status"), "Saved: /v/cut.mp4");
    click(&mut h, "vt-show-folder");
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"reveal /v/cut.mp4".to_string())
    );
}

/// Covers: [F-T-19][S-TOOL-15] a failed cut shows FFmpeg's message and keeps Show output folder off
#[test]
fn a_failed_cut_shows_ffmpegs_message_and_keeps_show_folder_off() {
    // A failure result
    let mut state = opened();
    state.status = TrimmerStatus::Failed {
        message: "The output file already exists.".into(),
    };
    let h = window(state);
    assert_eq!(text(&h, "vt-status"), "The output file already exists.");
    assert!(disabled(&h, "vt-show-folder"));
}

/// Covers: [F-T-19][S-TOOL-15] an empty trimmer shows the open hint and Save is disabled
#[test]
fn an_empty_trimmer_shows_the_open_hint_and_save_is_disabled() {
    // No video yet
    let mut h = window(TrimmerState::default());
    assert!(text(&h, "vt-empty").contains("Open a video"));
    assert!(disabled(&h, "vt-save"));
    click(&mut h, "vt-open");
    let cmd = h.state().cmds.last().unwrap().clone();
    assert_eq!(
        (cmd.id, cmd.params["path"].clone()),
        ("video_trimmer.open", "/v/clip.mp4".into())
    );
    assert!(!has(&h, "vt-progress"));
}
