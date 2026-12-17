//! Kittests of the video trimmer window (S-TOOL-15), ported from `$TS packages/ui-dom/test/video-trim-player-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::{Arc, Mutex};
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::trimmer::{TrimmerState, TrimmerStatus};
use sx_feature_tools_video::ui::host::{Frame, FrameSource, PickKind, VideoHost};
use sx_feature_tools_video::ui::trimmer::{TrimmerUi, render_window};
use sx_feature_tools_video::ui::{Look, VideoCmd};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_tools_data::video::format_trim_time;
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// A host that answers like the `$TS` test's `videoTools` service and records what it was asked.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
    /// The decoder the window may show frames of, when the test gives one.
    source: Option<Arc<dyn FrameSource>>,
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
    fn frames(&self) -> Option<Arc<dyn FrameSource>> {
        self.source.clone()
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
        // The window's own size (900 x 720) and the harness's 8 px margin: the old window is a column taller than 400
        .with_size(egui::vec2(916.0, 736.0))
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

/// The window as the old one opens: 900 x 720 (the harness keeps 8 px at every side).
fn at_old_size(state: TrimmerState, source: Option<Arc<dyn FrameSource>>) -> Harness<'static, Rig> {
    // The window opens at the standard size; the decoder is the test's
    let mut h = window(state);
    h.state_mut().host.source = source;
    h.set_size(egui::vec2(916.0, 736.0));
    h.step();
    h.step();
    h
}

fn rect<S>(h: &Harness<'_, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Where `wanted` was painted, and in what colour.
fn painted<S>(h: &Harness<'_, S>, wanted: &str) -> Option<(egui::Pos2, egui::Color32)> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The ink is the galley's own, or the shape's when the galley leaves it to the painter
            let ink = match t.galley.job.sections[0].format.color {
                egui::Color32::PLACEHOLDER => t.fallback_color,
                own => own,
            };
            // The one with the wanted words
            return (t.galley.text() == wanted).then_some((t.pos, ink));
        }
        None
    })
}

/// Covers: [UI-S-10-01] the trimmer reads as the old window top to bottom: the VIDEO caption with Open video…, the stage, the
/// frame steps with Play and the position, the timeline, Start / End with their jump buttons, Duration and Reset, Trim mode with
/// its two choices, Save and the folder button, and the hint (s-tool-15)
#[test]
fn trimmer_shows_the_old_labels_in_order() {
    // Scenario: the window as it opens, without a video
    let h = at_old_size(TrimmerState::default(), None);
    let (caption, _) = painted(&h, "VIDEO").expect("the caption");
    let open = rect(&h, "vt-open");
    // The caption row is first, Open video… at its right end
    assert!(
        caption.y < 50.0 && open.center().y < 50.0 && open.right() > 850.0,
        "{caption:?} {open:?}"
    );
    // The stage is 270 high and as wide as the column, with the invitation in it
    let stage = rect(&h, "vt-stage");
    assert!(
        (stage.height() - 270.0).abs() < 1.0 && stage.width() > 860.0,
        "{stage:?}"
    );
    assert!(
        stage.contains_rect(rect(&h, "vt-empty")),
        "the invitation lies in the stage"
    );
    // The transport row: three round-cornered buttons and the position
    let steps = [rect(&h, "vt-prev"), rect(&h, "vt-play"), rect(&h, "vt-next")];
    assert!(steps.windows(2).all(|w| w[0].right() <= w[1].left()), "{steps:?}");
    assert!(
        steps
            .iter()
            .all(|r| r.top() >= stage.bottom() && (r.height() - 34.0).abs() < 1.0),
        "{steps:?}"
    );
    assert_eq!(text(&h, "vt-position"), "00:00.000 / 00:00.000");
    // The timeline is 56 high and as wide as the column
    let timeline = rect(&h, "vt-timeline");
    assert!(
        timeline.top() >= steps[0].bottom() && (timeline.height() - 56.0).abs() < 1.0,
        "{timeline:?}"
    );
    // Start, its jump button, End, its jump button, Duration, Reset: one row under the timeline
    let times = [
        rect(&h, "vt-start"),
        rect(&h, "vt-set-start"),
        rect(&h, "vt-end"),
        rect(&h, "vt-set-end"),
        rect(&h, "vt-duration"),
        rect(&h, "vt-reset"),
    ];
    assert!(
        times.windows(2).all(|w| w[0].right() <= w[1].left() + 0.5),
        "{times:?}"
    );
    assert!(
        times
            .iter()
            .all(|r| r.top() >= timeline.bottom() && r.center().y < timeline.bottom() + 60.0),
        "{times:?}"
    );
    // Trim mode: its word, the two choices, then Save and the folder button at the right
    let (mode, _) = painted(&h, "Trim mode:").expect("the Trim mode word");
    let choices = [
        rect(&h, "vt-lossless"),
        rect(&h, "vt-reencode"),
        rect(&h, "vt-save"),
        rect(&h, "vt-show-folder"),
    ];
    assert!(
        choices.windows(2).all(|w| w[0].right() <= w[1].left() + 0.5),
        "{choices:?}"
    );
    assert!(
        mode.y > times[0].bottom() && choices[3].right() > 850.0,
        "{mode:?} {choices:?}"
    );
    // The hint is last
    assert!(
        rect(&h, "vt-mode-hint").top() >= choices[2].bottom(),
        "the hint is under the mode row"
    );
}

