//! One test per state of the start screen (S-ED-02) and the New image dialog (S-ED-03): default, error line, URL box,
//! recent files and the dialog with a valid and an invalid draft. Each draws in a kittest harness, acts like a user
//! and reads the accessibility tree and the reported actions.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_editor::start::{NewImageDraft, StartError, StartScreen};
use sx_feature_editor::state::EditorState;
use sx_feature_editor::ui::model::build_view;
use sx_feature_editor::ui::render::{Action, Draw, show_editor};
use sx_feature_editor::ui::start::{StartAction, apply_start_action, build_start};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The start state a test draws and the actions it reported.
struct Rig {
    state: EditorState,
    i18n: I18n,
    theme: Theme,
    start: StartScreen,
    new_image: Option<NewImageDraft>,
    recent: Vec<String>,
    reported: Vec<StartAction>,
}

impl Rig {
    fn new() -> Self {
        // The catalogs the shell loads for this window
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
            .unwrap();
        Self {
            state: EditorState::new(false, 1.0, false),
            i18n,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            start: StartScreen::default(),
            new_image: None,
            recent: Vec::new(),
            reported: Vec::new(),
        }
    }

    /// One frame; the start actions of the frame are applied like the window does and recorded.
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        let mut view = build_view(&self.state, false, false, false);
        view.start = build_start(&self.start, self.new_image.as_ref(), &self.recent);
        let draw = Draw {
            theme: &self.theme,
            i18n: &self.i18n,
            view: &view,
            texture: None,
            bars: None,
        };
        let frame = show_editor(ui, &draw);
        // The host-owned actions are only recorded, local ones change the state
        for action in frame.actions {
            // Only start actions change the screen state
            if let Action::Start(a) = action {
                self.reported.push(a.clone());
                // The URL box opens through the host in the window; here it opens empty
                if apply_start_action(&mut self.start, &mut self.new_image, a) == Some(StartAction::UrlOpen) {
                    self.start.open_url_box(None);
                }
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

fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

/// Covers: [F-ED-02][S-ED-02] the default start screen lists every entry and the empty recent note
#[test]
fn default_start_lists_the_entries_and_no_recent_files() {
    let h = harness(Rig::new());
    // Every entry of the spec is there
    for id in [
        "editor-start-new",
        "editor-start-open",
        "editor-start-clipboard",
        "editor-start-url",
        "editor-start-exit",
    ] {
        assert!(has(&h, id), "{id}");
    }
    assert!(h.query_by_label("No recent image files yet.").is_some());
    assert!(!has(&h, "s-ed-03"));
}

/// Covers: [F-ED-02][S-ED-02] a failed load shows its error line
#[test]
fn error_state_shows_the_message() {
    let mut rig = Rig::new();
    rig.start.fail(StartError::ClipboardEmpty);
    let h = harness(rig);
    assert!(h.query_by_label("Clipboard does not contain an image.").is_some());
}

/// Covers: [F-ED-02][S-ED-02] Load image from URL shows the inline box; Load stays off until the URL is valid
#[test]
fn url_state_shows_the_box_and_load_needs_a_valid_url() {
    let mut h = harness(Rig::new());
    click(&mut h, "editor-start-url");
    assert!(has(&h, "editor-start-url-field"));
    // An empty box cannot load
    assert!(
        h.get_by(|n| n.author_id() == Some("editor-start-load"))
            .accesskit_node()
            .is_disabled()
    );
    h.state_mut().start.url.as_mut().unwrap().text = "https://example.com/a.png".to_owned();
    h.run();
    assert!(
        !h.get_by(|n| n.author_id() == Some("editor-start-load"))
            .accesskit_node()
            .is_disabled()
    );
    // Cancel hides the box again
    click(&mut h, "editor-start-url-cancel");
    assert!(!has(&h, "editor-start-url-field"));
}

/// Covers: [F-ED-02][S-ED-02] recent files are listed and a click reports the path
#[test]
fn recent_state_lists_files_and_reports_the_click() {
    // Set up, act, then check the result
    let mut rig = Rig::new();
    rig.recent = vec!["/pics/a.png".to_owned(), "/pics/b.png".to_owned()];
    let mut h = harness(rig);
    assert!(h.query_by_label("No recent image files yet.").is_none());
    click(&mut h, "editor-start-recent-1");
    assert_eq!(
        h.state().reported,
        vec![StartAction::Recent("/pics/b.png".to_owned())]
    );
}

/// Covers: [F-ED-03][S-ED-03] the New image dialog opens with the defaults and OK follows the draft's validity
#[test]
fn new_image_dialog_state_validates_the_draft() {
    let mut h = harness(Rig::new());
    click(&mut h, "editor-start-new");
    assert!(has(&h, "s-ed-03"));
    // The defaults are valid
    assert!(
        !h.get_by(|n| n.author_id() == Some("editor-new-ok"))
            .accesskit_node()
            .is_disabled()
    );
    h.state_mut().new_image.as_mut().unwrap().width = "0".to_owned();
    h.run();
    // A width of 0 is out of range
    assert!(
        h.get_by(|n| n.author_id() == Some("editor-new-ok"))
            .accesskit_node()
            .is_disabled()
    );
    // Cancel closes the dialog
    click(&mut h, "editor-new-cancel");
    assert!(!has(&h, "s-ed-03"));
}

/// A real pointer press and release on the widget: unlike the accessibility click it moves the keyboard focus.
fn press(h: &mut Harness<'_, Rig>, id: &str) {
    let at = h.get_by(|n| n.author_id() == Some(id)).rect().center();
    // Down then up at the widget's middle
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
    h.run();
}

/// The top-left y of the node with this id.
fn top(h: &Harness<'_, Rig>, id: &str) -> f32 {
    h.get_by(|n| n.author_id() == Some(id)).rect().min.y
}

/// Covers: [UI-F-11-01][S-ED-02] the start screen is a 720 wide card with the five rows in the old order, 300 wide, and the
/// recent files list beside them
/// Spec: `$TS packages/ui-dom/src/editor/session/dialogs.tsx:176`: a `Dialog` `s-ed-02` of width 720; a column of 300 with
/// Create new image…, Open image file…, Load image from clipboard, Load image from URL…, Exit; the list of recent files right of it.
#[test]
fn the_start_screen_is_a_card_with_five_rows_and_the_recent_list_beside_them() {
    let h = harness(Rig::new());
    // The card itself is the dialog of the old app
    let card = h.get_by(|n| n.author_id() == Some("s-ed-02")).rect();
    assert!((card.width() - 720.0).abs() < 1.5, "card width {}", card.width());
    // The rows run top to bottom in the old order
    let ids = [
        "editor-start-new",
        "editor-start-open",
        "editor-start-clipboard",
        "editor-start-url",
        "editor-start-exit",
    ];
    // Every row is under the one before it
    for pair in ids.windows(2) {
        assert!(
            top(&h, pair[0]) < top(&h, pair[1]),
            "{} is not above {}",
            pair[0],
            pair[1]
        );
    }
    // Each row is the left column wide (300) and inside the card
    // (the old card is 440 high: head, five 62 px rows 8 px apart, body padding)
    assert!(
        (card.height() - 440.0).abs() < 2.0,
        "card height {}",
        card.height()
    );
    // Each row is as wide as the column
    for id in ids {
        let row = h.get_by(|n| n.author_id() == Some(id)).rect();
        assert!((row.width() - 300.0).abs() < 1.5, "{id} width {}", row.width());
        assert!(card.contains_rect(row), "{id} sticks out of the card");
    }
    // The recent files caption is beside the rows, not under them
    let recent = h.get_by(|n| n.author_id() == Some("editor-start-recent")).rect();
    assert!(
        recent.min.x
            > h.get_by(|n| n.author_id() == Some("editor-start-new"))
                .rect()
                .max
                .x
    );
}

/// Covers: [UI-F-11-02][S-ED-02] Exit, the close button of the head and Escape all leave the editor
/// Spec: `dialogs.tsx:176` `onCancel={props.onExit}` and the `start-close` button; the Exit row calls `onExit`.
#[test]
fn exit_the_close_button_and_escape_all_ask_to_leave() {
    // Each way of leaving, on a fresh screen
    for how in ["exit", "close", "escape"] {
        let mut h = harness(Rig::new());
        // The way under test
        match how {
            "exit" => click(&mut h, "editor-start-exit"),
            "close" => click(&mut h, "editor-start-close"),
            _ => {
                h.key_press(egui::Key::Escape);
                h.run();
            }
        }
        assert_eq!(h.state().reported, vec![StartAction::Exit], "{how}");
    }
}

/// Covers: [UI-F-11-03][S-ED-02] a recent file is listed by its file name and a click reports its path
/// Spec: `dialogs.tsx` `renderRecent`: each row shows `getFileName(path)` with the full path as its tooltip; a click opens it.
#[test]
fn a_recent_file_shows_its_name_and_a_click_reports_its_path() {
    let mut rig = Rig::new();
    rig.recent = vec!["/pics/deep/a.png".to_owned()];
    let mut h = harness(rig);
    // The row reads the file name, not the path
    assert!(h.query_by_label("a.png").is_some(), "no row named a.png");
    assert!(
        h.query_by_label("/pics/deep/a.png").is_none(),
        "the row shows the whole path"
    );
    click(&mut h, "editor-start-recent-0");
    assert_eq!(
        h.state().reported,
        vec![StartAction::Recent("/pics/deep/a.png".to_owned())]
    );
}

/// The texts painted by the last frame, each with its rectangle: the words of a unit or a painted label have no node.
fn painted(h: &Harness<'_, Rig>) -> Vec<(String, egui::Rect)> {
    fn visit(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        // A group paints each of its shapes
        if let egui::Shape::Vec(shapes) = shape {
            shapes.iter().for_each(|s| visit(s, out));
        }
        // A painted text is what is collected
        if let egui::Shape::Text(t) = shape {
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            out.push((t.galley.text().to_owned(), rect));
        }
    }
    let mut out = Vec::new();
    // Every clipped shape of the frame
    for clipped in &h.output().shapes {
        visit(&clipped.shape, &mut out);
    }
    out
}

/// The rectangle of the widget with this id.
fn rect_of(h: &Harness<'_, Rig>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Covers: [UI-S-09-03][F-ED-03][S-ED-03] the old New Image dialog: 420 x 312, "Width:" and "Height:" left of fields with
/// "pixels", "Background:" with its two choices (`session/dialogs.tsx:36`)
#[test]
fn the_new_image_dialog_is_the_old_one() {
    let mut h = harness(Rig::new());
    click(&mut h, "editor-start-new");
    let card = rect_of(&h, "s-ed-03");
    assert_eq!((card.width(), card.height()), (420.0, 312.0), "{card:?}");
    let words = painted(&h);
    // The title and the three row labels are on screen as the old dialog words them
    for word in ["New Image", "Width:", "Height:", "Background:"] {
        assert!(words.iter().any(|(t, _)| t == word), "{word}: {words:?}");
    }
    // One unit in each of the two fields
    assert_eq!(
        words.iter().filter(|(t, _)| t == "pixels").count(),
        2,
        "{words:?}"
    );
    // Each label is left of its field, on the field's row
    for (word, field) in [("Width:", "editor-new-width"), ("Height:", "editor-new-height")] {
        let label = words.iter().find(|(t, _)| t == word).unwrap().1;
        let input = rect_of(&h, field);
        assert!(label.right() < input.left(), "{word}: {label:?} {input:?}");
        assert!(
            (label.center().y - input.center().y).abs() <= 2.0,
            "{word}: {label:?} {input:?}"
        );
    }
}

/// Covers: [UI-S-09-11][F-ED-03][S-ED-03] a width of 0 becomes the least size 1 (`NumberField` clamps: `fields.tsx:176`)
#[test]
fn a_zero_width_is_clamped_to_one() {
    let mut h = harness(Rig::new());
    click(&mut h, "editor-start-new");
    click(&mut h, "editor-new-width");
    // Replace the text with 0, then leave the field
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by(|n| n.author_id() == Some("editor-new-width"))
        .type_text("0");
    h.run();
    press(&mut h, "editor-new-height");
    assert_eq!(h.state().new_image.as_ref().unwrap().width, "1");
}

/// Covers: [UI-S-09-12][F-ED-03][S-ED-03] the solid background has a colour button, and its hex box changes the draft
/// (`ColorPicker`, `dialogs.tsx:62`)
#[test]
fn the_solid_background_picks_its_colour_from_a_swatch_button() {
    let mut h = harness(Rig::new());
    click(&mut h, "editor-start-new");
    // Transparent: no colour control
    assert!(!has(&h, "editor-new-color"));
    click(&mut h, "editor-new-solid");
    let button = h.get_by(|n| n.author_id() == Some("editor-new-color"));
    assert_eq!(button.accesskit_node().role(), egui::accesskit::Role::Button);
    // The button opens the hex box; typed colour becomes the draft's colour
    click(&mut h, "editor-new-color");
    click(&mut h, "editor-new-color-hex");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by(|n| n.author_id() == Some("editor-new-color-hex"))
        .type_text("#FF0000");
    h.run();
    assert_eq!(h.state().new_image.as_ref().unwrap().color, "#FF0000");
}

/// Covers: [UI-S-09-21][S-ED-02] the recent files column is the old one: the spaced `.caption` on a 14 px line and the list
/// box 220 px high with its border (`minHeight: 220`, `dialogs.tsx:176`)
#[test]
fn the_recent_column_is_the_old_one() {
    let h = harness(Rig::new());
    let node = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The caption line and the list box under it, sized as in the old picture
    let caption = node("editor-start-recent");
    assert!((caption.height() - 14.0).abs() < 0.5, "{caption:?}");
    let list = node("editor-start-recent-list");
    assert!((list.height() - 220.0).abs() < 0.5, "{list:?}");
}
