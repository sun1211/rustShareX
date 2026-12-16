//! The page editors of the task settings window and the overlays S-SET-02a/b/c.
//!
//! Original: `ActionsForm`, `WatchFolderForm`, `ToastWindowButtonsForm`, `UploaderFiltersForm`. Ported from:
//! `$TS packages/ui-dom/src/settings/task/editors.tsx`. Every `if` and `match` arm is one `render_*` call.

use super::task_render::{
    BoxLook, TaskDraw, control_id, listed, pick_option, render_color, render_list, render_pair,
    render_pending, render_region, set_action, text_commit,
};
use super::task_state::{Overlay, TaskAction, TaskState};
use super::task_toolbar::{render_toolbar_overlay, render_toolbar_row};
use crate::task::programs::{ProgramError, new_program, validate_program};
use crate::task::values::parse_list;
use egui::Ui;
use sx_name_pattern::{NameParserType, preview_name_pattern};
use sx_settings_model::build::words;
use sx_settings_model::{Choice, Control};
use sx_sharex_json::{Object, Value};
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ConfirmButton, ConfirmSpec, IconButtonSpec, ListItem, OverlayCardSpec,
    TextFieldSpec, TextKind, TileTone, ToggleKind, button, button_ex, confirm_dialog, field, form_row,
    hint_label, icon_button, inset_list_frame, list_box, overlay_card, text_field, toggle,
};

/// The editor a custom control names.
enum Editor<'a> {
    AfterCapture,
    AfterUpload,
    NamePattern,
    StringList,
    Buttons,
    Filters,
    Watch,
    Actions,
    Toolbar,
    Sound,
    List(&'a str),
    Color(&'a str),
    Size,
    Region,
    Pending,
}

/// Parses the editor string of a custom control.
fn get_editor(editor: &str) -> Editor<'_> {
    // Prefixed names carry their parameter; the others are fixed
    // 1. A run-time list names its source
    if let Some(source) = editor.strip_prefix("list:") {
        return Editor::List(source);
    }
    // 2. A colour names its fallback
    if let Some(fallback) = editor.strip_prefix("color:") {
        return Editor::Color(fallback);
    }
    // 3. The fixed names
    match editor {
        "after-capture-flags" => Editor::AfterCapture,
        "after-upload-flags" => Editor::AfterUpload,
        "name-pattern" | "path:folder" => Editor::NamePattern,
        "path:sound" => Editor::Sound,
        "string-list" => Editor::StringList,
        "notification-buttons" => Editor::Buttons,
        "uploader-filters" => Editor::Filters,
        "watch-folders" => Editor::Watch,
        "actions" => Editor::Actions,
        "toolbar-customization" => Editor::Toolbar,
        "size" => Editor::Size,
        "region" => Editor::Region,
        _ => Editor::Pending,
    }
}

/// A custom control, by editor.
pub fn render_custom_editor(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
    editor: &str,
    enabled: bool,
) -> Vec<TaskAction> {
    // One drawing function per editor; an unnamed one draws the pending note
    match get_editor(editor) {
        // The two task lists are never greyed out: the old app's flag editor has no disabled state, so the boxes stay
        // usable while the "Override ..." box above them is off (old picture `s-set-02`)
        Editor::AfterCapture => listed(render_flags(
            ui,
            draw,
            control,
            "AfterCaptureTasks",
            "flags-capture",
            true,
        )),
        Editor::AfterUpload => listed(render_flags(
            ui,
            draw,
            control,
            "AfterUploadTasks",
            "flags-upload",
            true,
        )),
        Editor::NamePattern => listed(render_pattern(ui, draw, control, editor, enabled)),
        Editor::Toolbar => listed(render_toolbar_row(ui, draw, state, control, enabled)),
        Editor::Sound => listed(render_sound(ui, draw, state, control, enabled)),
        Editor::StringList => listed(render_string_list(ui, draw, control, enabled)),
        Editor::Buttons => listed(render_buttons_row(ui, draw, state, control, enabled)),
        Editor::Filters => render_filters(ui, draw, state, control),
        Editor::Watch => listed(render_watch_list(ui, draw, state, control)),
        Editor::Actions => listed(render_actions_list(ui, draw, state, control)),
        Editor::List(source) => listed(render_list(ui, draw, control, source, enabled)),
        Editor::Color(fallback) => listed(render_color(ui, draw, control, fallback, enabled)),
        Editor::Size => listed(render_pair(
            ui,
            draw,
            control,
            &[("Width", 100.0, 2000.0), ("Height", 50.0, 2000.0)],
            enabled,
        )),
        Editor::Region => listed(render_region(
            ui,
            draw,
            control,
            &[
                ("X", -100_000.0, 100_000.0),
                ("Y", -100_000.0, 100_000.0),
                ("Width", 0.0, 100_000.0),
                ("Height", 0.0, 100_000.0),
            ],
            enabled,
        )),
        Editor::Pending => listed(render_pending(ui, draw, control)),
    }
}

/// The members of a comma separated flag value.
fn flags_of(stored: Option<&Value>) -> Vec<String> {
    stored.and_then(Value::as_str).map(parse_list).unwrap_or_default()
}

/// The flag value of a member set, in the enum's order ("None" when empty).
fn encode_flags(members: &[&str], on: &[String]) -> String {
    let chosen: Vec<&str> = members
        .iter()
        .copied()
        .filter(|m| on.iter().any(|o| o == m))
        .collect();
    // No flag at all is the enum's zero member
    if chosen.is_empty() {
        return "None".to_owned();
    }
    chosen.join(", ")
}

/// Space between the check boxes of a flag list (`.v { gap: 8px }`).
const FLAG_GAP: f32 = 8.0;

