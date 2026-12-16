//! The task settings window (S-SET-02, 02a, 02b, 02c), ported from `$TS packages/ui-dom/test/task-settings.test.tsx`. Every
//! test names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_config::task::create_task_settings;
use sx_feature_workflows::WORKFLOWS_EN;
use sx_feature_workflows::task::edit::read_doc;
use sx_feature_workflows::task::pages::{Mode, pages};
use sx_feature_workflows::ui::task_render::{TaskDraw, show_task};
use sx_feature_workflows::ui::task_state::{TaskAction, TaskState};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_settings_model::{Page, Support};
use sx_sharex_json::Value;
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// What a window test draws and what it reported.
struct Rig {
    pages: Vec<Page>,
    config: Value,
    state: TaskState,
    i18n: I18n,
    theme: Theme,
    actions: Vec<TaskAction>,
}

/// A rig on a page of a mode.
fn rig(mode: Mode, page: &str) -> Rig {
    let mut i18n = I18n::new();
    // The kernel and the workflows catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("workflows", WORKFLOWS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    Rig {
        pages: pages(mode),
        config: create_task_settings().unwrap(),
        state: TaskState {
            selected: page.to_owned(),
            ..TaskState::default()
        },
        i18n,
        theme: Theme::new(ThemeMode::Dark, Accent::default_accent()),
        actions: Vec::new(),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, draw the window over the rig, keep what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 800.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let features = |_: &str| Support::Yes;
                let lists = |_: &str| Vec::new();
                let draw = TaskDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    pages: &rig.pages,
                    config: &rig.config,
                    features: &features,
                    platform: "macos",
                    lists: &lists,
                };
                let actions = show_task(ui, &draw, &mut rig.state);
                rig.actions.extend(actions);
            },
            rig,
        );
    h.run();
    h
}

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

fn disabled(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

/// Types into a text field.
fn type_into(h: &mut Harness<'static, Rig>, id: &str, text: &str) {
    let node = h.get_by(|n| n.author_id() == Some(id));
    node.focus();
    node.type_text(text);
    h.run();
}

fn exists(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// The `Set` actions reported for a path.
fn sets(h: &Harness<'static, Rig>, path: &str) -> Vec<Value> {
    h.state()
        .actions
        .iter()
        .filter_map(|a| match a {
            TaskAction::Set { path: p, value } if p == path => Some(value.clone()),
            TaskAction::Set { .. } | TaskAction::Approved { .. } | TaskAction::Run(_) => None,
        })
        .collect()
}

/// Ported: "a default page edits through its controls (check box writes the flag at its document path)"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn a_check_box_writes_the_flag_at_its_document_path() {
    let mut h = harness(rig(Mode::Default, "t-general-notifications"));
    click(&mut h, &make_id(&["control", "t-playSoundAfterCapture"]));
    // The default is on, so the click turns it off
    assert_eq!(
        sets(&h, "GeneralSettings.PlaySoundAfterCapture"),
        [Value::from(false)]
    );
}

/// Covers: [UI-F-7-01][S-SET-02] a click on a group row of the page tree opens the group's own page, not its first child
/// (`$TS` `settings-shell.tsx`: the task window passes no `redirects`; the old pictures `s-set-02-general/-upload/-tools` show the group pages)
#[test]
fn a_group_row_opens_the_group_page() {
    // The five groups of the old task window
    for group in ["t-general", "t-image", "t-capture", "t-upload", "t-tools"] {
        let mut h = harness(rig(Mode::Workflow, "t-task"));
        click(&mut h, group);
        assert_eq!(h.state().state.selected, group, "{group}");
    }
}

/// Covers: [UI-F-7-02][S-SET-02] the Tools page: the override card above the Screen color picker card with its four controls
/// (ids and titles from `$TS` `task-pages.ts:340-344`)
#[test]
fn the_tools_page_has_the_override_card_and_the_screen_color_picker_card() {
    let h = harness(rig(Mode::Workflow, "t-tools"));
    // The override card and the four controls of the colour picker
    for id in [
        "t-override-tools",
        "t-colorFormat",
        "t-colorFormatCtrl",
        "t-colorInfoText",
        "t-colorShowMagnifier",
    ] {
        assert!(exists(&h, &make_id(&["control", id])), "{id}");
    }
    // The card titles, and the labels of the controls
    for text in [
        "Override tools settings",
        "Screen color picker",
        "Format:",
        "Format (Ctrl + click):",
        "Info text:",
        "Show magnifier",
    ] {
        assert!(h.query_all_by_label(text).count() > 0, "{text}");
    }
}

/// Covers: [UI-F-7-03][S-SET-02] the General page: the override card and the Upload result card with its Destinations… button
/// (`$TS` `task-pages.ts:119`)
#[test]
fn the_general_page_has_the_override_card_and_the_upload_result_card() {
    let h = harness(rig(Mode::Workflow, "t-general"));
    // The ids of the two controls
    for id in ["t-override-general", "t-generalDestinations"] {
        assert!(exists(&h, &make_id(&["control", id])), "{id}");
    }
    // The card titles and the button label
    for text in ["Override general settings", "Upload result", "Destinations…"] {
        assert!(h.query_all_by_label(text).count() > 0, "{text}");
    }
}

/// Covers: [UI-F-7-04][S-SET-02] the Upload page: the override card and the hint that the other settings are on the pages below
#[test]
fn the_upload_page_has_the_override_card_and_its_hint() {
    let h = harness(rig(Mode::Workflow, "t-upload"));
    assert!(exists(&h, &make_id(&["control", "t-override-upload"])));
    // The override card and the hint under the Upload heading
    for text in [
        "Override upload settings",
        "Naming, clipboard upload and filters are on the pages below.",
    ] {
        assert!(h.query_all_by_label(text).count() > 0, "{text}");
    }
}

/// Ported: "a workflow greys a section until its override card is switched on"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn a_workflow_greys_a_section_until_it_is_overridden() {
    let mut h = harness(rig(Mode::Workflow, "t-general-notifications"));
    let sound = make_id(&["control", "t-playSoundAfterCapture"]);
    assert!(disabled(&h, &sound));
    // The override card sits on the parent page and sets the flag the other way round
    h.state_mut().state.selected = "t-general".to_owned();
    h.run();
    click(&mut h, &make_id(&["control", "t-override-general"]));
    assert_eq!(sets(&h, "UseDefaultGeneralSettings"), [Value::from(false)]);
}

