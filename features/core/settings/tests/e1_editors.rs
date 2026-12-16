//! E1: no row of the application settings window says "This editor is not available yet." (plan E1, gap G10).
//!
//! Spec: `docs/plan/v3/06-parity-map-and-next-steps.md` row E1 ("no 'not available yet' note on any page") and the
//! `$TS` pages they port (all from commit `6f1119d1`):
//!
//! * the three tray click actions are `job` controls, a combo over every job (`$TS packages/core/src/features/
//!   settings-ui/application-pages.ts:42-44`, `ui-dom/src/settings/kit/control-view.tsx:231-232`);
//! * the accent colour is a colour picker that stores `#RRGGBB` upper case (`control-view.tsx:114`, `misc.tsx:85`
//!   `onChange(event.target.value.toUpperCase())`);
//! * the custom screenshots folder is a `path` row with a "Browse…" button that stores the picked folder and keeps the
//!   stored one when the dialog is cancelled (`control-view.tsx:144-158`; `application-pages.ts:82`), off with its row
//!   (`isPickLocked`, line 174);
//! * the personal folder row has a path box, "Browse…" and "Open…" (`folder-editors.tsx:50-56`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::RefCell;
use sx_config::codec::default_value;
use sx_feature_settings::SETTINGS_EN;
use sx_feature_settings::ui::events::Action;
use sx_feature_settings::ui::model::{Card, Control, ControlKind, Page, Support};
use sx_feature_settings::ui::pages::application_pages;
use sx_feature_settings::ui::render::{Draw, show_settings};
use sx_feature_settings::ui::render_editors::EditorsView;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_sharex_json::{Value, read_json};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The note both settings windows draw for a control whose editor does not exist (`set-editor-pending`).
const NOTE: &str = "This editor is not available yet.";

/// Everything supported, so no control is hidden by the platform.
fn all_supported(_: &str) -> Support {
    Support::Yes
}

/// The English catalogs the window reads.
fn i18n() -> I18n {
    let mut i18n = I18n::new();
    // The kernel and the settings catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("settings", SETTINGS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

/// What one probe draws: a page of one control, over the default configuration.
struct Probe {
    page: Vec<Page>,
    config: sx_sharex_json::Value,
    i18n: I18n,
    theme: Theme,
}

/// Whether `control`, drawn alone on a page of the real window, shows the not-available-yet note.
fn draws_note(control: &Control) -> bool {
    // The control keeps its kind, path and editor; only the rules that could hide it are lifted
    let mut probe_control = control.clone();
    probe_control.visible_when = None;
    probe_control.enabled_when = None;
    probe_control.feature = None;
    probe_control.platforms = &[];
    let probe = Probe {
        page: vec![Page {
            id: "probe",
            cards: vec![Card {
                id: "probe",
                controls: vec![probe_control],
            }],
            parent: None,
        }],
        config: default_value("ApplicationConfig").unwrap(),
        i18n: i18n(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
    };
    // Draw the real window body over the probe page, then look for the note's text
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 640.0))
        .build_ui_state(
            |ui, probe: &mut Probe| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let draw = Draw {
                    theme: &probe.theme,
                    i18n: &probe.i18n,
                    pages: &probe.page,
                    config: &probe.config,
                    features: &all_supported,
                    platform: "macos",
                    selected: "probe",
                    restart_required: false,
                    editors: &EditorsView {
                        checklist: None,
                        personal: "/Users/me/Documents/ShareX",
                        integrations: &[],
                        integration_error: "",
                        formats: &sx_feature_settings::ui::editors::FormatsEditor::default(),
                    },
                };
                show_settings(ui, &draw);
            },
            probe,
        );
    h.run();
    h.query_by_label(NOTE).is_some()
}

/// A readable name of what a control edits: its kind and, for a custom row, the editor it asks for.
fn describe(control: &Control) -> String {
    // A custom control names its editor; the others are told by the name of their kind
    let kind = if let ControlKind::Custom { editor } = &control.kind {
        format!("Custom(editor \"{editor}\")")
    } else {
        format!("{:?}", control.kind)
            .split(['{', ' '])
            .next()
            .unwrap_or("")
            .to_owned()
    };
    format!("{kind} path={:?}", control.path)
}

