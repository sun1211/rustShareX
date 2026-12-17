//! Kittests of the animated GIF maker and trimmer windows (S-TOOL-18, S-TOOL-19), ported from
//! `$TS packages/ui-dom/test/gif-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Mutex;
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::gif::{GifState, MakerStatusView, TrimStatusView};
use sx_feature_tools_video::ui::gif_maker::{MakerUi, render_window as render_maker};
use sx_feature_tools_video::ui::gif_trimmer::{GifTrimUi, render_window as render_trimmer};
use sx_feature_tools_video::ui::host::{PickKind, VideoHost};
use sx_feature_tools_video::ui::{Look, VideoCmd};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// A host that answers like the `$TS` test's `videoTools` service and records what it was asked.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
    picks: Mutex<Vec<Vec<String>>>,
}

impl VideoHost for FakeHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        self.calls.lock().unwrap().push(format!("pick {kind:?}"));
        // The GIF picker answers with the source, the save pickers with the output
        match kind {
            PickKind::Gif => Some("/g/a.gif".into()),
            PickKind::SaveGif => Some("/g/cut.gif".into()),
            PickKind::Video | PickKind::Folder | PickKind::SaveVideo => None,
        }
    }
    fn pick_images(&self) -> Vec<String> {
        let mut picks = self.picks.lock().unwrap();
        // The scripted answers come in order, then nothing
        if picks.is_empty() {
            Vec::new()
        } else {
            picks.remove(0)
        }
    }
    fn output_for(&self, _input: &str) -> (String, String) {
        (String::new(), String::new())
    }
    fn reveal(&self, path: &str) {
        self.calls.lock().unwrap().push(format!("reveal {path}"));
    }
}

struct Rig<F> {
    form: F,
    state: GifState,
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

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.step();
    h.step();
}

fn settle<S>(h: &mut Harness<'_, S>) {
    h.step();
    h.step();
}

/// A window harness over a render function.
fn harness<F: Default + 'static>(
    state: GifState,
    draw: fn(&mut egui::Ui, &Look<'_>, &mut F, &GifState, &FakeHost) -> Vec<VideoCmd>,
) -> Harness<'static, Rig<F>> {
    // Set up the pieces used below
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .build_ui_state(
            move |ui, s: &mut Rig<F>| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "video", VIDEO_TOOLS_EN).unwrap();
                let theme = Theme::new(ThemeMode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let cmds = draw(ui, &look, &mut s.form, &s.state, &s.host);
                s.cmds.extend(cmds);
            },
            Rig {
                form: F::default(),
                state,
                host: FakeHost::default(),
                cmds: Vec::new(),
            },
        );
    settle(&mut h);
    h
}

fn maker(state: GifState) -> Harness<'static, Rig<MakerUi>> {
    harness(state, |ui, look, form, state, host| {
        render_maker(ui, look, form, state, host)
    })
}

fn trimmer(state: GifState) -> Harness<'static, Rig<GifTrimUi>> {
    harness(state, |ui, look, form, state, host| {
        render_trimmer(ui, look, form, state, host)
    })
}

/// The maker after two images were added.
fn two_images() -> GifState {
    GifState {
        images: vec!["/p/a.png".into(), "/p/b.png".into()],
        image_count: 2,
        maker_output: "/p/a.gif".into(),
        preview_count: 2,
        ..GifState::default()
    }
}