/// One check box per member of a flags enum.
fn render_flags(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    enum_name: &str,
    prefix: &str,
    enabled: bool,
) -> Option<TaskAction> {
    let members: Vec<&str> = sx_config::enum_def(enum_name)
        .map(|d| d.members.iter().copied().filter(|m| *m != "None").collect())
        .unwrap_or_default();
    let before = flags_of(draw.stored(control));
    let mut on = before.clone();
    // The boxes are a column with 8 px between its lines (`$TS` `FlagsEditor`, a `.v`)
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = FLAG_GAP;
        // Toggling a member rewrites the whole value
        for member in &members {
            let mut shown = before.iter().any(|b| b == member);
            let was = shown;
            toggle(
                ui,
                draw.theme,
                &make_id(&[prefix, member]),
                &draw.i18n.tr_or(&format!("set-c-t-flag-{member}"), &words(member)),
                &mut shown,
                ToggleKind::Checkbox,
                enabled,
            );
            on.retain(|o| o != member || shown);
            // A newly checked member joins the set
            if shown && !was {
                on.push((*member).to_owned());
            }
        }
    });
    let next = encode_flags(&members, &on);
    let prior = encode_flags(&members, &before);
    (next != prior)
        .then(|| set_action(control, Value::from(next)))
        .flatten()
}

/// The expansion of a name pattern with the sample window and the current time.
fn get_preview(pattern: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0);
    preview_name_pattern(pattern, now, 0, NameParserType::FileName).unwrap_or_default()
}

/// The width of the box of a sound row (`.w-lg`), which shares its row with the Browse... button.
const SOUND_BOX_WIDTH: f32 = 260.0;

/// A column of a labelled box and the line under it (`$TS` `NamePatternEditor`: a `.v.g4` of a `TextField` and a `.hint`): the label above
/// the box, the box as wide as the card's content, the hint 4 px under the box.
fn render_pattern(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    editor: &str,
    enabled: bool,
) -> Option<TaskAction> {
    let before = draw
        .stored(control)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let label = draw.i18n.tr(&control.label_key());
    ui.scope(|ui| {
        // The box, its label above, then the hint 4 px under the box
        ui.spacing_mut().item_spacing.y = 4.0;
        let text = field(ui, draw.theme, &label, None, |ui| {
            let width = ui.available_width();
            text_commit(
                ui,
                draw,
                &control_id(control),
                &label,
                &before,
                BoxLook {
                    enabled,
                    width,
                    mono: false,
                },
            )
        });
        // Only the patterns have a preview
        if editor == "name-pattern" {
            render_preview(ui, draw, text.as_deref().unwrap_or(&before));
        }
        text.and_then(|t| set_action(control, Value::from(t)))
    })
    .inner
}

/// The path box of a sound row: the file stored under the row's path.
fn render_sound_box(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    enabled: bool,
) -> Option<TaskAction> {
    let before = draw
        .stored(control)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let label = draw.i18n.tr(&control.label_key());
    let text = text_commit(
        ui,
        draw,
        &control_id(control),
        &label,
        &before,
        BoxLook {
            enabled,
            width: SOUND_BOX_WIDTH,
            mono: true,
        },
    );
    text.and_then(|t| set_action(control, Value::from(t)))
}

/// A sound file row: the label column, then the path box with its Browse… button (`$TS` `renderPath`, `pick: "sound"`).
fn render_sound(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
    enabled: bool,
) -> Option<TaskAction> {
    let label = draw.i18n.tr(&control.label_key());
    // The box and the button share the row
    form_row(ui, draw.theme, &label, |ui| {
        // The box and the button are 8 px apart (`.row .ctl { gap: 8px }`)
        ui.spacing_mut().item_spacing.x = 8.0;
        let typed = render_sound_box(ui, draw, control, enabled);
        render_browse(ui, draw, state, control, enabled);
        typed
    })
    .inner
}

/// The Browse… button of a path row: a press asks the window for a file to store under the row's path.
fn render_browse(ui: &mut Ui, draw: &TaskDraw<'_>, state: &mut TaskState, control: &Control, enabled: bool) {
    let id = make_id(&["control", control.id, "browse"]);
    // A small button (`<Button size="sm">`, 28 px high)
    let label = draw.i18n.tr("wf-task-browse");
    let spec = ButtonSpec {
        id: &id,
        label: &label,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_SM,
    };
    let pressed = button_ex(ui, draw.theme, &spec).clicked();
    // A press files the request the window answers after the frame
    pressed.then(|| request_pick(ui, state, control));
}

/// Files a pick request for the row and forgets the text typed before, so the box shows the picked file.
fn request_pick(ui: &Ui, state: &mut TaskState, control: &Control) {
    state.pick = control.path.map(str::to_owned);
    let draft = ui.make_persistent_id((control_id(control), "draft"));
    ui.data_mut(|d| d.remove_temp::<String>(draft));
}

/// The live preview under a pattern box (a `.hint` line).
fn render_preview(ui: &mut Ui, draw: &TaskDraw<'_>, pattern: &str) {
    hint_label(
        ui,
        draw.theme,
        &format!("{} {}", draw.i18n.tr("wf-task-preview"), get_preview(pattern)),
    );
}

/// A comma separated list as a text box.
fn render_string_list(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    enabled: bool,
) -> Option<TaskAction> {
    // The stored items, then the box over them
    let items: Vec<String> = draw
        .stored(control)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let label = draw.i18n.tr(&control.label_key());
    // The label above the box, the box as wide as the card's content (`$TS` `StringListEditor`, a labelled `TextField`)
    let text = field(ui, draw.theme, &label, None, |ui| {
        let width = ui.available_width();
        text_commit(
            ui,
            draw,
            &control_id(control),
            &label,
            &items.join(", "),
            BoxLook {
                enabled,
                width,
                mono: false,
            },
        )
    });
    text.and_then(|t| {
        set_action(
            control,
            Value::from(parse_list(&t).into_iter().map(Value::from).collect::<Vec<_>>()),
        )
    })
}