/// Covers: [S-SET-01][F-UI-18] plan E1 "no 'not available yet' note on any page".
/// Scenario: every control of the 13 application pages is drawn on its own (rules lifted, so a control a default
/// configuration hides is checked too); the test fails with the full list of those that still draw the note.
#[test]
fn no_application_setting_draws_the_not_available_yet_note() {
    let mut pending: Vec<String> = Vec::new();
    // Every page, every card, every control of the real definitions
    for page in application_pages() {
        for card in &page.cards {
            for control in &card.controls {
                // A control that draws the note is listed with its place and what it edits
                if draws_note(control) {
                    pending.push(format!(
                        "{}/{}/{} ({})",
                        page.id,
                        card.id,
                        control.id,
                        describe(control)
                    ));
                }
            }
        }
    }
    assert!(
        pending.is_empty(),
        "{} application setting(s) still draw {NOTE:?}:\n{}",
        pending.len(),
        pending.join("\n")
    );
}

/// What a window test draws: the real pages on one selected page, over a configuration the test edits.
struct Win {
    config: Value,
    selected: String,
    i18n: I18n,
    theme: Theme,
    actions: RefCell<Vec<Action>>,
}

/// The default `ApplicationConfig` with `member` of the `ThemeOptions` object replaced.
fn config_with_theme(member: &str, value: Value) -> Value {
    let mut config = default_value("ApplicationConfig").unwrap();
    // The theme options are an object in the default document
    let options = config.as_object_mut().unwrap().get_mut("ThemeOptions").unwrap();
    options.as_object_mut().unwrap().insert(member, value);
    config
}

/// The real window body on page `selected` over `config`.
fn window(selected: &str, config: Value) -> Harness<'static, Win> {
    // The rig holds the page, the configuration and what the window reported
    let win = Win {
        config,
        selected: selected.to_owned(),
        i18n: i18n(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: RefCell::new(Vec::new()),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(950.0, 1200.0))
        .build_ui_state(
            |ui, win: &mut Win| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let pages = application_pages();
                let draw = Draw {
                    theme: &win.theme,
                    i18n: &win.i18n,
                    pages: &pages,
                    config: &win.config,
                    features: &all_supported,
                    platform: "macos",
                    selected: &win.selected,
                    restart_required: false,
                    editors: &EditorsView {
                        checklist: None,
                        personal: "/Users/me/Documents/ShareX",
                        integrations: &[],
                        integration_error: "",
                        formats: &sx_feature_settings::ui::editors::FormatsEditor::default(),
                    },
                };
                let actions = show_settings(ui, &draw);
                win.actions.borrow_mut().extend(actions);
            },
            win,
        );
    h.run();
    h
}

/// The `Set` actions reported so far, as (document path, value as JSON text).
fn sets(h: &Harness<'static, Win>) -> Vec<(String, String)> {
    h.state()
        .actions
        .borrow()
        .iter()
        .filter_map(|a| {
            // Only the writes count
            if let Action::Set { path, value } = a {
                Some((path.clone(), value.to_string()))
            } else {
                None
            }
        })
        .collect()
}

/// Stores a reported `Set` of a top-level key into the window's configuration, as the settings feature would.
fn store(h: &mut Harness<'static, Win>, key: &str, json_text: &str) {
    let value = read_json(json_text).unwrap();
    h.state_mut().config.as_object_mut().unwrap().insert(key, value);
    h.run();
}

/// The three tray click rows: control id and the document key each one writes.
const TRAY_ROWS: [(&str, &str); 3] = [
    ("s-control-trayleftdoubleclickaction", "TrayLeftDoubleClickAction"),
    ("s-control-trayleftclickaction", "TrayLeftClickAction"),
    ("s-control-traymiddleclickaction", "TrayMiddleClickAction"),
];