/// Covers: [F-T-22][S-TOOL-18] starts empty; Add fills the list and suggests the output; the preview needs two images
#[test]
fn the_maker_starts_empty_and_add_fills_the_list_and_the_preview() {
    // Empty first
    let mut h = maker(GifState::default());
    h.state_mut()
        .host
        .picks
        .lock()
        .unwrap()
        .push(vec!["/p/a.png".into(), "/p/b.png".into()]);
    assert_eq!(text(&h, "gm-empty"), "Add images to begin.");
    assert!(disabled(&h, "gm-create"));
    assert!(text(&h, "gm-preview-empty").contains("Add at least two images"));
    click(&mut h, "gm-add");
    let ids: Vec<_> = h.state().cmds.iter().map(|c| c.id).collect();
    assert_eq!(ids, ["gif_tools.add_images", "gif_tools.preview"]);
    // The kernel's state after both commands
    h.state_mut().state = two_images();
    settle(&mut h);
    assert_eq!(text(&h, "gm-count"), "2 images");
    assert_eq!(text(&h, "gm-output"), "/p/a.gif");
    assert_eq!(text(&h, "gm-summary"), "2 frames • 200 ms");
    assert!(has(&h, "gm-preview"));
    assert!(!disabled(&h, "gm-create"));
}

/// Covers: [F-T-22][S-TOOL-18] reorders and removes the selected row; the buttons follow the selection
#[test]
fn the_maker_reorders_and_removes_the_selected_row() {
    // Two rows, the last one selected
    let mut h = maker(two_images());
    assert!(disabled(&h, "gm-remove"));
    click(&mut h, "gm-row-1");
    assert!(disabled(&h, "gm-down"));
    click(&mut h, "gm-up");
    let cmd = h.state().cmds.last().unwrap().clone();
    assert_eq!(
        (
            cmd.id,
            cmd.params["index"].clone(),
            cmd.params["direction"].clone()
        ),
        ("gif_tools.move_image", 1.into(), (-1).into())
    );
    // The kernel swapped the rows
    h.state_mut().state.images = vec!["/p/b.png".into(), "/p/a.png".into()];
    settle(&mut h);
    assert_eq!(text(&h, "gm-row-0"), "b.png");
    click(&mut h, "gm-remove");
    assert_eq!(
        h.state()
            .cmds
            .iter()
            .find(|c| c.id == "gif_tools.remove_image")
            .unwrap()
            .params["index"],
        0
    );
    h.state_mut().state.images = vec!["/p/a.png".into()];
    settle(&mut h);
    assert_eq!(text(&h, "gm-count"), "1 images");
}

/// Covers: [F-T-22][S-TOOL-18] Create sends the options and shows the created message; the number boxes clamp
#[test]
fn the_maker_sends_clamped_options_and_creates() {
    // Set up the pieces used below
    // A delay under the minimum is clamped to 10 before it leaves the window
    let mut h = maker(two_images());
    h.get_by(|n| n.author_id() == Some("gm-delay")).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by(|n| n.author_id() == Some("gm-delay")).type_text("5");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let configure = h
        .state()
        .cmds
        .iter()
        .find(|c| c.id == "gif_tools.configure")
        .unwrap()
        .clone();
    assert_eq!(configure.params["delay"], 10.0);
    click(&mut h, "gm-loop");
    assert_eq!(h.state().cmds.last().unwrap().params["looped"], false);
    click(&mut h, "gm-create");
    assert_eq!(h.state().cmds.last().unwrap().id, "gif_tools.create");
    h.state_mut().state.maker_status = MakerStatusView::Created;
    settle(&mut h);
    assert_eq!(text(&h, "gm-status"), "Animated GIF created.");
}

/// Covers: [F-T-22][S-TOOL-18] a failed creation shows 'Failed to create GIF'
#[test]
fn the_maker_shows_a_failed_creation() {
    // A failure result
    let mut state = two_images();
    state.maker_status = MakerStatusView::Failed {
        message: "Unable to load image 2".into(),
    };
    let h = maker(state);
    assert_eq!(
        text(&h, "gm-status"),
        "Failed to create GIF: Unable to load image 2"
    );
}

/// A four-frame GIF with delays 10, 20, 30, 40 cs, all selected.
fn four_frames() -> GifState {
    GifState {
        source: Some("/g/a.gif".into()),
        trim_output: "/g/cut.gif".into(),
        starts: vec![0, 10, 30, 60, 100],
        opened: true,
        frame_count: 4,
        duration: 1.0,
        width: 6,
        height: 4,
        first: 0,
        end_exclusive: 4,
        ..GifState::default()
    }
}

