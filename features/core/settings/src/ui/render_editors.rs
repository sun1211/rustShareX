//! Draws the editors that are more than one box: thumbnail size, folder previews, clipboard formats and integrations.
//!
//! Original: `ApplicationSettingsWindow` tabs. Ported from: `$TS packages/ui-dom/src/settings/`. Every `if` and
//! `match` arm below is one `render_*` call; the state rules are in `editors`.

use super::editors::{
    DEFAULT_THUMBNAIL, Form, IntegrationRow, VARIABLES, formats, size_json, state_note, store_page,
    thumbnail_size, with_height, with_width,
};
use super::events::{Action, FormatAction};
use super::model::{Control, read_path};
use super::render::Draw;
use egui::{RichText, Ui};
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::panels::PagePanel;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ListRow, NumberFieldSpec, TextFieldSpec, TextKind, ToggleKind, button,
    button_ex, form_row, hint_label, inset_list_box, measure_button_ex, number_field, text_field,
    text_field_mono, toggle,
};

/// What the editors read beyond the configuration.
pub struct EditorsView<'a> {
    /// The personal folder in use (empty when unknown).
    pub personal: &'a str,
    /// The integration rows, when the host lists them.
    pub integrations: &'a [IntegrationRow],
    /// The last refusal of the OS (empty when none).
    pub integration_error: &'a str,
    /// The clipboard formats editor state.
    pub formats: &'a super::editors::FormatsEditor,
    /// The permissions checklist the host supplies; without it the page shows a note.
    pub checklist: Option<ChecklistHook<'a>>,
}

/// The panel that draws the checklist page and the view it reads.
#[derive(Clone, Copy)]
pub struct ChecklistHook<'a> {
    /// The panel of the permissions feature.
    pub panel: &'a dyn PagePanel,
    /// The store the panel reads.
    pub view: &'a ReadView,
}

/// A button with a stable id.
fn render_button(ui: &mut Ui, draw: &Draw<'_>, id: &str, label: &str, active: bool, enabled: bool) -> bool {
    button(ui, draw.theme, id, label, ButtonVariant::Default, active, enabled).clicked()
}

/// A number box; returns the new value when it changed.
fn render_side(ui: &mut Ui, draw: &Draw<'_>, id: &str, label_key: &str, value: i64) -> Option<i64> {
    // Show the label, then the number box, and return a changed value
    let mut edited = value as f64;
    let label = draw.i18n.tr(label_key);
    let spec = NumberFieldSpec {
        id,
        label: &label,
        min: 1.0,
        max: 10000.0,
        step: 1.0,
        enabled: true,
        width: 110.0,
        suffix: None,
    };
    number_field(ui, draw.theme, &spec, &mut edited);
    let edited = edited.clamp(1.0, 10000.0) as i64;
    (edited != value).then_some(edited)
}

/// The thumbnail size, one row (`renderSize`): the label column, then the width box, "×", the height box and the small *Reset*, 8 px apart
/// (`.ctl` is a flex row with `gap: 8px`).
pub fn render_size(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Option<Action> {
    let (width, height) = thumbnail_size(draw.config);
    let path = control.path.map(super::model::document_path)?;
    let set = |value: serde_json::Value| Action::Set {
        path: path.clone(),
        value,
    };
    let label = draw.i18n.tr(&control.label_key());
    let reset_label = draw.i18n.tr("set-size-reset");
    let reset_id = a11y::make_id(&["control", control.id, "reset"]);
    form_row(ui, draw.theme, &label, |ui| {
        // The boxes, the sign and the button are 8 px apart
        ui.spacing_mut().item_spacing.x = 8.0;
        // 1. The width box, the sign, the height box and the small Reset, left to right
        let new_width = render_side(
            ui,
            draw,
            &a11y::make_id(&["control", control.id, "width"]),
            "set-size-width",
            width,
        );
        ui.label("×");
        let new_height = render_side(
            ui,
            draw,
            &a11y::make_id(&["control", control.id, "height"]),
            "set-size-height",
            height,
        );
        let reset = button_ex(ui, draw.theme, &small_button(&reset_id, &reset_label)).clicked();
        // Reset wins over an edit of the same frame
        reset
            .then(|| set(size_json(DEFAULT_THUMBNAIL.0, DEFAULT_THUMBNAIL.1)))
            .or_else(|| new_width.map(|w| set(with_width(draw.config, w))))
            .or_else(|| new_height.map(|h| set(with_height(draw.config, h))))
    })
    .inner
}

/// The "Preview: <path>" line under a folder row (`.small.faint.mono`: 12 px monospace in the tertiary colour, a 16 px line), addressable by
/// its id.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>, id: &str, path: &str) {
    let text = draw.i18n.tr_args(
        "set-paths-preview",
        &[("path", MessageArg::Text(path.to_owned()))],
        None,
    );
    let shown = ui.label(
        RichText::new(&text)
            .monospace()
            .size(12.0)
            .color(draw.theme.palette().text_tertiary)
            .line_height(Some(16.0)),
    );
    // The id lets tests and assistive tech find the preview
    a11y::annotate(ui.ctx(), &shown, id);
    a11y::set_label(ui.ctx(), &shown, &text);
}