/// The rows of a list value.
fn rows_of(draw: &TaskDraw<'_>, control: &Control) -> Vec<Value> {
    draw.stored(control)
        .and_then(Value::as_array)
        .map(<[Value]>::to_vec)
        .unwrap_or_default()
}

/// A text member of an entry.
fn text_member(entry: &Value, key: &str) -> String {
    entry
        .as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A flag member of an entry.
fn flag_member(entry: &Value, key: &str) -> bool {
    entry
        .as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The entry with one member replaced.
fn with_member(entry: &Value, key: &str, value: Value) -> Value {
    let mut object = entry.as_object().cloned().unwrap_or_else(Object::new);
    object.insert(key, value);
    Value::Object(object)
}

/// The list with the row at `index` replaced (appended when `None`).
fn saved_row(rows: &[Value], index: Option<usize>, entry: Value) -> Value {
    let mut next = rows.to_vec();
    // An edit replaces the row, an add appends
    match index.and_then(|i| next.get_mut(i)) {
        Some(slot) => *slot = entry,
        None => next.push(entry),
    }
    Value::from(next)
}

/// The list without the row at `index`.
fn without_row(rows: &[Value], index: usize) -> Value {
    let kept: Vec<Value> = rows
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .map(|(_, r)| r.clone())
        .collect();
    Value::from(kept)
}

/// A list box over labels; the clicked row is remembered.
fn render_rows(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    prefix: &str,
    label: &str,
    labels: &[String],
    state: &mut TaskState,
) {
    let ids: Vec<String> = (0..labels.len())
        .map(|i| make_id(&[prefix, "row", &i.to_string()]))
        .collect();
    let items: Vec<ListItem<'_>> = ids
        .iter()
        .zip(labels)
        .map(|(id, text)| ListItem { id, label: text })
        .collect();
    let chosen = list_box(
        ui,
        draw.theme,
        &make_id(&[prefix, "list"]),
        label,
        &items,
        state.row,
    );
    // Clicking a row selects it
    if let Some(index) = chosen {
        state.row = Some(index);
    }
}

/// The icon a list button has in the old window (`ListToolbar` in `$TS editors.tsx`); the others have none, and the buttons of the
/// uploader filters (plain `Button`s) never have one.
fn get_list_button_icon(prefix: &str, name: &str) -> Option<Icon> {
    // One icon per button of the toolbar
    match (prefix, name) {
        ("filter", _) => None,
        (_, "add") => Some(Icon::Plus),
        (_, "edit") => Some(Icon::Pencil),
        (_, "remove") => Some(Icon::Trash2),
        (_, "duplicate") => Some(Icon::Copy),
        _ => None,
    }
}

/// A row of buttons, 8 px apart; the position of the pressed one.
fn render_buttons(ui: &mut Ui, draw: &TaskDraw<'_>, prefix: &str, items: &[(&str, bool)]) -> Option<usize> {
    let mut pressed = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // One button per entry, labelled by its name
        for (position, (name, enabled)) in items.iter().enumerate() {
            let response = render_list_button(ui, draw, prefix, (name, *enabled));
            pressed = pressed.or(response.clicked().then_some(position));
        }
    });
    pressed
}

/// One button of a list's toolbar: the move buttons are icon-only (`$TS` `IconButton`), the others carry their label.
fn render_list_button(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    prefix: &str,
    (name, enabled): (&str, bool),
) -> egui::Response {
    // An editor may word a button its own way (`wf-task-btn-<editor>-<button>`)
    let label = draw.i18n.tr_or(
        &format!("wf-task-btn-{prefix}-{name}"),
        &draw.i18n.tr(&format!("wf-task-{name}")),
    );
    let id = make_id(&[prefix, name]);
    // The two move buttons are squares with an arrow (the label is the tooltip and the accessible name), the others carry their label
    match get_move_icon(name) {
        Some(icon) => render_move_button(ui, draw, (&id, &label, icon), enabled),
        None => render_text_button(
            ui,
            draw,
            (&id, &label, get_list_button_icon(prefix, name)),
            enabled,
        ),
    }
}

/// The arrow of a move button; `None` for the buttons that carry a label.
fn get_move_icon(name: &str) -> Option<Icon> {
    // Only up and down are icon-only
    match name {
        "up" => Some(Icon::ArrowUp),
        "down" => Some(Icon::ArrowDown),
        _ => None,
    }
}

/// A square icon-only button.
fn render_move_button(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    (id, label, icon): (&str, &str, Icon),
    enabled: bool,
) -> egui::Response {
    let spec = IconButtonSpec {
        id,
        icon,
        label,
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
    };
    icon_button(ui, draw.theme, &spec)
}

/// A button with its label and an optional icon.
fn render_text_button(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    (id, label, icon): (&str, &str, Option<Icon>),
    enabled: bool,
) -> egui::Response {
    let spec = ButtonSpec {
        id,
        label,
        icon,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_MD,
    };
    button_ex(ui, draw.theme, &spec)
}

/// The valid selected row of a list of `count` rows.
fn get_selected(state: &TaskState, count: usize) -> Option<usize> {
    state.row.filter(|i| *i < count)
}

/// S-SET-02a list: the programs with their active flag, and the Add, Edit, Remove and Duplicate buttons.
fn render_actions_list(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
) -> Option<TaskAction> {
    let rows = rows_of(draw, control);
    let path = control.path.unwrap_or("ExternalPrograms");
    let selected = get_selected(state, rows.len());
    let has = selected.is_some();
    // The editor is a column with 8 px between the list and the buttons (`.v`); the card's own spacing comes back after it
    let (toggled, pressed) = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            // The programs sit in the inset list box (`.list`)
            let toggled = inset_list_frame(ui, draw.theme, |ui| render_program_checks(ui, draw, path, &rows));
            let pressed = render_buttons(
                ui,
                draw,
                "program",
                &[("add", true), ("edit", has), ("remove", has), ("duplicate", has)],
            );
            (toggled, pressed)
        })
        .inner;
    // The button press becomes an overlay or a rewritten list
    let reply = act_on_programs(state, (path, &rows), selected, pressed);
    toggled.or(reply)
}