/// Covers: [F-T-23][S-TOOL-19] an empty trimmer invites opening a GIF; Open GIF asks the picker and selects the whole animation
#[test]
fn the_trimmer_invites_opening_a_gif_and_open_selects_everything() {
    // No file first
    let mut h = trimmer(GifState::default());
    assert_eq!(text(&h, "gt-empty"), "Open or drop an animated GIF to begin");
    assert!(disabled(&h, "gt-save"));
    click(&mut h, "gt-open");
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"pick Gif".to_string())
    );
    assert_eq!(h.state().cmds.last().unwrap().id, "gif_tools.open");
    // The kernel opened it
    h.state_mut().state = four_frames();
    settle(&mut h);
    assert!(has(&h, "gt-picture"));
    assert_eq!(text(&h, "gt-frame"), "Frame 1 of 4");
    assert_eq!(text(&h, "gt-start"), "00:00.000");
    assert_eq!(text(&h, "gt-end"), "00:01.000");
}

/// Covers: [F-T-23][S-TOOL-19] Set start / Set end use the current frame and typed times snap to frame boundaries
#[test]
fn the_trimmer_marks_frames_and_snaps_typed_times() {
    // Step to frame 3 and mark the start
    let mut h = trimmer(four_frames());
    click(&mut h, "gt-next");
    click(&mut h, "gt-next");
    assert_eq!(text(&h, "gt-frame"), "Frame 3 of 4");
    click(&mut h, "gt-set-start");
    assert_eq!(h.state().cmds.last().unwrap().params["first"], 2);
    h.state_mut().state.first = 2;
    settle(&mut h);
    assert_eq!(text(&h, "gt-start"), "00:00.300");
    // A typed end goes to the kernel, which snaps it to 0.6
    h.get_by(|n| n.author_id() == Some("gt-end")).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by(|n| n.author_id() == Some("gt-end")).type_text("0.62");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let cmd = h.state().cmds.last().unwrap().clone();
    assert_eq!(
        (cmd.id, cmd.params["end"].clone()),
        ("gif_tools.select_times", 0.62.into())
    );
    h.state_mut().state.end_exclusive = 3;
    settle(&mut h);
    assert_eq!(text(&h, "gt-end"), "00:00.600");
    // Back to frame 1: the end mark takes the end of that frame
    click(&mut h, "gt-prev");
    click(&mut h, "gt-prev");
    assert_eq!(text(&h, "gt-frame"), "Frame 1 of 4");
    click(&mut h, "gt-set-end");
    assert_eq!(h.state().cmds.last().unwrap().params["last"], 0);
    h.state_mut().state.end_exclusive = 1;
    settle(&mut h);
    assert_eq!(text(&h, "gt-end"), "00:00.100");
}

/// Covers: [F-T-23][S-TOOL-19] Save asks for a file, cuts the selected frames in the chosen mode and reports Saved
#[test]
fn the_trimmer_saves_the_selected_frames_in_the_chosen_mode() {
    // Set up the pieces used below
    // Frames 2..4 re-encoded
    let mut h = trimmer(four_frames());
    click(&mut h, "gt-next");
    click(&mut h, "gt-set-start");
    assert_eq!(h.state().cmds.last().unwrap().params["first"], 1);
    click(&mut h, "gt-reencode");
    assert_eq!(h.state().cmds.last().unwrap().params["reencode"], true);
    click(&mut h, "gt-save");
    let ids: Vec<_> = h.state().cmds.iter().map(|c| c.id).collect();
    assert_eq!(
        &ids[ids.len() - 2..],
        ["gif_tools.set_trim_output", "gif_tools.trim"]
    );
    h.state_mut().state.trim_status = TrimStatusView::Saved;
    settle(&mut h);
    assert_eq!(text(&h, "gt-status"), "Saved: /g/cut.gif");
    click(&mut h, "gt-show-folder");
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"reveal /g/cut.gif".to_string())
    );
}