/// Covers: [S-SET-01][F-UI-18] General page, "Tray actions": three combos over every job (`HotkeyType`).
/// Spec: the options are the `HotkeyType` members in the original's order (`Enums.cs` HotkeyType: None, FileUpload,
/// FolderUpload, ClipboardUpload, ClipboardUploadWithContentViewer, UploadText, UploadURL, DragDropUpload, ShortenURL,
/// StopUploads, PrintScreen, ...), so option 10 is `PrintScreen`; picking it stores that member name as text under the
/// control's own key, and the combo then shows the option's label.
#[test]
fn each_tray_click_combo_stores_the_chosen_job_and_shows_it() {
    // One round per tray row; the three rows write three different keys
    for (id, key) in TRAY_ROWS {
        let mut h = window("general", default_value("ApplicationConfig").unwrap());
        // 1. Open the combo and read the label of option 10 before choosing it
        h.get_by(|n| n.author_id() == Some(id)).click();
        h.run();
        let option = format!("{id}-opt-10");
        let label = h
            .get_by(|n| n.author_id() == Some(option.as_str()))
            .accesskit_node()
            .label()
            .unwrap_or_default();
        // 2. Choose it: exactly one write, the member name under the control's key
        h.get_by(|n| n.author_id() == Some(option.as_str())).click();
        h.run();
        assert_eq!(sets(&h), [(key.to_owned(), "\"PrintScreen\"".to_owned())], "{id}");
        // 3. Once stored, the combo shows the chosen option's label
        store(&mut h, key, "\"PrintScreen\"");
        let shown = h
            .get_by(|n| n.author_id() == Some(id))
            .value()
            .unwrap_or_default();
        assert_eq!(shown, label, "{id}: the combo shows the stored job");
    }
}

/// Covers: [S-SET-01][F-UI-18] boundary: choosing the option that is already stored writes nothing.
/// Spec: the stored default of the left click is `RectangleRegion`, option 14 of the `HotkeyType` order.
#[test]
fn choosing_the_job_that_is_already_stored_writes_nothing() {
    let mut h = window("general", default_value("ApplicationConfig").unwrap());
    // Open the left click combo and pick RectangleRegion again
    h.get_by(|n| n.author_id() == Some("s-control-trayleftclickaction"))
        .click();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-control-trayleftclickaction-opt-14"))
        .click();
    h.run();
    assert_eq!(sets(&h), []);
}

/// Types `text` into the hex box of the accent colour picker on the Theme page and moves the focus away. The old control is a dropdown
/// (`.picker`): a click on it opens the popup that holds the hex box (`<id>-hex`).
fn type_accent(h: &mut Harness<'static, Win>, text: &str) {
    let id = "s-control-accentcolorhex";
    let hex = "s-control-accentcolorhex-hex";
    // Open the picker, focus the hex box, replace its whole content, then leave it
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
    h.get_by(|n| n.author_id() == Some(hex)).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by(|n| n.author_id() == Some(hex)).type_text(text);
    h.run();
    h.key_press(egui::Key::Tab);
    h.run();
}

/// A window on the Theme page with the accent colour box shown (the system accent is off).
fn accent_window() -> Harness<'static, Win> {
    window(
        "theme",
        config_with_theme("UseSystemAccentColor", Value::Bool(false)),
    )
}

/// Covers: [S-SET-01][F-UI-18] Theme page, "Accent color:" is a colour picker, not a free text box.
/// Spec: the stored value is `#RRGGBB` in upper case (`$TS misc.tsx:85` `onChange(value.toUpperCase())`). Green control:
/// a colour that already is canonical is stored as typed.
#[test]
fn the_accent_colour_stores_a_canonical_hex_value() {
    let mut h = accent_window();
    type_accent(&mut h, "#12AB34");
    // The last write is the typed colour; every write is a whole canonical colour
    let writes = sets(&h);
    assert_eq!(
        writes.last().map(|(p, v)| (p.as_str(), v.as_str())),
        Some(("ThemeOptions.AccentColorHex", "\"#12AB34\""))
    );
}