/// The active check box of each program; a change rewrites the list.
fn render_program_checks(ui: &mut Ui, draw: &TaskDraw<'_>, path: &str, rows: &[Value]) -> Option<TaskAction> {
    let mut action = None;
    // Each program has its own active check box
    for (index, row) in rows.iter().enumerate() {
        let mut active = flag_member(row, "IsActive");
        let before = active;
        toggle(
            ui,
            draw.theme,
            &make_id(&["program", "active", &index.to_string()]),
            &text_member(row, "Name"),
            &mut active,
            ToggleKind::Checkbox,
            true,
        );
        // The check box rewrites the list with the flag changed
        if active != before {
            action = Some(row_action(
                path,
                saved_row(
                    rows,
                    Some(index),
                    with_member(row, "IsActive", Value::from(active)),
                ),
            ));
        }
    }
    action
}

/// A `Set` of a list path.
pub(super) fn row_action(path: &str, value: Value) -> TaskAction {
    TaskAction::Set {
        path: path.to_owned(),
        value,
    }
}

/// What a button of the actions list does: Add and Edit open the overlay; Remove and Duplicate rewrite the list.
fn act_on_programs(
    state: &mut TaskState,
    (path, rows): (&str, &[Value]),
    selected: Option<usize>,
    pressed: Option<usize>,
) -> Option<TaskAction> {
    let row = selected.and_then(|i| rows.get(i).map(|r| (i, r.clone())));
    // One arm per button
    match (pressed, row) {
        (Some(0), _) => {
            state.overlay = Some(Overlay::Program {
                path: path.to_owned(),
                index: None,
                program: new_program(),
                error: None,
            });
            None
        }
        (Some(1), Some((index, program))) => {
            state.overlay = Some(Overlay::Program {
                path: path.to_owned(),
                index: Some(index),
                program,
                error: None,
            });
            None
        }
        (Some(2), Some((index, _))) => {
            // The removed row cannot stay selected
            state.row = None;
            Some(row_action(path, without_row(rows, index)))
        }
        (Some(3), Some((_, program))) => Some(row_action(path, saved_row(rows, None, program))),
        _ => None,
    }
}

/// S-SET-02b list: the watch folders and the Add, Edit and Remove buttons.
fn render_watch_list(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
) -> Option<TaskAction> {
    let rows = rows_of(draw, control);
    let path = control.path.unwrap_or("WatchFolderList");
    let labels: Vec<String> = rows
        .iter()
        .map(|r| format!("{}  {}", text_member(r, "FolderPath"), text_member(r, "Filter")))
        .collect();
    render_rows(
        ui,
        draw,
        "watch",
        &draw.i18n.tr(&control.label_key()),
        &labels,
        state,
    );
    let selected = get_selected(state, rows.len());
    let has = selected.is_some();
    let pressed = render_buttons(
        ui,
        draw,
        "watch",
        &[("add", true), ("edit", has), ("remove", has)],
    );
    // The button press becomes an overlay or a rewritten list
    act_on_watch(state, (path, &rows), selected, pressed)
}

/// What a button of the watch folder list does: Add and Edit open the overlay; Remove rewrites the list.
fn act_on_watch(
    state: &mut TaskState,
    (path, rows): (&str, &[Value]),
    selected: Option<usize>,
    pressed: Option<usize>,
) -> Option<TaskAction> {
    let row = selected.and_then(|i| rows.get(i).map(|r| (i, r.clone())));
    // One arm per button
    match (pressed, row) {
        (Some(0), _) => {
            state.overlay = Some(Overlay::Watch {
                path: path.to_owned(),
                index: None,
                watch: new_watch(),
            });
            None
        }
        (Some(1), Some((index, watch))) => {
            state.overlay = Some(Overlay::Watch {
                path: path.to_owned(),
                index: Some(index),
                watch,
            });
            None
        }
        (Some(2), Some((index, _))) => {
            // The removed row cannot stay selected
            state.row = None;
            Some(row_action(path, without_row(rows, index)))
        }
        _ => None,
    }
}

/// A fresh watch folder as the Add button starts it.
fn new_watch() -> Value {
    let mut object = Object::new();
    // The original's defaults for a new folder
    object.insert("Filter", Value::from("*.*"));
    object.insert("IncludeSubdirectories", Value::from(true));
    object.insert("MoveFilesToScreenshotsFolder", Value::from(false));
    Value::Object(object)
}

/// The words of a toast action (`$TS` `toastAction.<Action>`); an action the catalog does not name shows its member name spelled out.
fn get_toast_label(draw: &TaskDraw<'_>, action: &str) -> String {
    draw.i18n
        .tr_or(&format!("wf-task-toast-{action}"), &words(action))
}

/// The notification buttons row: the summary and Configure.
fn render_buttons_row(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
    enabled: bool,
) -> Option<TaskAction> {
    let rows = rows_of(draw, control);
    let actions: Vec<String> = rows.iter().map(|r| text_member(r, "Action")).collect();
    let summary = get_summary(draw, &actions);
    let pressed = ui
        .horizontal(|ui| {
            ui.label(summary);
            button(
                ui,
                draw.theme,
                &make_id(&["toast", "buttons", "configure"]),
                &draw.i18n.tr("wf-task-configure"),
                ButtonVariant::Default,
                false,
                enabled,
            )
        })
        .inner;
    // Configure edits a copy; Save writes it back
    if pressed.clicked() {
        state.overlay = Some(Overlay::Buttons {
            path: control.path.unwrap_or_default().to_owned(),
            draft: actions,
            selected: None,
            adding: false,
        });
    }
    None
}