/// Covers: [F-T-23][S-TOOL-19] a refused lossless cut shows the host's message and Show output folder stays off
#[test]
fn the_trimmer_shows_a_refused_lossless_cut() {
    // The refusal text
    let mut state = four_frames();
    state.trim_status = TrimStatusView::Failed {
        message: "This cut needs earlier frames and cannot be saved losslessly. Select Re-encode trim mode and save again.".into(),
    };
    let h = trimmer(state);
    assert!(text(&h, "gt-status").contains("cannot be saved losslessly"));
    assert!(disabled(&h, "gt-show-folder"));
}

/// Covers: [F-T-23][S-TOOL-19] a file that is not an animated GIF shows the error
#[test]
fn the_trimmer_shows_the_error_of_a_file_that_is_not_a_gif() {
    // Open failed
    let state = GifState {
        trim_status: TrimStatusView::Failed {
            message: "This is not a valid animated GIF.".into(),
        },
        ..GifState::default()
    };
    let h = trimmer(state);
    assert_eq!(text(&h, "gt-error"), "This is not a valid animated GIF.");
    assert!(has(&h, "gt-empty"));
}

/// The maker as the old window opens: 1120 x 650 (the harness keeps 8 px at every side).
fn maker_at_old_size(state: GifState) -> Harness<'static, Rig<MakerUi>> {
    // The window opens at the standard size
    let mut h = maker(state);
    h.set_size(egui::vec2(1136.0, 666.0));
    settle(&mut h);
    h
}

fn rect<S>(h: &Harness<'_, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Where the node with the words `wanted` is: of those the one first from the top, then from the left.
fn at<S>(h: &Harness<'_, S>, wanted: &str) -> egui::Pos2 {
    h.get_all_by_label(wanted)
        .map(|n| n.rect().left_top())
        .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).expect("numbers"))
        .unwrap_or_else(|| panic!("no `{wanted}`"))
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

/// Covers: [UI-S-10-01] the maker is three columns as the old window: the image list with its buttons and count at the left,
/// the preview with its summary in the middle, the Animation and Output cards with Create GIF… at the right (s-tool-18)
#[test]
fn gif_maker_shows_the_old_labels_in_order() {
    // Scenario: the window as it opens, without images
    let h = maker_at_old_size(GifState::default());
    // The buttons of the list are one row, left to right, with the count at the right end of the column
    let row: Vec<egui::Rect> = ["gm-add", "gm-remove", "gm-up", "gm-down", "gm-count"]
        .iter()
        .map(|id| rect(&h, id))
        .collect();
    assert!(
        row.windows(2).all(|w| w[0].right() <= w[1].left() + 0.5)
            && row.iter().all(|r| (r.center().y - row[0].center().y).abs() < 2.0),
        "{row:?}"
    );
    assert!(
        row[4].right() > 8.0 + 270.0 - 14.0 && row[4].right() < 8.0 + 270.0,
        "{:?}",
        row[4]
    );
    // The list is under them and fills the column down to the hint
    let list = rect(&h, "gm-list");
    let empty = rect(&h, "gm-empty");
    assert!(
        list.top() >= row[0].bottom() && list.height() > 450.0 && empty.top() >= list.bottom(),
        "{list:?} {empty:?}"
    );
    // The preview is in the middle: its heading at the left, the summary at the right, the hint in the box
    let heading = at(&h, "Preview");
    let summary = rect(&h, "gm-summary");
    let hint = rect(&h, "gm-preview-empty");
    assert!(
        heading.x > 8.0 + 270.0 && summary.right() < 8.0 + 1120.0 - 320.0 && summary.left() > heading.x,
        "{heading:?} {summary:?}"
    );
    assert!(
        hint.center().x > 400.0 && hint.center().x < 700.0 && hint.center().y > heading.y + 100.0,
        "{hint:?}"
    );
    // The right column: the two cards, their rows in order, and Create GIF… last at the full width of the column
    let right = [
        "Animation",
        "Frame delay:",
        "Repeat count:",
        "0 repeats forever.",
        "Output",
        "Output file",
    ];
    let ys: Vec<f32> = right.iter().map(|w| at(&h, w).y).collect();
    assert!(
        ys.windows(2).all(|w| w[0] < w[1]) && at(&h, "Animation").x > 8.0 + 1120.0 - 320.0,
        "{ys:?}"
    );
    let browse = rect(&h, "gm-browse");
    let create = rect(&h, "gm-create");
    // Browse ends inside the card (old picture: 1087 of 1120), Create at the column's 16 px padding (1104)
    assert!(
        (browse.right() - (8.0 + 1087.0)).abs() < 3.0
            && create.top() > browse.bottom()
            && create.width() > 280.0
            && (create.right() - (8.0 + 1104.0)).abs() < 2.0,
        "{browse:?} {create:?}"
    );
}