/// A small button (`.btn.sm`, 28 px high) with a stable id and its spec's label; the spec is also what the row measures.
fn small_button<'a>(id: &'a str, label: &'a str) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    }
}

/// A folder row: the mono path box (the room the two buttons leave) and the small *Browse…* and *Open…* buttons after it, 8 px apart
/// (`.h.g8`). Returns what a button asked for. The box shows the folder and cannot be typed into: *Browse…* does the choosing.
fn render_folder_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, label, path): (&str, &str, &str),
    (browse_id, open_id): (&str, &str),
) -> (bool, bool) {
    let (browse_label, open_label) = (draw.i18n.tr("set-browse"), draw.i18n.tr("set-open"));
    let (browse, open) = (
        small_button(browse_id, &browse_label),
        small_button(open_id, &open_label),
    );
    let gap = 8.0;
    // The box takes what the buttons and the two gaps leave of the row
    let room =
        ui.available_width() - measure_button_ex(ui, &browse) - measure_button_ex(ui, &open) - 2.0 * gap;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let spec = TextFieldSpec {
            id,
            label,
            hint: &draw.i18n.tr("set-paths-default"),
            kind: TextKind::Single,
            invalid: false,
            enabled: false,
            width: room,
        };
        text_field_mono(ui, draw.theme, &spec, &mut path.to_owned());
        let browse = button_ex(ui, draw.theme, &browse).clicked();
        (browse, button_ex(ui, draw.theme, &open).clicked())
    })
    .inner
}

/// The personal folder in use: its box with *Browse…* (the existing personal folder dialog does the picking) and *Open…* (the file manager),
/// and the preview of the folder it resolves to.
pub fn render_personal_folder(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Option<Action> {
    let personal = draw.editors.personal;
    let label = draw.i18n.tr(&control.label_key());
    // The editor is a column with 8 px between its lines (`.v.g8`); the card's own spacing comes back after it
    let (browse, open) = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let pressed = render_folder_row(
                ui,
                draw,
                ("s-personal-folder-path", &label, personal),
                ("s-personal-folder-browse", "s-personal-folder-open"),
            );
            render_preview(ui, draw, "s-personal-folder-preview", personal);
            pressed
        })
        .inner;
    // A press of either button is what the row reports
    browse
        .then_some(Action::Run("change-personal-folder"))
        .or_else(|| open.then(|| Action::OpenPath(personal.to_owned())))
}

/// The Browse… button of a folder row: a press asks the window for a folder to store under the row's path.
pub fn render_browse(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (control, draft): (&Control, egui::Id),
    enabled: bool,
) -> Option<Action> {
    let id = a11y::make_id(&["control", control.id, "browse"]);
    let label = draw.i18n.tr("set-browse");
    // The old button is the small one (`<Button size="sm">`), off with the row
    let browse = ButtonSpec {
        enabled,
        ..small_button(&id, &label)
    };
    let pressed = button_ex(ui, draw.theme, &browse).clicked();
    // A press files the request for a folder
    pressed.then(|| browse_request(ui, (control, draft))).flatten()
}

/// The request a Browse… press files: the row forgets the text typed before, so it shows the picked folder, and asks
/// for a folder to store at the row's path.
fn browse_request(ui: &Ui, (control, draft): (&Control, egui::Id)) -> Option<Action> {
    ui.data_mut(|d| d.remove_temp::<String>(draft));
    control.path.map(|path| Action::Browse {
        path: super::model::document_path(path),
    })
}

/// The screenshots folder in use: the preview of the custom path, or of the default under the personal folder, and *Open…*.
pub fn render_screenshots_folder(ui: &mut Ui, draw: &Draw<'_>, _control: &Control) -> Option<Action> {
    // Read the custom path and its switch from the settings
    let custom = read_path(draw.config, "customScreenshotsPath")
        .and_then(sx_sharex_json::Value::as_str)
        .unwrap_or_default();
    let used = read_path(draw.config, "useCustomScreenshotsPath").and_then(sx_sharex_json::Value::as_bool)
        == Some(true);
    let text = screenshots_preview(used, custom, draw.editors.personal);
    let label = draw.i18n.tr("set-open");
    let open = small_button("s-screenshots-folder-open", &label);
    // The editor is a column with 8 px between its lines (`.v.g8`); the card's own spacing comes back after it
    let pressed = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            // The preview shows the folder screenshots go to
            render_preview(ui, draw, "s-screenshots-folder-preview", &text);
            button_ex(ui, draw.theme, &open).clicked()
        })
        .inner;
    // *Open…* runs the screenshots-folder job
    pressed.then_some(Action::Run("open-screenshots-folder"))
}

