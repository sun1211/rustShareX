//! The toolbar editor of the task settings window (S-SET-02d): a "Customize toolbar…" button that opens the image
//! editor's customisation dialog on a draft of the stored toolbar.
//!
//! Original: `ToolbarCustomization`. Ported from: `$TS packages/ui-dom/src/settings/task/editors.tsx`
//! (`ToolbarCustomizationEditor`) and `packages/ui-dom/src/editor/toolbar/toolbar-customization.tsx`. The draft is the
//! editor core's `Draft` and the dialog is the kit's, shared with the image editor; OK writes the whole item list.

use super::task_editors::{close_overlay, finish_with, row_action};
use super::task_render::{TaskDraw, control_id};
use super::task_state::{Overlay, TaskAction, TaskState};
use egui::Ui;
use sx_editor_core::{Draft, DraftRow, KeyEvent, ToolbarItemOptions, create_toolbar_from_options};
use sx_settings_model::Control;
use sx_sharex_json::{Object, Value};
use sx_ui_kit::widgets::{
    ButtonVariant, ToolbarDialogAction, ToolbarDialogSpec, ToolbarLabels, ToolbarRow, button, toolbar_dialog,
};

/// The stored items as options; `None` when the setting holds no list (the default toolbar then).
fn options_of(stored: Option<&Value>) -> Option<Vec<ToolbarItemOptions>> {
    let items = stored?.as_array()?;
    Some(items.iter().map(option_of).collect())
}

/// One stored item: a missing or mistyped member takes the settings model's default.
fn option_of(item: &Value) -> ToolbarItemOptions {
    let member = |key: &str| item.as_object().and_then(|o| o.get(key));
    ToolbarItemOptions {
        id: member("Id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        begin_group: member("BeginGroup").and_then(Value::as_bool),
        is_visible: member("IsVisible").and_then(Value::as_bool).unwrap_or(true),
        hotkey: member("Hotkey")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    }
}

/// The settings value of a toolbar: every item in toolbar order, hidden ones too, as `{ Id, BeginGroup, IsVisible,
/// Hotkey }` (`toolbarToOptions`); `BeginGroup` is always present.
fn items_value(options: &[ToolbarItemOptions]) -> Value {
    let items: Vec<Value> = options
        .iter()
        .map(|item| {
            let mut object = Object::new();
            // The members in the order the settings writer keeps them (sorted by name)
            object.insert("BeginGroup", Value::from(item.begin_group.unwrap_or(false)));
            object.insert("Hotkey", Value::from(item.hotkey.as_str()));
            object.insert("Id", Value::from(item.id.as_str()));
            object.insert("IsVisible", Value::from(item.is_visible));
            Value::Object(object)
        })
        .collect();
    Value::from(items)
}

/// The overlay of a dialog on a draft of the toolbar the control stores.
fn toolbar_overlay(draw: &TaskDraw<'_>, control: &Control) -> Overlay {
    let stored = options_of(draw.stored(control));
    Overlay::Toolbar {
        path: control.path.unwrap_or_default().to_owned(),
        draft: Draft::new(create_toolbar_from_options(stored.as_deref())),
    }
}

/// The toolbar row: the Customize button.
pub fn render_toolbar_row(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
    enabled: bool,
) -> Option<TaskAction> {
    let pressed = button(
        ui,
        draw.theme,
        &control_id(control),
        &draw.i18n.tr("wf-task-customize-toolbar"),
        ButtonVariant::Default,
        false,
        enabled,
    );
    // Customize edits a copy; OK writes it back
    if pressed.clicked() {
        state.overlay = Some(toolbar_overlay(draw, control));
    }
    None
}

/// The kit's row of a draft row.
fn row_of(row: &DraftRow) -> ToolbarRow<'_> {
    ToolbarRow {
        id: &row.id,
        name: &row.name,
        icon: row.icon,
        hotkey: &row.hotkey,
        hotkey_editable: row.hotkey_editable,
        visible: row.visible,
        visible_editable: row.visible_editable,
        group: row.group,
        can_up: row.can_up,
        can_down: row.can_down,
    }
}

/// S-SET-02d: the customisation dialog on a draft.
pub fn render_toolbar_overlay(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    (path, draft): (String, Draft),
) -> Vec<TaskAction> {
    // The words are the image editor's, translated where its catalog is loaded
    let labels = ToolbarLabels::resolve(&|key, default| draw.i18n.tr_or(key, default));
    let name = |id: &str| draw.i18n.tr_or(&format!("editor-tool-{id}"), id);
    let rows = draft.rows(&name);
    let error = draft.error_with(&name, (&labels.invalid, &labels.duplicate));
    let shown: Vec<ToolbarRow<'_>> = rows.iter().map(row_of).collect();
    let spec = ToolbarDialogSpec {
        rows: &shown,
        error: error.as_deref(),
        can_save: draft.can_save(),
        labels: &labels,
    };
    let actions = toolbar_dialog(ui.ctx(), draw.theme, &spec);
    // macOS records ⌘ as Ctrl, as the image editor does
    let mac = draw.platform == "macos";
    apply_toolbar(state, (path, draft), actions, mac)
}

/// One thing the user did in the dialog, applied to the draft: `Some(true)` closes with OK, `Some(false)` with Cancel.
fn edit_draft(draft: &mut Draft, action: ToolbarDialogAction, mac: bool) -> Option<bool> {
    // Edits change the draft; OK and Cancel close the dialog
    match action {
        ToolbarDialogAction::Visible(id) => draft.toggle_visible(&id),
        ToolbarDialogAction::Group(id) => draft.toggle_group(&id),
        ToolbarDialogAction::Move(index, delta) => draft.move_item(index, delta),
        ToolbarDialogAction::Key {
            id,
            code,
            ctrl,
            shift,
            alt,
            meta,
        } => {
            let event = KeyEvent {
                code: &code,
                ctrl,
                shift,
                alt,
                meta,
            };
            draft.record_hotkey(&id, &event, mac);
        }
        ToolbarDialogAction::Reset => draft.reset(),
        // OK counts only for a clean draft (its button is off otherwise)
        ToolbarDialogAction::Save => return draft.can_save().then_some(true),
        ToolbarDialogAction::Cancel => return Some(false),
    }
    None
}

/// Applies the dialog's actions to the draft; OK writes the list, Cancel writes nothing, anything else keeps the dialog open.
fn apply_toolbar(
    state: &mut TaskState,
    (path, mut draft): (String, Draft),
    actions: Vec<ToolbarDialogAction>,
    mac: bool,
) -> Vec<TaskAction> {
    // The first OK or Cancel ends the dialog; the edits before it count
    let closing = actions
        .into_iter()
        .find_map(|action| edit_draft(&mut draft, action, mac));
    // Save writes the whole list, Cancel drops the draft, an edit keeps the dialog on the new draft
    match closing {
        Some(true) => finish_with(state, row_action(&path, items_value(&draft.save()))),
        Some(false) => close_overlay(state),
        None => {
            state.overlay = Some(Overlay::Toolbar { path, draft });
            Vec::new()
        }
    }
}