/// Covers: [UI-S-10-02] Create GIF… is the accent button (`variant="primary"`): its words are painted in the accent's ink
#[test]
fn create_gif_is_the_accent_button() {
    // Scenario: two images, so that Create works
    let h = maker_at_old_size(two_images());
    let ink = Theme::new(ThemeMode::Dark, Accent::default_accent())
        .accent
        .foreground;
    assert_eq!(painted(&h, "Create GIF…").expect("Create").1, ink);
}

/// Covers: [UI-S-10-33] the preview box is a box that fills the middle column, with the hint in it, and the list shows each
/// image as a row of its file name
#[test]
fn the_preview_fills_the_middle_and_the_list_rows_carry_the_file_names() {
    // Scenario: two images
    let h = maker_at_old_size(two_images());
    // The animation box is as high as the window less the heading row and the paddings
    let preview = rect(&h, "gm-preview");
    assert!(preview.height() > 500.0 && preview.width() > 400.0, "{preview:?}");
    // One row per image, named by its file
    assert_eq!(text(&h, "gm-row-0"), "a.png");
    assert_eq!(text(&h, "gm-row-1"), "b.png");
}

/// The GIF trimmer as the old window opens: 900 x 720 (the harness keeps 8 px at every side).
fn trimmer_at_old_size(state: GifState) -> Harness<'static, Rig<GifTrimUi>> {
    // The window opens at the standard size
    let mut h = trimmer(state);
    h.set_size(egui::vec2(916.0, 736.0));
    settle(&mut h);
    h
}

/// Asserts that `rect` starts at (`x`, `y`) of the old window (+ the harness's 8 px) and is `size` big, within 2 px.
fn assert_old(rect: egui::Rect, (x, y): (f32, f32), size: (f32, f32), what: &str) {
    let want = egui::Rect::from_min_size(egui::pos2(8.0 + x, 8.0 + y), egui::vec2(size.0, size.1));
    // Each edge may be off by the rounding of the old picture only
    assert!(
        (rect.min - want.min).abs().max_elem() <= 2.0 && (rect.size() - want.size()).abs().max_elem() <= 2.0,
        "{what}: {rect:?}, the old window has {want:?}"
    );
}