/// The folder screenshots go to, as text.
pub fn screenshots_preview(use_custom: bool, custom: &str, personal: &str) -> String {
    // A switched-on, non-empty custom path wins over the default folder
    if use_custom && !custom.is_empty() {
        return custom.to_owned();
    }
    format!("{personal}/Screenshots")
}

/// One text box of the format form; returns the new text when it changed.
fn render_form_text(ui: &mut Ui, draw: &Draw<'_>, id: &str, label_key: &str, value: &str) -> Option<String> {
    // Edit a copy of the text and report only a change
    let mut text = value.to_owned();
    let label = draw.i18n.tr(label_key);
    let spec = TextFieldSpec {
        id,
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 360.0,
    };
    text_field(ui, draw.theme, &spec, &mut text);
    (text != value).then_some(text)
}

/// The add/edit form with the variable buttons, Save and Cancel.
fn render_format_form(ui: &mut Ui, draw: &Draw<'_>, form: &Form) -> Vec<Action> {
    // The description and format boxes report changes as actions
    let mut actions = Vec::new();
    let description = render_form_text(
        ui,
        draw,
        "s-format-description",
        "set-fmt-description",
        &form.value.description,
    );
    actions.extend(description.map(|t| Action::Format(FormatAction::Description(t))));
    let format = render_form_text(ui, draw, "s-format-text", "set-fmt-format", &form.value.format);
    actions.extend(format.map(|t| Action::Format(FormatAction::Text(t))));
    // One button per variable inserts it
    ui.horizontal_wrapped(|ui| {
        // One button per variable
        for variable in VARIABLES {
            let id = a11y::make_id(&["variable", variable.trim_start_matches('$')]);
            actions.extend(
                render_button(ui, draw, &id, variable, false, true)
                    .then_some(Action::Format(FormatAction::Insert(variable))),
            );
        }
    });
    let save = render_button(
        ui,
        draw,
        "s-format-save",
        &draw.i18n.tr("set-fmt-save"),
        true,
        true,
    );
    actions.extend(save.then_some(Action::Format(FormatAction::Save)));
    let cancel = render_button(
        ui,
        draw,
        "s-format-cancel",
        &draw.i18n.tr("set-fmt-cancel"),
        false,
        true,
    );
    actions.extend(cancel.then_some(Action::Format(FormatAction::Cancel)));
    actions
}

/// A `.hint` line (`$TS kit.css`: 12 px text in the tertiary colour on a 16 px line): a note, the hint under a control.
pub fn render_hint_line(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    hint_label(ui, draw.theme, text);
}

/// One small-icon button of the formats editor (`<Button><Icon/>label</Button>`, 34 px high); returns whether it was pressed.
fn render_format_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, label, icon): (&str, &str, Icon),
    enabled: bool,
) -> bool {
    let spec = ButtonSpec {
        id,
        label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_MD,
    };
    button_ex(ui, draw.theme, &spec).clicked()
}

/// The formats editor (`ClipboardFormatsEditor`): its hint, an inset list box with a row per format (the description, the format under it) and the
/// buttons *+ Add…*, *Edit…* and *Remove*, 8 px apart (`.v`).
fn render_format_list(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let editor = draw.editors.formats;
    let list = formats(draw.config);
    // The stable id of each row
    let ids: Vec<String> = (0..list.len())
        .map(|row| a11y::make_id(&["format", "row", &row.to_string()]))
        .collect();
    let rows: Vec<ListRow<'_>> = list
        .iter()
        .zip(&ids)
        .map(|(format, id)| ListRow {
            id,
            label: &format.description,
            icon: None,
            rule: false,
            detail: Some(&format.format),
        })
        .collect();
    let has_selection = editor.can_edit_or_remove(draw.config);
    let (add, edit, remove) = (
        draw.i18n.tr("set-fmt-add"),
        draw.i18n.tr("set-fmt-edit"),
        draw.i18n.tr("set-fmt-remove"),
    );
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let mut actions = Vec::new();
        // 1. The hint, then the list box; a click on a row selects it
        render_hint_line(ui, draw, &draw.i18n.tr("set-c-clipboardHint"));
        let picked = inset_list_box(
            ui,
            draw.theme,
            ("s-format-list", &draw.i18n.tr("set-page-clipboard-formats")),
            &rows,
            editor.selected,
        );
        actions.extend(picked.map(|row| Action::Format(FormatAction::Select(row))));
        // 2. The buttons: Edit and Remove need a selected row
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let pressed = [
                ("s-format-add", &add, Icon::Plus, true, FormatAction::Add),
                (
                    "s-format-edit",
                    &edit,
                    Icon::Pencil,
                    has_selection,
                    FormatAction::Edit,
                ),
                (
                    "s-format-remove",
                    &remove,
                    Icon::Trash2,
                    has_selection,
                    FormatAction::Remove,
                ),
            ];
            // A press of a button is the action of its row
            for (id, label, icon, enabled, action) in pressed {
                actions.extend(
                    render_format_button(ui, draw, (id, label, icon), enabled)
                        .then_some(Action::Format(action)),
                );
            }
        });
        actions
    })
    .inner
}

