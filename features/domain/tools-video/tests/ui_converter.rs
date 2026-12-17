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

/// The window as the old one opens: 850 x 600 (the harness keeps 8 px at every side).
fn at_old_size(initial: Option<&str>) -> Harness<'static, Rig> {
    // The window opens at the standard size
    let mut h = window(initial);
    h.set_size(egui::vec2(866.0, 616.0));
    settle(&mut h);
    h
}

/// Frames until what depends on the previous frame has settled.
fn settle<S>(h: &mut Harness<'_, S>) {
    // Two frames for the layout, two more for what a card learns from its neighbour
    for _ in 0..4 {
        h.step();
    }
}

fn rect<S>(h: &Harness<'_, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Where the row label or text `wanted` is: of the nodes with those words the one first from the top, then from the left.
fn at<S>(h: &Harness<'_, S>, wanted: &str) -> egui::Pos2 {
    h.get_all_by_label(wanted)
        .map(|n| n.rect().left_top())
        .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).expect("numbers"))
        .unwrap_or_else(|| panic!("no `{wanted}`"))
}

/// The cards, top to bottom and left to right: the wide rectangles in the card colour.
fn cards<S>(h: &Harness<'_, S>) -> Vec<egui::Rect> {
    let card = Theme::new(ThemeMode::Dark, Accent::default_accent())
        .palette()
        .bg_card;
    let mut cards: Vec<egui::Rect> = h
        .output()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only rectangles can be cards
            if let egui::Shape::Rect(r) = &s.shape {
                // A card is the wide one in the card colour
                return (r.fill == card && r.rect.width() > 300.0).then_some(r.rect);
            }
            None
        })
        .collect();
    cards.sort_by(|a, b| {
        (a.top(), a.left())
            .partial_cmp(&(b.top(), b.left()))
            .expect("numbers")
    });
    cards
}

/// Asserts that `rect` is `x`, `y`, `w` by `h` in the old window (+ the harness's 8 px) within 2 px.
fn assert_old(rect: egui::Rect, (x, y, w, h): (f32, f32, f32, f32), what: &str) {
    let want = egui::Rect::from_min_size(egui::pos2(8.0 + x, 8.0 + y), egui::vec2(w, h));
    // Each edge may be off by the rounding of the old picture only
    assert!(
        (rect.min - want.min).abs().max_elem() <= 2.0 && (rect.size() - want.size()).abs().max_elem() <= 2.0,
        "{what}: {rect:?}, the old window has {want:?}"
    );
}

/// Covers: [UI-S-10-01] the converter is four cards as the old window: Input file; Encoding and Quality side by side; Output; then
/// the status line and Start encoding at the right (s-tool-14)
#[test]
fn converter_shows_the_old_cards_in_order() {
    // Scenario: the window as it opens, nothing chosen
    let h = at_old_size(None);
    let cards = cards(&h);
    assert_eq!(cards.len(), 4, "{cards:?}");
    // Their places in the old picture (the borders included)
    assert_old(cards[0], (20.0, 20.0, 810.0, 102.0), "Input file card");
    assert_old(cards[1], (20.0, 134.0, 401.0, 158.0), "Encoding card");
    assert_old(cards[2], (429.0, 134.0, 401.0, 158.0), "Quality card");
    assert_old(cards[3], (20.0, 304.0, 810.0, 190.0), "Output card");
    // The rows: a box 447 wide and Browse in the input card, the folder box with its button, the name box
    assert!(
        (rect(&h, "vc-browse").center().y - (8.0 + 88.0)).abs() <= 2.0,
        "{:?}",
        rect(&h, "vc-browse")
    );
    assert!(
        (rect(&h, "vc-browse").right() - (8.0 + 813.0)).abs() <= 2.0,
        "{:?}",
        rect(&h, "vc-browse")
    );
    assert_old(
        rect(&h, "vc-folder-browse"),
        (455.0, 358.0, 28.0, 28.0),
        "folder button",
    );
    // The labels: the card titles, then the rows in each card
    let words = ["Input file", "Encoding", "Quality", "Output"];
    let ys: Vec<f32> = words.iter().map(|w| at(&h, w).y).collect();
    assert!(ys[0] < ys[1] && ys[1] < ys[3], "{ys:?}");
    assert!(
        at(&h, "Video encoder:").y > at(&h, "Encoding").y
            && at(&h, "Use a target bitrate").y > at(&h, "Quality").y
            && at(&h, "Constant quality:").y > at(&h, "Use a target bitrate").y
            && at(&h, "File name:").y > at(&h, "Folder:").y
            && at(&h, "Open the output folder when finished").y > at(&h, "File name:").y,
        "the rows are not in the order of the old window"
    );
    // Start encoding ends at the right edge of the cards, the status line is above it
    assert_old(
        rect(&h, "vc-start"),
        (683.0, 534.0, 147.0, 34.0),
        "Start encoding",
    );
    assert!(
        rect(&h, "vc-status").bottom() <= rect(&h, "vc-start").top(),
        "status over start"
    );
}

/// Covers: [UI-S-10-02] Start encoding is the accent button (`variant="primary"`): its words are painted in the accent's ink
#[test]
fn start_encoding_is_the_accent_button() {
    // Scenario: a video chosen, so that Start works
    let h = at_old_size(Some("/in/clip.mkv"));
    let ink = Theme::new(ThemeMode::Dark, Accent::default_accent())
        .accent
        .foreground;
    let found = h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The ink is the galley's own, or the shape's when the galley leaves it to the painter
            let colour = match t.galley.job.sections[0].format.color {
                egui::Color32::PLACEHOLDER => t.fallback_color,
                own => own,
            };
            // The one with the wanted words
            return (t.galley.text() == "Start encoding").then_some(colour);
        }
        None
    });
    assert_eq!(found, Some(ink));
}

/// Covers: [UI-S-10-37] the Encoding and Quality cards stay equally high when one of them gets shorter or taller (a grid row
/// stretches its cells)
#[test]
fn the_cards_of_a_row_stay_equally_high_when_the_content_changes() {
    // Scenario: the default encoder has a slider, GIF has none, VP9 has the checkbox and the slider again
    let mut h = at_old_size(Some("/in/clip.mkv"));
    // Each change is followed by the frames the cards need to learn it
    for codec in [12, 9, 2] {
        pick_codec(&mut h, codec);
        settle(&mut h);
        let cards = cards(&h);
        // The second and third cards are the row
        assert!(
            (cards[1].top() - cards[2].top()).abs() < 1.0
                && (cards[1].bottom() - cards[2].bottom()).abs() < 1.0,
            "codec {codec}: {cards:?}"
        );
    }
}