/// Covers: [UI-S-10-01] the GIF trimmer is one column as the old window: the GIF row, the picture box, the transport with the
/// frame counter and bar, the strip, the times, the mode row with Save and Show output folder at the right (s-tool-19)
#[test]
fn gif_trimmer_shows_the_old_rows_in_order() {
    // Scenario: the window as it opens, without a GIF
    let h = trimmer_at_old_size(GifState::default());
    // Open GIF… is the small button at the right end of the caption row, the picture box is 270 high
    assert_old(rect(&h, "gt-open"), (777.0, 16.0), (107.0, 28.0), "Open GIF…");
    assert_old(rect(&h, "gt-stage"), (16.0, 52.0), (868.0, 270.0), "picture box");
    // The three round buttons are 34 px wide and 12 px apart, the counter 12 px after them
    assert_old(rect(&h, "gt-prev"), (16.0, 330.0), (34.0, 34.0), "previous");
    assert_old(rect(&h, "gt-play"), (62.0, 330.0), (34.0, 34.0), "play");
    assert_old(rect(&h, "gt-next"), (108.0, 330.0), (34.0, 34.0), "next");
    assert!(
        (rect(&h, "gt-frame").left() - (8.0 + 154.0)).abs() <= 2.0,
        "{:?}",
        rect(&h, "gt-frame")
    );
    // The strip is 56 high under the transport, as wide as the column
    assert_old(rect(&h, "gt-timeline"), (16.0, 372.0), (868.0, 56.0), "strip");
    // The times: the jump buttons are 28 wide and follow the 110 wide boxes, which sit on the middle line of the 34 high row
    assert_old(
        rect(&h, "gt-set-start"),
        (185.0, 439.0),
        (28.0, 28.0),
        "set start",
    );
    assert_old(rect(&h, "gt-set-end"), (386.0, 439.0), (28.0, 28.0), "set end");
    assert_old(rect(&h, "gt-reset"), (561.0, 439.0), (28.0, 28.0), "reset");
    let middle = rect(&h, "gt-start").center().y;
    assert!((middle - (8.0 + 453.0)).abs() <= 1.0, "{middle}");
    // The mode row: Save and Show output folder end at the right edge, 12 px apart; their widths follow the words, which the
    // fonts set to within 4 px of the old picture
    let (save, folder) = (rect(&h, "gt-save"), rect(&h, "gt-show-folder"));
    assert!((folder.right() - (8.0 + 884.0)).abs() <= 2.0, "{folder:?}");
    assert!(
        (folder.width() - 182.0).abs() <= 4.0 && (save.width() - 173.0).abs() <= 4.0,
        "{save:?} {folder:?}"
    );
    assert!(
        (folder.left() - save.right() - 12.0).abs() <= 1.0,
        "{save:?} {folder:?}"
    );
    assert!(
        (save.top() - (8.0 + 486.0)).abs() <= 2.0 && (save.height() - 34.0).abs() <= 1.0,
        "{save:?}"
    );
}

/// Covers: [UI-S-10-02] Save trimmed GIF… is the accent button (`variant="primary"`): its words are painted in the accent's ink
#[test]
fn save_trimmed_gif_is_the_accent_button() {
    // Scenario: an open GIF, so that Save works
    let h = trimmer_at_old_size(four_frames());
    let ink = Theme::new(ThemeMode::Dark, Accent::default_accent())
        .accent
        .foreground;
    assert_eq!(painted(&h, "Save trimmed GIF…").expect("Save").1, ink);
}

/// Covers: [UI-S-10-35] a refused file is told in a box above the picture, and the picture box stays
#[test]
fn a_refused_gif_is_a_box_above_the_picture() {
    // Scenario: the file was not a GIF
    let state = GifState {
        trim_status: TrimStatusView::Failed {
            message: "This is not a valid animated GIF.".into(),
        },
        ..GifState::default()
    };
    let h = trimmer_at_old_size(state);
    let error = rect(&h, "gt-error");
    let stage = rect(&h, "gt-stage");
    // The box is over the picture box, which keeps its invitation
    assert!(
        error.bottom() <= stage.top() && error.width() > 800.0,
        "{error:?} {stage:?}"
    );
    assert!(has(&h, "gt-empty"));
}

/// Covers: [UI-S-10-36] the time boxes of a window that has no GIF yet read 00:00.000, as the old window's do
#[test]
fn the_time_boxes_of_an_empty_trimmer_read_zero() {
    // Scenario: the window as it opens
    let h = trimmer_at_old_size(GifState::default());
    // Both boxes hold the zero time, not an empty text
    assert_eq!(text(&h, "gt-start"), "00:00.000");
    assert_eq!(text(&h, "gt-end"), "00:00.000");
}