/// Covers: [UI-S-10-02] Save trimmed video… is the accent button: its words are painted in the accent's ink (`.btn.primary`)
#[test]
fn save_trimmed_is_the_accent_button() {
    // Scenario: an opened video, so that Save works
    let h = at_old_size(opened(), None);
    let ink = Theme::new(ThemeMode::Dark, Accent::default_accent())
        .accent
        .foreground;
    assert_eq!(painted(&h, "Save trimmed video…").expect("Save").1, ink);
}

/// Covers: [UI-S-10-28] the frame buttons move the playhead by one frame and the jump buttons make it the start or the end
#[test]
fn the_frame_buttons_move_the_playhead_and_the_jump_buttons_take_it() {
    // Scenario: a 10 s clip; two frames forward, Set start here, three more, Set end here
    let mut h = at_old_size(opened(), None);
    click(&mut h, "vt-next");
    click(&mut h, "vt-next");
    assert_eq!(text(&h, "vt-position"), "00:00.067 / 00:10.000");
    click(&mut h, "vt-set-start");
    let cmd = h.state().cmds.last().unwrap().clone();
    assert_eq!(cmd.id, "video_trimmer.select");
    assert!(
        (cmd.params["start"].as_f64().unwrap() - 2.0 / 30.0).abs() < 1e-9,
        "{cmd:?}"
    );
    assert_eq!(cmd.params["end"], 10.0);
    // Three more frames forward
    for _ in 0..3 {
        click(&mut h, "vt-next");
    }
    click(&mut h, "vt-set-end");
    let cmd = h.state().cmds.last().unwrap().clone();
    assert!(
        (cmd.params["end"].as_f64().unwrap() - 5.0 / 30.0).abs() < 1e-9,
        "{cmd:?}"
    );
    // Previous frame never goes before the start of the clip
    for _ in 0..9 {
        click(&mut h, "vt-prev");
    }
    assert_eq!(text(&h, "vt-position"), "00:00.000 / 00:10.000");
}

/// A decoder that answers every time with a 2 x 2 frame and notes what was asked.
struct NoteSource {
    asked: Mutex<Vec<(String, i64)>>,
}

impl FrameSource for NoteSource {
    fn length(&self, _path: &str) -> Option<f64> {
        Some(10.0)
    }
    fn frame(&self, path: &str, seconds: f64) -> Option<Frame> {
        self.asked
            .lock()
            .unwrap()
            .push((path.to_owned(), (seconds * 1000.0).round() as i64));
        Some(Frame {
            width: 2,
            height: 2,
            rgba: vec![255; 16],
        })
    }
}

/// Covers: [UI-S-10-29] the stage shows the frame at the playhead: the decoder is asked for the opened file at the playhead time
#[test]
fn the_stage_asks_the_decoder_for_the_frame_at_the_playhead() {
    // Scenario: an opened clip with a decoder; step one frame forward
    let source = Arc::new(NoteSource {
        asked: Mutex::new(Vec::new()),
    });
    let mut h = at_old_size(opened(), Some(source.clone()));
    click(&mut h, "vt-next");
    // The decode runs on a worker thread: frames are stepped until it was asked
    for _ in 0..200 {
        // Both the first frame and the stepped one were asked for
        if source.asked.lock().unwrap().len() >= 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.step();
    }
    let asked = source.asked.lock().unwrap().clone();
    assert_eq!(asked.first(), Some(&("/v/clip.mp4".to_owned(), 0)), "{asked:?}");
    assert_eq!(asked.last(), Some(&("/v/clip.mp4".to_owned(), 33)), "{asked:?}");
}