/// Covers: [S-SET-01][F-UI-18] the colour picker normalises what is typed to the stored format.
/// Spec: `#12ab34` is stored as `#12AB34` (upper case, 6 digits), never as the typed text.
#[test]
fn a_lower_case_accent_colour_is_stored_in_upper_case() {
    let mut h = accent_window();
    type_accent(&mut h, "#12ab34");
    let writes = sets(&h);
    assert_eq!(
        writes.last().map(|(p, v)| (p.as_str(), v.as_str())),
        Some(("ThemeOptions.AccentColorHex", "\"#12AB34\""))
    );
}

/// Covers: [S-SET-01][F-UI-18] failure path: text that is not a colour is never stored.
/// Spec: the colour input keeps the previous colour for text that does not parse (`ui-kit color_input`; `$TS` cannot
/// produce an invalid value at all, `control-view.tsx:55-59` falls back to `#1074C1` for a malformed stored one).
#[test]
fn text_that_is_not_a_colour_is_not_stored_as_the_accent() {
    let mut h = accent_window();
    type_accent(&mut h, "zzz");
    assert_eq!(sets(&h), []);
}

/// Covers: [S-SET-01][F-UI-18] Paths page, "Custom screenshots folder:" has a Browse button that follows its row.
/// Spec: the button is drawn with the path box and is off while "Use custom screenshots folder" is off, on when it is on
/// (`$TS control-view.tsx:155` `disabled={isPickLocked(disabled, onPick)}`).
#[test]
fn the_custom_screenshots_folder_has_a_browse_button_that_follows_its_switch() {
    let browse = "s-control-customscreenshotspath-browse";
    // Off: the button is there and greyed
    let mut off = default_value("ApplicationConfig").unwrap();
    off.as_object_mut()
        .unwrap()
        .insert("UseCustomScreenshotsPath", Value::Bool(false));
    let h = window("paths", off);
    assert!(
        h.get_by(|n| n.author_id() == Some(browse))
            .accesskit_node()
            .is_disabled()
    );
    // On: the same button can be pressed
    let mut on = default_value("ApplicationConfig").unwrap();
    on.as_object_mut()
        .unwrap()
        .insert("UseCustomScreenshotsPath", Value::Bool(true));
    let h = window("paths", on);
    assert!(
        !h.get_by(|n| n.author_id() == Some(browse))
            .accesskit_node()
            .is_disabled()
    );
}

/// Covers: [S-SET-01][F-UI-18] Paths page, "ShareX personal folder": Browse… asks to change the personal folder.
/// Spec: `$TS folder-editors.tsx:44-49` Browse… picks a folder and stores it as the personal folder. Here the pick and the
/// store are the existing personal-folder dialog flow (`events.rs` maps the button name `change-personal-folder` to
/// `settings.backup.open { op: "personal-folder" }`), so pressing Browse… reports exactly that button.
#[test]
fn the_personal_folder_browse_button_asks_for_the_personal_folder_dialog() {
    let mut h = window("paths", default_value("ApplicationConfig").unwrap());
    h.get_by(|n| n.author_id() == Some("s-personal-folder-browse"))
        .click();
    h.run();
    assert_eq!(
        h.state().actions.borrow().clone(),
        [Action::Run("change-personal-folder")]
    );
}