/// "Copy URL, Open" or "None".
fn get_summary(draw: &TaskDraw<'_>, actions: &[String]) -> String {
    // Without buttons the row says so
    if actions.is_empty() {
        return draw.i18n.tr("wf-task-none");
    }
    actions
        .iter()
        .map(|a| get_toast_label(draw, a))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The uploader filters: rows, two boxes and Add, Update and Remove.
fn render_filters(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
) -> Vec<TaskAction> {
    let rows = rows_of(draw, control);
    let path = control
        .path
        .unwrap_or("UploadSettings.UploaderFilters")
        .to_owned();
    let labels: Vec<String> = rows
        .iter()
        .map(|r| format!("{}: {}", text_member(r, "Uploader"), extensions_text(r)))
        .collect();
    let before = state.row;
    // The editor is a column with 8 px between its parts (`.v`)
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        render_rows(
            ui,
            draw,
            "filter",
            &draw.i18n.tr("wf-task-filters"),
            &labels,
            state,
        );
        // Selecting a row loads it into the two boxes for Update
        load_filter_boxes(state, &rows, before);
        render_filter_boxes(ui, draw, state);
        let selected = get_selected(state, rows.len());
        let has = selected.is_some();
        let pressed = render_buttons(
            ui,
            draw,
            "filter",
            &[("add", true), ("update", has), ("remove", has)],
        );
        // The button press becomes a rewritten list
        act_on_filters(state, (&path, &rows), selected, pressed)
            .into_iter()
            .collect()
    })
    .inner
}

/// Loads the chosen filter into the two boxes when the choice moved.
fn load_filter_boxes(state: &mut TaskState, rows: &[Value], before: Option<usize>) {
    // An unchanged choice keeps what the user typed
    if state.row == before {
        return;
    }
    let row = state.row.and_then(|i| rows.get(i));
    state.filter_uploader = row.map(|r| text_member(r, "Uploader")).unwrap_or_default();
    state.filter_extensions = row.map(extensions_text).unwrap_or_default();
}

/// What a button of the filters editor does: Add appends, Update replaces the row, Remove drops it.
fn act_on_filters(
    state: &mut TaskState,
    (path, rows): (&str, &[Value]),
    selected: Option<usize>,
    pressed: Option<usize>,
) -> Option<TaskAction> {
    let entry = filter_entry(state);
    // One arm per button
    let next = match (pressed, selected) {
        (Some(0), _) => Some(saved_row(rows, None, entry)),
        (Some(1), Some(index)) => Some(saved_row(rows, Some(index), entry)),
        (Some(2), Some(index)) => Some(without_row(rows, index)),
        _ => None,
    };
    // Remove forgets the row
    if pressed == Some(2) {
        state.row = None;
    }
    next.map(|value| row_action(path, value))
}

/// The extensions of a filter as text.
fn extensions_text(filter: &Value) -> String {
    let list: Vec<String> = filter
        .as_object()
        .and_then(|o| o.get("Extensions"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    list.join(", ")
}

/// The filter the two boxes describe.
fn filter_entry(state: &TaskState) -> Value {
    let mut object = Object::new();
    object.insert("Uploader", Value::from(state.filter_uploader.as_str()));
    object.insert(
        "Extensions",
        Value::from(
            parse_list(&state.filter_extensions)
                .into_iter()
                .map(Value::from)
                .collect::<Vec<_>>(),
        ),
    );
    Value::Object(object)
}

/// A labelled text box over a draft string: the label above, the box filling the card's body, then (when there is one) a hint line under it
/// (`$TS` `TextField` with a `hint`).
fn edit_text(ui: &mut Ui, draw: &TaskDraw<'_>, id: &str, label: &str, text: &mut String, hint: Option<&str>) {
    field(ui, draw.theme, label, hint, |ui| {
        let spec = TextFieldSpec {
            id,
            label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, draw.theme, &spec, text);
    });
}

/// A labelled row of the filter editor: the label column, then the box filling the row, then (when there is one) a hint line under the box;
/// the label is centred on the box and the hint together (`$TS` `TextField row`).
fn render_filter_row(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    (id, label): (&str, &str),
    text: &mut String,
    hint: Option<&str>,
) {
    form_row(ui, draw.theme, label, |ui| {
        // The box and its hint are one column, 8 px apart
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let spec = TextFieldSpec {
                id,
                label,
                hint: "",
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: ui.available_width(),
            };
            text_field(ui, draw.theme, &spec, text);
            // The hint is optional
            hint.iter().for_each(|hint| {
                hint_label(ui, draw.theme, hint);
            });
        });
    });
}

/// The two boxes of the filter editor.
fn render_filter_boxes(ui: &mut Ui, draw: &TaskDraw<'_>, state: &mut TaskState) {
    render_filter_row(
        ui,
        draw,
        (
            &make_id(&["filter", "uploader"]),
            &draw.i18n.tr("wf-task-filter-uploader"),
        ),
        &mut state.filter_uploader,
        None,
    );
    render_filter_row(
        ui,
        draw,
        (
            &make_id(&["filter", "extensions"]),
            &draw.i18n.tr("wf-task-filter-extensions"),
        ),
        &mut state.filter_extensions,
        Some(&draw.i18n.tr("wf-task-filter-hint")),
    );
}

/// The overlay on show, and what its buttons asked for.
pub fn render_overlay(ui: &mut Ui, draw: &TaskDraw<'_>, state: &mut TaskState) -> Vec<TaskAction> {
    // Nothing on show draws nothing
    let Some(overlay) = state.overlay.clone() else {
        // No overlay
        return Vec::new();
    };
    // One drawing function per overlay
    match overlay {
        Overlay::Program {
            path,
            index,
            program,
            error,
        } => render_program_overlay(ui, draw, state, (path, index, program, error)),
        Overlay::Watch { path, index, watch } => render_watch_overlay(ui, draw, state, (path, index, watch)),
        Overlay::Buttons {
            path,
            draft,
            selected,
            adding,
        } => render_buttons_overlay(ui, draw, state, (path, draft, selected, adding)),
        Overlay::Toolbar { path, draft } => render_toolbar_overlay(ui, draw, state, (path, draft)),
        Overlay::Approve { path, list, names } => render_approve(ui, draw, state, (path, list, names)),
    }
}

