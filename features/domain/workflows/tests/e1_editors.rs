//! E1: no row of the task settings window says "This editor is not available yet." (plan E1, gap G10).
//!
//! Spec: `docs/plan/v3/06-parity-map-and-next-steps.md` row E1 ("no 'not available yet' note on any page") and the
//! `$TS` pages it ports (all from commit `6f1119d1`):
//!
//! * a `color` control is a colour picker; one with `alpha` also has an Alpha box, and the stored value is `#AARRGGBB`
//!   (`ui-dom/src/settings/kit/control-view.tsx:111-126`);
//! * a `size` control is a width box and a height box that store `{ Width, Height }` (`control-view.tsx:78-107`);
//! * `toolbar-customization` is a registered task editor (`ui-dom/src/settings/task/editors.tsx:410-413`): a "Customize
//!   toolbar…" button opens the toolbar dialog, OK writes the whole item list to `ImageEditorOptions.ToolbarItems`
//!   (`toolbarToOptions`, `ui-dom/src/editor/toolbar/toolbar-customization.tsx:126-134`), Cancel writes nothing, OK is off
//!   while a hotkey is invalid or duplicated (`toolbar-customization.tsx:100`, `disabled={issues.length > 0}`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_config::task::create_task_settings;
use sx_feature_workflows::WORKFLOWS_EN;
use sx_feature_workflows::task::pages::{Mode, pages};
use sx_feature_workflows::ui::task_render::{TaskDraw, show_task};
use sx_feature_workflows::ui::task_state::{TaskAction, TaskState};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_settings_model::{Card, Control, ControlKind, Page, Support};
use sx_sharex_json::{Value, read_json};
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// The note both settings windows draw for a control whose editor does not exist (`wf-task-editor-pending`).
const NOTE: &str = "This editor is not available yet.";

/// What one probe draws: a page of one control, over the default task settings.
struct Probe {
    page: Vec<Page>,
    config: sx_sharex_json::Value,
    state: TaskState,
    i18n: I18n,
    theme: Theme,
}

/// Whether `control`, drawn alone on a page of the real task window, shows the not-available-yet note.
fn draws_note(control: &Control) -> bool {
    // The control keeps its kind, path and editor; only the rules that could hide or grey it are lifted
    let mut probe_control = control.clone();
    probe_control.visible_when = None;
    probe_control.enabled_when = None;
    probe_control.feature = None;
    probe_control.platforms = &[];
    let mut i18n = I18n::new();
    // The kernel and the workflows catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("workflows", WORKFLOWS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let probe = Probe {
        page: vec![Page {
            id: "probe",
            cards: vec![Card {
                id: "probe",
                controls: vec![probe_control],
            }],
            parent: None,
        }],
        config: create_task_settings().unwrap(),
        state: TaskState {
            selected: "probe".to_owned(),
            ..TaskState::default()
        },
        i18n,
        theme: Theme::new(ThemeMode::Dark, Accent::default_accent()),
    };
    // Draw the real window body over the probe page, then look for the note's text
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 800.0))
        .build_ui_state(
            |ui, probe: &mut Probe| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let features = |_: &str| Support::Yes;
                let lists = |_: &str| Vec::new();
                let draw = TaskDraw {
                    theme: &probe.theme,
                    i18n: &probe.i18n,
                    pages: &probe.page,
                    config: &probe.config,
                    features: &features,
                    platform: "macos",
                    lists: &lists,
                };
                show_task(ui, &draw, &mut probe.state);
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

/// Covers: [S-SET-02][F-UI-19] plan E1 "no 'not available yet' note on any page".
/// Scenario: every control of every page of both modes (default task settings, one workflow) is drawn on its own with
/// its rules lifted; the test fails with the full list of those that still draw the note.
#[test]
fn no_task_setting_draws_the_not_available_yet_note() {
    let mut pending: Vec<String> = Vec::new();
    // Both modes: the default task settings and one workflow (the same controls behind override gates)
    for mode in [Mode::Default, Mode::Workflow] {
        // Every page, every card, every control of the real definitions
        for page in pages(mode) {
            for card in &page.cards {
                for control in &card.controls {
                    // A control that draws the note is listed once, with its place and what it edits
                    let line = format!("{}/{}/{} ({})", page.id, card.id, control.id, describe(control));
                    // The same control shows in both modes; the list names it once
                    if draws_note(control) && !pending.contains(&line) {
                        pending.push(line);
                    }
                }
            }
        }
    }
    assert!(
        pending.is_empty(),
        "{} task setting(s) still draw {NOTE:?}:\n{}",
        pending.len(),
        pending.join("\n")
    );
}

/// What a window test draws: the real task pages on one page, over the default task settings, and what it reported.
struct Win {
    pages: Vec<Page>,
    config: sx_sharex_json::Value,
    state: TaskState,
    i18n: I18n,
    theme: Theme,
    actions: Vec<TaskAction>,
}

/// The real window body on `page`, in default mode, over the default task settings.
fn window(page: &str) -> Harness<'static, Win> {
    let mut i18n = I18n::new();
    // The kernel and the workflows catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("workflows", WORKFLOWS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let win = Win {
        pages: pages(Mode::Default),
        config: create_task_settings().unwrap(),
        state: TaskState {
            selected: page.to_owned(),
            ..TaskState::default()
        },
        i18n,
        theme: Theme::new(ThemeMode::Dark, Accent::default_accent()),
        actions: Vec::new(),
    };
    // Draw the real window body and keep what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 1600.0))
        .build_ui_state(
            |ui, win: &mut Win| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let features = |_: &str| Support::Yes;
                let lists = |_: &str| Vec::new();
                let draw = TaskDraw {
                    theme: &win.theme,
                    i18n: &win.i18n,
                    pages: &win.pages,
                    config: &win.config,
                    features: &features,
                    platform: "macos",
                    lists: &lists,
                };
                let actions = show_task(ui, &draw, &mut win.state);
                win.actions.extend(actions);
            },
            win,
        );
    h.run();
    h
}