/// Covers: [UI-S-04-03] Theme page (old picture `s-set-01-theme`): with "Follow system theme" on, the card holds only that switch; turning it off
/// shows the Theme select, and turning it on again hides it.
#[test]
fn the_theme_select_shows_only_while_follow_system_theme_is_off() {
    let mut h = window("theme", config_with_theme("UseSystemTheme", Value::Bool(true)));
    let shown =
        |h: &Harness<'static, Win>| h.query_by(|n| n.author_id() == Some("s-control-theme")).is_some();
    // On: the select is not there
    assert!(
        !shown(&h),
        "the Theme select is shown while Follow system theme is on"
    );
    // The user turns it off: the window reports the write, the host stores it, the next frame shows the select
    h.get_by(|n| n.author_id() == Some("s-control-usesystemtheme"))
        .click();
    h.run();
    assert_eq!(
        sets(&h).last().map(|(p, v)| (p.as_str(), v.as_str())),
        Some(("ThemeOptions.UseSystemTheme", "false"))
    );
    h.state_mut()
        .config
        .as_object_mut()
        .unwrap()
        .get_mut("ThemeOptions")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .insert("UseSystemTheme", Value::Bool(false));
    h.run();
    assert!(
        shown(&h),
        "the Theme select is missing while Follow system theme is off"
    );
    // On again: gone again
    h.state_mut()
        .config
        .as_object_mut()
        .unwrap()
        .get_mut("ThemeOptions")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .insert("UseSystemTheme", Value::Bool(true));
    h.run();
    assert!(
        !shown(&h),
        "the Theme select stayed after Follow system theme went on"
    );
}

/// Covers: [UI-S-04-10] Paths page (old picture `s-set-01-paths`, `$TS folder-editors.tsx`): the personal folder is a mono path box with *Browse…* and
/// *Open…* on one row and a "Preview: <folder>" line under it; the screenshots folder is a "Preview: <folder>" line and *Open…*. *Open…* of the personal
/// folder asks the host to open that folder, *Open…* of the screenshots folder runs the screenshots-folder job.
#[test]
fn the_paths_page_has_the_personal_folder_row_the_previews_and_the_open_buttons() {
    let mut h = window("paths", default_value("ApplicationConfig").unwrap());
    let by =
        |h: &Harness<'static, Win>, id: &'static str| h.get_by(move |n| n.author_id() == Some(id)).rect();
    // 1. The box, Browse… and Open… are one row: the same middle line, the box first
    let (path, browse, open) = (
        by(&h, "s-personal-folder-path"),
        by(&h, "s-personal-folder-browse"),
        by(&h, "s-personal-folder-open"),
    );
    assert!(
        (path.center().y - browse.center().y).abs() <= 1.0
            && (browse.center().y - open.center().y).abs() <= 1.0,
        "not one row: path {path:?}, browse {browse:?}, open {open:?}"
    );
    assert!(
        path.right() < browse.left() && browse.right() < open.left(),
        "wrong order: path {path:?}, browse {browse:?}, open {open:?}"
    );
    // The preview line sits 8 px under the box's frame (`.v.g8`; the id sits on the edit, whose frame is 1 px bigger each side)
    let preview = by(&h, "s-personal-folder-preview");
    assert_eq!(
        preview.top() - (path.bottom() + 1.0),
        8.0,
        "preview {preview:?} under {path:?}"
    );
    // The box shows the folder in use
    let shown = h
        .get_by(|n| n.author_id() == Some("s-personal-folder-path"))
        .accesskit_node()
        .value()
        .unwrap_or_default();
    assert_eq!(shown, "/Users/me/Documents/ShareX");
    // 2. The preview lines read "Preview: " and the folder
    let label_of = |h: &Harness<'static, Win>, id: &'static str| {
        h.get_by(move |n| n.author_id() == Some(id))
            .accesskit_node()
            .label()
            .unwrap_or_default()
            .to_string()
    };
    assert_eq!(
        label_of(&h, "s-personal-folder-preview"),
        "Preview: /Users/me/Documents/ShareX"
    );
    assert_eq!(
        label_of(&h, "s-screenshots-folder-preview"),
        "Preview: /Users/me/Documents/ShareX/Screenshots"
    );
    // 3. The two Open… buttons report what they open
    h.get_by(|n| n.author_id() == Some("s-personal-folder-open"))
        .click();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-screenshots-folder-open"))
        .click();
    h.run();
    assert_eq!(
        *h.state().actions.borrow(),
        [
            Action::OpenPath("/Users/me/Documents/ShareX".to_owned()),
            Action::Run("open-screenshots-folder")
        ]
    );
}

