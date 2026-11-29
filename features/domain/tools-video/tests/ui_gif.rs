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