/// Clicks the widget with this id and lets the window answer.
fn click(h: &mut Harness<'static, Win>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(3);
}

/// The values reported for the document path `path`, oldest first.
fn sets(h: &Harness<'static, Win>, path: &str) -> Vec<Value> {
    h.state()
        .actions
        .iter()
        .filter_map(|a| match a {
            TaskAction::Set { path: p, value } if p == path => Some(value.clone()),
            TaskAction::Set { .. } | TaskAction::Approved { .. } | TaskAction::Run(_) => None,
        })
        .collect()
}

/// The document path of the toolbar list.
const TOOLBAR_PATH: &str = "ToolsSettings.ImageEditorOptions.ToolbarItems";

/// One toolbar item: id, begins a group, shown, hotkey.
type Row = (&'static str, bool, bool, &'static str);

/// The default toolbar, in order (original `ToolbarCustomizationItemViewModel.ItemDefinitions`, 23 items; a group starts
/// at Select and at Crop).
const DEFAULT_ROWS: [Row; 23] = [
    ("File", false, true, ""),
    ("Select", true, true, "V"),
    ("Rectangle", false, true, "R"),
    ("Ellipse", false, true, "E"),
    ("Line", false, true, "L"),
    ("Arrow", false, true, "A"),
    ("Freehand", false, true, "F"),
    ("Text", false, true, "T"),
    ("SpeechBalloon", false, true, "O"),
    ("Step", false, true, "N"),
    ("Image", false, true, "I"),
    ("Emoji", false, true, "J"),
    ("Cursor", false, true, "K"),
    ("Highlight", false, true, "H"),
    ("SmartEraser", false, true, "W"),
    ("Blur", false, true, "B"),
    ("Pixelate", false, true, "P"),
    ("Magnify", false, true, "M"),
    ("Spotlight", false, true, "S"),
    ("Crop", true, true, "C"),
    ("CutOut", false, true, "U"),
    ("Background", false, true, ""),
    ("ImageEffects", false, true, ""),
];

/// The default toolbar after the user moved Ellipse above Rectangle and hid Arrow.
const EDITED_ROWS: [Row; 23] = [
    ("File", false, true, ""),
    ("Select", true, true, "V"),
    ("Ellipse", false, true, "E"),
    ("Rectangle", false, true, "R"),
    ("Line", false, true, "L"),
    ("Arrow", false, false, "A"),
    ("Freehand", false, true, "F"),
    ("Text", false, true, "T"),
    ("SpeechBalloon", false, true, "O"),
    ("Step", false, true, "N"),
    ("Image", false, true, "I"),
    ("Emoji", false, true, "J"),
    ("Cursor", false, true, "K"),
    ("Highlight", false, true, "H"),
    ("SmartEraser", false, true, "W"),
    ("Blur", false, true, "B"),
    ("Pixelate", false, true, "P"),
    ("Magnify", false, true, "M"),
    ("Spotlight", false, true, "S"),
    ("Crop", true, true, "C"),
    ("CutOut", false, true, "U"),
    ("Background", false, true, ""),
    ("ImageEffects", false, true, ""),
];