/// The dialog frame shared by the overlays (`settings/task/editors.tsx:169/292/364`): 520 wide, a tile with the title and the subtitle and
/// a ghost close `x`, the body, and a footer with Cancel then the primary Save; `Some(true)` = Save, `Some(false)` = Cancel
/// (Escape, a scrim press and the close button too).
fn render_frame(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    id: &str,
    head: (&str, Icon, &str),
    body: impl FnOnce(&mut Ui),
) -> Option<bool> {
    let (title, icon, subtitle) = head;
    let close = draw.i18n.tr("wf-task-close");
    let spec = OverlayCardSpec {
        id: &make_id(&[id]),
        title,
        width: 520.0,
        icon,
        tone: TileTone::Accent,
        subtitle: Some(subtitle),
        head: true,
        close_id: Some(&make_id(&[id, "close"])),
        close_label: &close,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| body(ui),
        |ui, _| render_frame_footer(ui, draw, id),
    );
    let (cancel, save) = outcome.foot;
    // Save wins over Cancel; Escape, a scrim press and the head's close cancel
    save.then_some(true)
        .or((cancel || outcome.close || outcome.cancelled).then_some(false))
}

/// The footer: Cancel then the primary Save, laid out right to left; returns `(cancel, save)`.
fn render_frame_footer(ui: &mut Ui, draw: &TaskDraw<'_>, id: &str) -> (bool, bool) {
    // The right-most button is added first
    let save = button(
        ui,
        draw.theme,
        &make_id(&[id, "save"]),
        &draw.i18n.tr("wf-task-save"),
        ButtonVariant::Default,
        true,
        true,
    );
    let cancel = button(
        ui,
        draw.theme,
        &make_id(&[id, "cancel"]),
        &draw.i18n.tr("wf-task-cancel"),
        ButtonVariant::Default,
        false,
        true,
    );
    (cancel.clicked(), save.clicked())
}

/// A text member edited in place.
fn edit_member(ui: &mut Ui, draw: &TaskDraw<'_>, entry: &mut Value, key: &str, prefix: &str, name: &str) {
    let mut text = text_member(entry, key);
    let before = text.clone();
    // Only some members have a hint under their box
    let hint = get_member_hint(prefix, name).map(|key| draw.i18n.tr(key));
    edit_text(
        ui,
        draw,
        &make_id(&[prefix, name]),
        &draw.i18n.tr(&format!("wf-task-{prefix}-{name}")),
        &mut text,
        hint.as_deref(),
    );
    // Only a change rewrites the entry
    if text != before {
        *entry = with_member(entry, key, Value::from(text));
    }
}

/// The translation key of the hint under a member's box (`$TS` `ProgramForm` Arguments, `WatchFolderForm` Filter); `None` for the others.
fn get_member_hint(prefix: &str, name: &str) -> Option<&'static str> {
    // The two editors that have a hint draw it under one box
    match (prefix, name) {
        ("program", "args") => Some("wf-task-program-args-hint"),
        ("watch", "filter") => Some("wf-task-watch-filter-hint"),
        _ => None,
    }
}

/// A flag member edited in place.
fn edit_flag(ui: &mut Ui, draw: &TaskDraw<'_>, entry: &mut Value, key: &str, prefix: &str, name: &str) {
    let mut on = flag_member(entry, key);
    let before = on;
    toggle(
        ui,
        draw.theme,
        &make_id(&[prefix, name]),
        &draw.i18n.tr(&format!("wf-task-{prefix}-{name}")),
        &mut on,
        ToggleKind::Checkbox,
        true,
    );
    // Only a change rewrites the entry
    if on != before {
        *entry = with_member(entry, key, Value::from(on));
    }
}

/// The text of a validation error.
fn get_error_text(draw: &TaskDraw<'_>, error: ProgramError) -> String {
    // The name is checked before the path
    match error {
        ProgramError::Name => draw.i18n.tr("wf-task-program-name-empty"),
        ProgramError::Path => draw.i18n.tr("wf-task-program-path-empty"),
    }
}

/// S-SET-02a: the action editor.
fn render_program_overlay(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    (path, index, program, error): (String, Option<usize>, Value, Option<ProgramError>),
) -> Vec<TaskAction> {
    let mut draft = program.clone();
    let title = draw.i18n.tr(&get_program_title(index));
    let subtitle = draw.i18n.tr("wf-task-program-subtitle");
    let result = render_frame(ui, draw, "s-set-02a", (&title, Icon::Terminal, &subtitle), |ui| {
        edit_member(ui, draw, &mut draft, "Name", "program", "name");
        // The error of the offending box sits under it
        if error == Some(ProgramError::Name) {
            ui.colored_label(
                draw.theme.palette().error,
                get_error_text(draw, ProgramError::Name),
            );
        }
        edit_member(ui, draw, &mut draft, "Path", "program", "path");
        // The path box has its own error
        if error == Some(ProgramError::Path) {
            ui.colored_label(
                draw.theme.palette().error,
                get_error_text(draw, ProgramError::Path),
            );
        }
        edit_member(ui, draw, &mut draft, "Args", "program", "args");
        edit_member(ui, draw, &mut draft, "OutputExtension", "program", "output");
        edit_member(ui, draw, &mut draft, "Extensions", "program", "extensions");
        edit_flag(ui, draw, &mut draft, "HiddenWindow", "program", "hidden");
        edit_flag(ui, draw, &mut draft, "DeleteInputFile", "program", "delete-input");
    });
    // The draft lives on in the state while the dialog is open
    state.overlay = Some(Overlay::Program {
        path: path.clone(),
        index,
        program: draft.clone(),
        error,
    });
    // Save validates and writes; Cancel drops the draft
    match result {
        Some(true) => save_program(draw, state, (path, index, draft)),
        Some(false) => close_overlay(state),
        None => Vec::new(),
    }
}