/// Ported: "S-SET-02a: Add opens the action editor; an empty name or path shows its error; Save adds the entry"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02a]
#[test]
fn the_action_editor_validates_and_adds_an_entry() {
    let mut h = harness(rig(Mode::Default, "t-actions"));
    click(&mut h, &make_id(&["program", "add"]));
    let save = make_id(&["s-set-02a", "save"]);
    // Saving an empty entry shows the name error and keeps the dialog
    click(&mut h, &save);
    h.get_by_label("Name can't be empty.");
    // With a name the path error follows
    type_into(&mut h, &make_id(&["program", "name"]), "Resize");
    click(&mut h, &save);
    h.get_by_label("File path can't be empty.");
    type_into(&mut h, &make_id(&["program", "path"]), "/usr/bin/convert");
    click(&mut h, &save);
    // The dialog closed and the list was reported with the new entry
    assert!(!exists(&h, &save));
    let lists = sets(&h, "ExternalPrograms");
    let entry = lists[0].as_array().unwrap().last().unwrap().clone();
    assert_eq!(read_doc(&entry, "Name").and_then(Value::as_str), Some("Resize"));
    assert_eq!(
        read_doc(&entry, "Path").and_then(Value::as_str),
        Some("/usr/bin/convert")
    );
}

/// Ported: "S-SET-02a: Cancel drops the draft"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02a]
#[test]
fn cancelling_the_action_editor_reports_nothing() {
    let mut h = harness(rig(Mode::Default, "t-actions"));
    // Open the editor and type a name
    click(&mut h, &make_id(&["program", "add"]));
    type_into(&mut h, &make_id(&["program", "name"]), "Resize");
    // Cancel closes it without a write
    click(&mut h, &make_id(&["s-set-02a", "cancel"]));
    assert!(sets(&h, "ExternalPrograms").is_empty());
    // The dialog is gone
    assert!(!exists(&h, &make_id(&["s-set-02a", "save"])));
}

/// Ported: "S-SET-02c: Configure opens the buttons overlay on a copy; Cancel keeps the setting, Save writes it back"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02c]
#[test]
fn the_notification_buttons_overlay_edits_a_copy() {
    let mut h = harness(rig(Mode::Default, "t-general-notifications"));
    let configure = make_id(&["toast", "buttons", "configure"]);
    // Cancel reports nothing
    click(&mut h, &configure);
    click(&mut h, &make_id(&["s-set-02c", "cancel"]));
    assert!(sets(&h, "GeneralSettings.ToastWindowButtons").is_empty());
    // Save writes the (unchanged) list back
    click(&mut h, &configure);
    click(&mut h, &make_id(&["s-set-02c", "save"]));
    assert_eq!(sets(&h, "GeneralSettings.ToastWindowButtons").len(), 1);
}

/// Ported: "FS-13-07: a watch folder is added through the overlay and listed"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02b]
#[test]
fn a_watch_folder_is_added_through_the_overlay() {
    let mut h = harness(rig(Mode::Default, "t-watch-folders"));
    click(&mut h, &make_id(&["watch", "add"]));
    type_into(&mut h, &make_id(&["watch", "folder"]), "/home/me/shots");
    click(&mut h, &make_id(&["s-set-02b", "save"]));
    let lists = sets(&h, "WatchFolderList");
    let entry = lists[0].as_array().unwrap().last().unwrap().clone();
    assert_eq!(
        read_doc(&entry, "FolderPath").and_then(Value::as_str),
        Some("/home/me/shots")
    );
    // The new entry starts with the original's defaults
    assert_eq!(read_doc(&entry, "Filter").and_then(Value::as_str), Some("*.*"));
}