/// The settings value of a toolbar: a list of `{ Id, BeginGroup, IsVisible, Hotkey }` objects (`toolbarToOptions`).
fn stored(rows: &[Row]) -> Value {
    // One object per row, in toolbar order, hidden items included
    let items: Vec<serde_json::Value> = rows
        .iter()
        .map(|(id, group, visible, hotkey)| {
            serde_json::json!({ "Id": id, "BeginGroup": group, "IsVisible": visible, "Hotkey": hotkey })
        })
        .collect();
    read_json(&serde_json::Value::Array(items).to_string()).unwrap()
}

/// Opens the toolbar dialog from the Image editor page and makes the two edits of `EDITED_ROWS`.
fn customise(h: &mut Harness<'static, Win>) {
    click(h, &make_id(&["control", "t-toolbarItems"]));
    click(h, "tbc-up-Ellipse");
    click(h, "tbc-visible-Arrow");
}

/// Covers: [S-SET-02][S-SET-02d][F-UI-19] Image editor page, "Customize toolbar…" and OK.
/// Spec: OK writes every item in toolbar order, hidden ones too, as `{ Id, BeginGroup, IsVisible, Hotkey }` under
/// `ToolsSettings.ImageEditorOptions.ToolbarItems` (`toolbarToOptions`); the dialog closes.
#[test]
fn ok_in_the_toolbar_dialog_writes_the_whole_item_list() {
    let mut h = window("t-tools-image-editor");
    customise(&mut h);
    click(&mut h, "tbc-save");
    assert_eq!(sets(&h, TOOLBAR_PATH), [stored(&EDITED_ROWS)]);
    // The dialog is closed after OK
    assert!(h.query_by(|n| n.author_id() == Some("tbc-save")).is_none());
}

/// Covers: [S-SET-02][S-SET-02d][F-UI-19] Cancel leaves the stored toolbar alone.
/// Spec: the dialog edits a draft; Cancel drops it (`toolbar-customization.tsx:99`).
#[test]
fn cancel_in_the_toolbar_dialog_writes_nothing() {
    let mut h = window("t-tools-image-editor");
    customise(&mut h);
    click(&mut h, "tbc-cancel");
    assert_eq!(sets(&h, TOOLBAR_PATH), Vec::<Value>::new());
    // The dialog is closed after Cancel
    assert!(h.query_by(|n| n.author_id() == Some("tbc-save")).is_none());
}

/// Covers: [S-SET-02][S-SET-02d][F-UI-19] failure path: a duplicated hotkey blocks OK.
/// Spec: Ellipse is given R, which Rectangle already uses, so the dialog shows its error and OK is off
/// (`toolbar-customization.tsx:100`); pressing it writes nothing.
#[test]
fn a_duplicate_hotkey_blocks_ok_in_the_toolbar_dialog() {
    let mut h = window("t-tools-image-editor");
    click(&mut h, &make_id(&["control", "t-toolbarItems"]));
    // The hotkey box records the next key press while it has the focus
    h.get_by(|n| n.author_id() == Some("tbc-hotkey-Ellipse")).focus();
    h.run_steps(2);
    h.key_press(egui::Key::R);
    h.run_steps(3);
    let ok = h.get_by(|n| n.author_id() == Some("tbc-save"));
    assert!(ok.accesskit_node().is_disabled());
    click(&mut h, "tbc-save");
    assert_eq!(sets(&h, TOOLBAR_PATH), Vec::<Value>::new());
}

/// Covers: [S-SET-02][S-SET-02d][F-UI-19] boundary: Reset toolbar to default, then OK, writes the 23 default items.
/// Spec: Reset puts the default toolbar in the draft (`toolbar-customization.tsx:95` `setDraft(createDefaultToolbar())`) and
/// OK stores that whole list, not an empty list and not the edited one.
#[test]
fn reset_then_ok_writes_the_default_toolbar() {
    let mut h = window("t-tools-image-editor");
    // Edit the draft, then throw the edits away with Reset
    customise(&mut h);
    click(&mut h, "tbc-reset");
    click(&mut h, "tbc-save");
    assert_eq!(sets(&h, TOOLBAR_PATH), [stored(&DEFAULT_ROWS)]);
}