/// The translation key of the action editor's title.
fn get_program_title(index: Option<usize>) -> String {
    // A new entry or an existing one
    match index {
        None => "wf-task-program-add".to_owned(),
        Some(_) => "wf-task-program-edit".to_owned(),
    }
}

/// Save of the action editor: an invalid entry shows its error, a valid one is written into the list.
fn save_program(
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    (path, index, draft): (String, Option<usize>, Value),
) -> Vec<TaskAction> {
    let problem = validate_program(&draft);
    // An invalid entry shows the inline error instead of closing
    if problem.is_some() {
        state.overlay = Some(Overlay::Program {
            path,
            index,
            program: draft,
            error: problem,
        });
        // Stay in the editor
        return Vec::new();
    }
    let rows = sx_settings_model::read_path(draw.config, &path)
        .and_then(Value::as_array)
        .map(<[Value]>::to_vec)
        .unwrap_or_default();
    state.overlay = None;
    vec![TaskAction::Set {
        path,
        value: saved_row(&rows, index, draft),
    }]
}

/// S-SET-02b: the watch folder editor.
fn render_watch_overlay(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    (path, index, watch): (String, Option<usize>, Value),
) -> Vec<TaskAction> {
    let mut draft = watch.clone();
    let title = draw.i18n.tr(&get_watch_title(index));
    let subtitle = draw.i18n.tr("wf-task-watch-subtitle");
    let result = render_frame(
        ui,
        draw,
        "s-set-02b",
        (&title, Icon::FolderSearch, &subtitle),
        |ui| {
            edit_member(ui, draw, &mut draft, "FolderPath", "watch", "folder");
            edit_member(ui, draw, &mut draft, "Filter", "watch", "filter");
            edit_flag(ui, draw, &mut draft, "IncludeSubdirectories", "watch", "subdirs");
            edit_flag(
                ui,
                draw,
                &mut draft,
                "MoveFilesToScreenshotsFolder",
                "watch",
                "move",
            );
        },
    );
    state.overlay = Some(Overlay::Watch {
        path: path.clone(),
        index,
        watch: draft.clone(),
    });
    // Save writes the row; Cancel drops the draft
    match result {
        Some(true) => save_row(draw, state, (path, index, draft)),
        Some(false) => close_overlay(state),
        None => Vec::new(),
    }
}

/// The translation key of the watch folder editor's title.
fn get_watch_title(index: Option<usize>) -> String {
    // A new folder or an existing one
    match index {
        None => "wf-task-watch-add".to_owned(),
        Some(_) => "wf-task-watch-edit".to_owned(),
    }
}