/// Covers: [UI-S-04-11] Paths page (old picture `s-set-01-paths`, `$TS control-view.tsx`): a text row's box fills the control column (`Sub folder pattern:`,
/// x 527 to the card's inner right edge), a folder row is a 260 px monospace box with a 28 px *Browse…* after it (`<TextField mono width="lg">` +
/// `<Button size="sm">`).
#[test]
fn a_text_row_fills_its_column_and_a_folder_row_is_a_260_px_box_with_a_small_browse() {
    let h = window("paths", default_value("ApplicationConfig").unwrap());
    let rect = |id: &'static str| h.get_by(move |n| n.author_id() == Some(id)).rect();
    // The id of a text box sits on its edit; the frame is 9 px wider on each side (8 px margin and the 1 px border)
    let frame_right = |id: &'static str| rect(id).right() + 9.0;
    // The text row's frame ends where the card's content ends: the right edge of the personal folder row's last button
    let pattern = frame_right("s-control-saveimagesubfolderpattern");
    let open = rect("s-personal-folder-open").right();
    assert!(
        (pattern - open).abs() <= 1.0,
        "the pattern box ends at {pattern}, the card's content at {open}"
    );
    // The folder row: a 260 px frame, then a 28 px high Browse…
    let folder = rect("s-control-customscreenshotspath");
    let browse = rect("s-control-customscreenshotspath-browse");
    assert_eq!(folder.width() + 18.0, 260.0, "the folder box {folder:?}");
    assert_eq!(browse.height(), 28.0, "the Browse… button {browse:?}");
}

/// Covers: [UI-S-04-15] Main window page (old picture `s-set-01-main-window`, `$TS control-view.tsx` `renderSize`): "Thumbnail size:" is one row — the label column,
/// then the width box, "×", the height box and the small *Reset*, 8 px apart; the boxes are 110 px wide (`width="sm"`), *Reset* is 28 px high.
#[test]
fn the_thumbnail_size_is_one_row_with_two_110_px_boxes_a_times_sign_and_a_small_reset() {
    let h = window("main-window", default_value("ApplicationConfig").unwrap());
    let rect = |id: &'static str| h.get_by(move |n| n.author_id() == Some(id)).rect();
    // The id of a number box sits on its edit; the frame is the edit, the 8 px margin on its left, the 22 px spinner column and the two 1 px borders
    let (width, height, reset) = (
        rect("s-control-thumbnailsize-width"),
        rect("s-control-thumbnailsize-height"),
        rect("s-control-thumbnailsize-reset"),
    );
    // 1. One row: the boxes and the button share a middle line
    assert!(
        (width.center().y - height.center().y).abs() <= 1.0
            && (width.center().y - reset.center().y).abs() <= 1.0,
        "not one row: {width:?} {height:?} {reset:?}"
    );
    // 2. Reset is the small button, the width box starts in the control column of the other rows (x 527 in the 950 px window)
    assert_eq!(reset.height(), 28.0, "{reset:?}");
    let title_location = rect("s-control-thumbnailtitlelocation");
    assert_eq!(
        width.left() - 9.0,
        title_location.left(),
        "{width:?} against {title_location:?}"
    );
    // 3. The two boxes are 110 px wide in all (edit, spinner column and borders), the gap to "×" and from it is 8 px
    let frame = |r: egui::Rect| r.width() + 8.0 + 22.0 + 2.0;
    assert_eq!(frame(width), 110.0, "{width:?}");
    assert_eq!(frame(height), 110.0, "{height:?}");
    // The sign sits between the boxes: 8 px after the first frame and 8 px before the second one
    let times = h.get_by_label("×").rect();
    assert_eq!(
        times.left() - (width.right() + 22.0 + 1.0),
        8.0,
        "{times:?} after {width:?}"
    );
    assert_eq!(
        height.left() - 9.0 - times.right(),
        8.0,
        "{times:?} before {height:?}"
    );
    assert_eq!(
        reset.left() - (height.right() + 22.0 + 1.0),
        8.0,
        "{reset:?} after {height:?}"
    );
}
