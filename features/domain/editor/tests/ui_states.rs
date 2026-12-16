//! One test per screen state of the editor window (S-ED-01 canvas, S-ED-02 start, S-ED-04 exit confirmation): start,
//! picture, drawing, context menu and exit dialog. Each draws the screen in a kittest harness, reaches the state the way
//! a user would and reads the accessibility tree.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_editor::session::ExitAnswer;
use sx_feature_editor::state::{EditorState, Mods};
use sx_feature_editor::ui::events::canvas_events;
use sx_feature_editor::ui::model::build_view;
use sx_feature_editor::ui::render::{Action, Draw, show_editor};
use sx_feature_editor::ui::start::StartAction;
use sx_feature_editor::viewport::Size;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_raster::RgbaImage;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What a test draws and what the screen reported.
struct Rig {
    state: EditorState,
    i18n: I18n,
    theme: Theme,
    exit_dialog: bool,
    actions: Vec<Action>,
}

impl Rig {
    fn new(picture: bool) -> Self {
        // The catalogs the shell loads for this window
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
            .unwrap();
        let mut state = EditorState::new(false, 1.0, false);
        state.resize(Size {
            width: 1000.0,
            height: 700.0,
        });
        // Load a picture when the state starts with one
        if picture {
            state.load_picture(RgbaImage::new(400, 300, vec![255; 400 * 300 * 4]).unwrap());
        }
        Self {
            state,
            i18n,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            exit_dialog: false,
            actions: Vec::new(),
        }
    }

    /// One frame: sync, draw, then feed the frame's input to the editor like the window does.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // Draw first, then handle the input the frame carried
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        self.state.sync();
        let view = build_view(&self.state, false, false, self.exit_dialog);
        let draw = Draw {
            theme: &self.theme,
            i18n: &self.i18n,
            view: &view,
            texture: None,
            bars: None,
        };
        let frame = show_editor(ui, &draw);
        self.actions.extend(frame.actions);
        // Input counts only over the canvas
        if let Some((rect, response)) = &frame.canvas {
            let events = ui.input(|i| canvas_events(&i.events, *rect, response.hovered(), true, 0.0));
            // Each translated event goes to the editor
            for event in &events {
                self.state.handle(event, 0.0);
            }
        }
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    h.run();
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Covers: [F-ED-02][S-ED-02] no picture: the start screen offers a new image and the canvas is absent
#[test]
fn start_state_offers_a_new_image() {
    // Clicking New image opens the S-ED-03 dialog (R6-04 replaced the one-click stub)
    let mut h = harness(Rig::new(false));
    assert!(has(&h, "editor-start-new"));
    assert!(!has(&h, "editor-canvas"));
    h.get_by(|n| n.author_id() == Some("editor-start-new")).click();
    h.run();
    assert!(h.state().actions.contains(&Action::Start(StartAction::NewDialog)));
}

/// Covers: [F-ED-28][S-ED-01][UI-S-09-18] a picture is loaded: the canvas shows and the zoom is in the bottom bar; the old
/// editor has no status strip under the canvas (`editor-view.tsx`, plan S-09 step 2, D5)
#[test]
fn picture_state_shows_the_canvas_and_no_status_strip() {
    let h = harness(Rig::new(true));
    assert!(has(&h, "editor-canvas"));
    assert!(!has(&h, "editor-start-new"));
    assert!(!has(&h, "editor-status"));
}

/// Covers: [F-ED-28][S-ED-01] drawing: a drag with the rectangle tool adds one annotation and selects it
#[test]
fn drawing_state_adds_an_annotation_from_a_drag() {
    let mut h = harness(Rig::new(true));
    h.state_mut()
        .state
        .core
        .set_active_tool(sx_editor_core::EditorTool::Rectangle);
    let at = |x: f32, y: f32| Pos2::new(x, y);
    // The picture sits centered in the canvas; a drag across its middle draws
    for event in [
        Event::PointerMoved(at(400.0, 300.0)),
        Event::PointerButton {
            pos: at(400.0, 300.0),
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerMoved(at(500.0, 380.0)),
        Event::PointerButton {
            pos: at(500.0, 380.0),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ] {
        h.input_mut().events.push(event);
        h.run();
    }
    assert_eq!(h.state().state.core.annotations().len(), 1);
    assert!(h.state().state.is_dirty());
}

/// Covers: [F-ED-24][S-ED-01] context menu: a secondary click opens the menu with Undo disabled on a fresh picture
#[test]
fn context_menu_state_opens_on_a_secondary_click() {
    let mut h = harness(Rig::new(true));
    h.get_by(|n| n.author_id() == Some("editor-canvas"))
        .click_secondary();
    h.run();
    assert!(has(&h, "editor-menu"));
    // Undo is listed and cannot be picked yet
    let undo = h.get_by_label("Undo");
    assert!(undo.accesskit_node().is_disabled());
}

/// Covers: [F-ED-01][S-ED-04] exit confirmation: three answers, each reported
#[test]
fn exit_dialog_state_reports_each_answer() {
    // Open the dialog and press each button
    // One run per answer
    for (id, answer) in [
        ("editor-exit-cancel", ExitAnswer::Cancel),
        ("editor-exit-no", ExitAnswer::No),
        ("editor-exit-yes", ExitAnswer::Yes),
    ] {
        let mut rig = Rig::new(true);
        rig.exit_dialog = true;
        let mut h = harness(rig);
        assert!(has(&h, "s-ed-04"));
        h.get_by(|n| n.author_id() == Some(id)).click();
        h.run();
        assert!(h.state().actions.contains(&Action::Exit(answer)), "{id}");
    }
}

/// Covers: [F-ED-28][S-ED-01] egui key presses reach the editor as web-style codes with their modifiers
#[test]
fn modifiers_are_translated_for_keys() {
    let events = [Event::Key {
        key: egui::Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    }];
    let out = canvas_events(
        &events,
        egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(10.0, 10.0)),
        true,
        true,
        0.0,
    );
    assert_eq!(
        out,
        [sx_feature_editor::state::CanvasEvent::KeyDown {
            code: "KeyZ".into(),
            mods: Mods {
                ctrl: true,
                ..Mods::default()
            }
        }]
    );
}

/// Covers: [UI-S-09-02][F-ED-01][S-ED-04] the old Exit Confirmation: its title and message, *Cancel*, *No*, *Yes* from left to
/// right, 480 x 194, and Escape is Cancel (`dialogs.tsx:205`)
#[test]
fn the_exit_confirmation_is_the_old_one() {
    let mut rig = Rig::new(true);
    rig.exit_dialog = true;
    let mut h = harness(rig);
    // The old title and question
    assert!(h.query_all_by_label("Exit Confirmation").next().is_some());
    assert!(
        h.query_all_by_label(
            "There are unsaved changes. Would you like to save the changes before closing the image editor?"
        )
        .next()
        .is_some()
    );
    let rect = |h: &Harness<'_, Rig>, id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The card's size, the order of its buttons and Escape as Cancel
    let card = rect(&h, "s-ed-04");
    assert_eq!((card.width(), card.height()), (480.0, 194.0), "{card:?}");
    let (cancel, no, yes) = (
        rect(&h, "editor-exit-cancel"),
        rect(&h, "editor-exit-no"),
        rect(&h, "editor-exit-yes"),
    );
    assert!(
        cancel.right() < no.left() && no.right() < yes.left(),
        "{cancel:?} {no:?} {yes:?}"
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().actions.contains(&Action::Exit(ExitAnswer::Cancel)));
}