/// The clipboard formats: the list, or the form while one is open.
pub fn render_clipboard_formats(ui: &mut Ui, draw: &Draw<'_>, _control: &Control) -> Vec<Action> {
    // The form replaces the list while it is open
    match &draw.editors.formats.form {
        Some(form) => render_format_form(ui, draw, form),
        None => render_format_list(ui, draw),
    }
}

/// The store button of a browser row: off until the integration is on; a press asks the host to open the store page.
fn render_store_button(ui: &mut Ui, draw: &Draw<'_>, row: &IntegrationRow) -> Option<Action> {
    // Only the browser rows have a store page
    let (url, label_key) = store_page(&row.id)?;
    let label = draw.i18n.tr(label_key);
    let spec = ButtonSpec {
        id: &a11y::make_id(&["integration", &row.id, "store"]),
        label: &label,
        icon: Some(Icon::Puzzle),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: row.on,
        height: H_MD,
    };
    // A press reports the page to open
    button_ex(ui, draw.theme, &spec)
        .clicked()
        .then_some(Action::OpenUrl(url))
}

/// One integration row: its switch and, for a locked state, why, then the store button; the lines are 4 px apart (`.v.g4`).
fn render_integration_row(ui: &mut Ui, draw: &Draw<'_>, row: &IntegrationRow) -> Option<Action> {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let mut on = row.on;
        let id = a11y::make_id(&["integration", &row.id, "toggle"]);
        let label = draw.i18n.tr(&format!("set-int-{}", row.id));
        toggle(
            ui,
            draw.theme,
            &id,
            &label,
            &mut on,
            ToggleKind::Checkbox,
            row.toggleable,
        );
        let note = state_note(row.state).map(|key| draw.i18n.tr(key));
        // A locked row says why
        if let Some(text) = note {
            ui.weak(text);
        }
        let switched = (on != row.on).then(|| Action::Integration {
            id: row.id.clone(),
            on,
        });
        // The store button follows the switch; a press of the button wins over nothing else in the frame
        render_store_button(ui, draw, row).or(switched)
    })
    .inner
}

/// The integrations list and the last refusal; the rows are 8 px apart (`.v`).
pub fn render_integrations(ui: &mut Ui, draw: &Draw<'_>, _control: &Control) -> Vec<Action> {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let mut actions = Vec::new();
        // One toggle per integration the host reports
        for row in draw.editors.integrations {
            actions.extend(render_integration_row(ui, draw, row));
        }
        // The OS's reason for the last refusal
        if !draw.editors.integration_error.is_empty() {
            ui.colored_label(draw.theme.palette().error, draw.editors.integration_error);
        }
        actions
    })
    .inner
}

/// The panel's intro and rows (its heading action is drawn into the card's heading).
fn render_checklist_panel(ui: &mut Ui, draw: &Draw<'_>, hook: &ChecklistHook<'_>) -> Vec<Action> {
    hook.panel
        .show(ui, draw.theme, draw.i18n, hook.view)
        .into_iter()
        .map(Action::Panel)
        .collect()
}

/// The note shown where no checklist panel was supplied.
fn render_checklist_note(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Vec<Action> {
    ui.label(draw.i18n.tr(&control.label_key()));
    ui.weak(draw.i18n.tr("set-checklist-note"));
    Vec::new()
}

/// The setup checklist: the permissions panel the host supplies, else a note.
pub fn render_checklist(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Vec<Action> {
    // Without a host panel the page only points to the checklist
    match &draw.editors.checklist {
        Some(hook) => render_checklist_panel(ui, draw, hook),
        None => render_checklist_note(ui, draw, control),
    }
}