/// The toast actions that can still be added: every one but "close", not in the draft yet.
fn get_available(draw: &TaskDraw<'_>, draft: &[String]) -> Vec<Choice> {
    sx_config::enum_def("ToastClickAction")
        .map(|d| {
            d.members
                .iter()
                .copied()
                .filter(|m| *m != "CloseNotification" && !draft.iter().any(|a| a == m))
                .map(|m| Choice {
                    value: m.to_owned(),
                    label: get_toast_label(draw, m),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The list with the entry at `from` moved by `delta`; `None` at the ends.
fn moved(draft: &[String], from: usize, delta: isize) -> Option<(Vec<String>, usize)> {
    // The target must stay inside the list
    let to = from.checked_add_signed(delta).filter(|t| *t < draft.len())?;
    // Take the entry out and put it back at its new place
    let mut next = draft.to_vec();
    let item = next.remove(from);
    next.insert(to, item);
    Some((next, to))
}

/// S-SET-02c: the notification buttons on a draft.
fn render_buttons_overlay(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    (path, draft, selected, adding): (String, Vec<String>, Option<usize>, bool),
) -> Vec<TaskAction> {
    let mut next = (draft.clone(), selected, adding);
    let title = draw.i18n.tr("wf-task-buttons-title");
    let subtitle = draw.i18n.tr("wf-task-buttons-hint");
    let result = render_frame(ui, draw, "s-set-02c", (&title, Icon::Bell, &subtitle), |ui| {
        // The editor is a column with 8 px between its blocks (`.v`)
        ui.spacing_mut().item_spacing.y = 8.0;
        next = render_buttons_body(ui, draw, &draft, selected, adding);
    });
    state.overlay = Some(Overlay::Buttons {
        path: path.clone(),
        draft: next.0.clone(),
        selected: next.1,
        adding: next.2,
    });
    // Save writes the draft back, keeping the extra fields of the rows that stay
    match result {
        Some(true) => save_buttons(draw, state, path, &next.0),
        Some(false) => close_overlay(state),
        None => Vec::new(),
    }
}

/// The stored rows of a draft: a row that exists keeps its fields, a new action starts plain.
fn button_rows(draft: &[String], current: &[Value]) -> Vec<Value> {
    draft
        .iter()
        .map(|action| {
            // A new action starts plain: it does not close the toast
            current
                .iter()
                .find(|r| text_member(r, "Action") == *action)
                .cloned()
                .unwrap_or_else(|| {
                    let mut row = Object::new();
                    // The two members of a plain button
                    row.insert("Action", Value::from(action.as_str()));
                    row.insert("DismissNotification", Value::from(false));
                    Value::Object(row)
                })
        })
        .collect()
}

/// The list, the empty note, the toolbar and the add menu of S-SET-02c; the next draft, row and menu state.
fn render_buttons_body(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    draft: &[String],
    selected: Option<usize>,
    adding: bool,
) -> (Vec<String>, Option<usize>, bool) {
    let labels: Vec<String> = draft.iter().map(|a| get_toast_label(draw, a)).collect();
    let ids: Vec<String> = (0..labels.len())
        .map(|i| make_id(&["toast", "button", &i.to_string()]))
        .collect();
    let items: Vec<ListItem<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, text)| ListItem { id, label: text })
        .collect();
    let chosen = list_box(
        ui,
        draw.theme,
        &make_id(&["toast", "buttons", "list"]),
        &draw.i18n.tr("wf-task-buttons-title"),
        &items,
        selected,
    );
    let mut state = (draft.to_vec(), chosen.or(selected), adding);
    // An empty list explains what that means (`$TS renderEmptyNote`: a non-empty list needs no explanation)
    get_empty_key(draft.len()).iter().for_each(|key| {
        hint_label(ui, draw.theme, &draw.i18n.tr(key));
    });
    let has = state.1.is_some_and(|i| i < draft.len());
    let pressed = render_buttons(
        ui,
        draw,
        "toast-buttons",
        &[("add", true), ("remove", has), ("up", has), ("down", has)],
    );
    let row = state.1.filter(|i| *i < draft.len());
    apply_button(&mut state, draft, pressed, row);
    // The add menu lists the toast actions not added yet
    if state.2 {
        state = render_add_menu(ui, draw, state);
    }
    state
}

/// Moves a draft row when it has a neighbour.
fn apply_move(state: &mut (Vec<String>, Option<usize>, bool), draft: &[String], index: usize, delta: isize) {
    // At the ends there is nothing to swap with
    if let Some((list, to)) = moved(draft, index, delta) {
        state.0 = list;
        state.1 = Some(to);
    }
}

/// The key of the note under the list: only an empty list has one.
fn get_empty_key(count: usize) -> Option<&'static str> {
    // A non-empty list needs no explanation
    (count == 0).then_some("wf-task-buttons-empty")
}

/// The add menu as a combo over the actions left; picking one appends it.
fn render_add_menu(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    mut state: (Vec<String>, Option<usize>, bool),
) -> (Vec<String>, Option<usize>, bool) {
    let available = get_available(draw, &state.0);
    let picked = pick_option(
        ui,
        draw,
        (
            &make_id(&["toast", "buttons", "menu"]),
            &draw.i18n.tr("wf-task-add"),
        ),
        &available,
        None,
        (&draw.i18n.tr("wf-task-choose"), true),
    );
    // A picked action joins the draft and closes the menu
    if let Some(action) = picked {
        add_action(&mut state, action);
    }
    state
}

/// Review RF-24: the user approves or declines the programs a change would add.
fn render_approve(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    (path, list, names): (String, Value, Vec<String>),
) -> Vec<TaskAction> {
    let message = format!(
        "{}\n{}",
        draw.i18n.tr("wf-task-approve-message"),
        names.join("\n")
    );
    let cancel = draw.i18n.tr("wf-task-cancel");
    let allow = draw.i18n.tr("wf-task-approve-allow");
    // RF-24 has no Electron counterpart (a labelled addition, `handoffs/R5-14.md`); it uses the confirmation pattern: 480 wide, a
    // warning tile, Cancel then the primary Allow, Escape answers Cancel
    let buttons = [
        ConfirmButton {
            id: &make_id(&["approve", "cancel"]),
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: &make_id(&["approve", "allow"]),
            label: &allow,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    let spec = ConfirmSpec {
        id: &make_id(&["approve", "dialog"]),
        title: &draw.i18n.tr("wf-task-approve-title"),
        message: &message,
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 480.0,
        size: 13.0,
        muted: false,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    let answer = confirm_dialog(ui.ctx(), draw.theme, &spec);
    // Allow saves the list as the window asked; anything else keeps the old one
    match answer {
        Some(1) => finish_with(state, TaskAction::Approved { path, value: list }),
        Some(_) => close_overlay(state),
        None => Vec::new(),
    }
}

/// Closes the overlay without a reply.
pub(super) fn close_overlay(state: &mut TaskState) -> Vec<TaskAction> {
    state.overlay = None;
    Vec::new()
}

/// Closes the overlay with one reply.
pub(super) fn finish_with(state: &mut TaskState, action: TaskAction) -> Vec<TaskAction> {
    state.overlay = None;
    vec![action]
}

/// Saves a row of a list path from the stored list and closes the overlay.
fn save_row(
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    (path, index, row): (String, Option<usize>, Value),
) -> Vec<TaskAction> {
    let rows = sx_settings_model::read_path(draw.config, &path)
        .and_then(Value::as_array)
        .map(<[Value]>::to_vec)
        .unwrap_or_default();
    finish_with(state, row_action(&path, saved_row(&rows, index, row)))
}

/// Saves the toast buttons from the draft and closes the overlay.
fn save_buttons(
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    path: String,
    draft: &[String],
) -> Vec<TaskAction> {
    let current = sx_settings_model::read_path(draw.config, &path)
        .and_then(Value::as_array)
        .map(<[Value]>::to_vec)
        .unwrap_or_default();
    finish_with(
        state,
        row_action(&path, Value::from(button_rows(draft, &current))),
    )
}

/// Applies a button of the add-button toolbar to the draft.
fn apply_button(
    state: &mut (Vec<String>, Option<usize>, bool),
    draft: &[String],
    pressed: Option<usize>,
    row: Option<usize>,
) {
    // Add opens the menu; Remove, up and down rewrite the draft
    match (pressed, row) {
        (Some(0), _) => state.2 = true,
        (Some(1), Some(index)) => remove_at(state, index),
        (Some(2), Some(index)) => apply_move(state, draft, index, -1),
        (Some(3), Some(index)) => apply_move(state, draft, index, 1),
        _ => {}
    }
}

/// Drops a draft row and its selection.
fn remove_at(state: &mut (Vec<String>, Option<usize>, bool), index: usize) {
    state.0.remove(index);
    state.1 = None;
}

/// Appends a picked action to the draft and closes the menu.
fn add_action(state: &mut (Vec<String>, Option<usize>, bool), action: String) {
    state.0.push(action);
    state.2 = false;
}
