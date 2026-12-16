//! Draws the key-value editors of the custom uploader window (Parameters, Headers, Arguments) and its text boxes with a variable menu
//! (right-click inserts a variable at the caret). Every `if` and `match` arm below is one `render_*` call; the rules are in
//! `custom_logic`.
//!
//! Original: `CustomUploaderKeyValueEditor`. Ported from: `$TS key-value-editor.tsx` and `variable-field.tsx`.

use super::custom_logic::{
    Problem, Var, caret_of, edit_of, insert_at, kv_patch, name_problem, problem_text, value_width, wid,
};
use super::custom_model::{Action, Draw, KvEditor, Row};
use egui::{Align, Id, Layout, Response, RichText, Ui};
use sx_ui_kit::a11y;
use sx_ui_kit::fonts::weight_family;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, SPACE_8};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, MenuEntry, MenuItem, MenuKind, TextAreaSpec, TextFieldSpec,
    TextKind, button_ex, context_menu, icon_button_sized, text_area, text_field, text_field_mono,
};

/// Width of the Name box of a key-value row, in points.
const NAME_W: f32 = 170.0;

/// Rows of a multi-line variable field.
const DATA_ROWS: usize = 14;

/// A key-value editor: its id word, the member it writes and the translation key of its title.
#[derive(Clone, Copy)]
pub struct KvSpec {
    /// The id word (`s-cu-01-<name>-add`, `-row-<n>`, `-name-<n>`, `-value-<n>`, `-remove-<n>`).
    pub name: &'static str,
    /// The member of the uploader (`Parameters`, `Headers`, `Arguments`).
    pub key: &'static str,
    /// The translation key of the title.
    pub title: &'static str,
}

/// The Parameters editor of the Request tab.
pub const PARAMETERS: KvSpec = KvSpec {
    name: "parameters",
    key: "Parameters",
    title: "cu-parameters",
};

/// The Headers editor of the Request tab.
pub const HEADERS: KvSpec = KvSpec {
    name: "headers",
    key: "Headers",
    title: "cu-headers",
};

/// The Arguments editor of the Body tab.
pub const ARGUMENTS: KvSpec = KvSpec {
    name: "arguments",
    key: "Arguments",
    title: "cu-arguments",
};

/// A text box whose right-click menu inserts a variable.
pub struct VarSpec<'a> {
    /// The id words after `s-cu-01`.
    pub parts: &'a [&'a str],
    /// The accessible name.
    pub label: &'a str,
    /// The menu.
    pub vars: &'a [Var],
    /// A multi-line box (the request data) rather than a single line.
    pub multiline: bool,
    /// The outer width in points.
    pub width: f32,
}

/// Draws one key-value editor over its rows; returns the patch to send when the rows describe a valid dictionary after an edit.
pub fn render_kv(ui: &mut Ui, draw: &Draw<'_>, spec: &KvSpec, editor: &mut KvEditor) -> Option<Action> {
    let mut edited = false;
    ui.vertical(|ui| {
        a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, &wid(&[spec.name]));
        // The title with Add, then one row per entry
        edited |= render_kv_head(ui, draw, spec, editor);
        edited |= render_kv_rows(ui, draw, spec, &mut editor.rows);
    });
    kv_patch(spec.key, &editor.rows, edited).map(Action::Patch)
}

/// The title and the Add button; Add appends an empty row. True when a row was added.
fn render_kv_head(ui: &mut Ui, draw: &Draw<'_>, spec: &KvSpec, editor: &mut KvEditor) -> bool {
    let title = draw.i18n.tr(spec.title);
    let id = wid(&[spec.name, "title"]);
    let added = render_kv_title_row(ui, draw, (&id, &title), |ui| render_kv_add(ui, draw, spec));
    // An added row starts empty (and so invalid until it has a name)
    if added {
        editor.rows.push(Row {
            name: String::new(),
            value: String::new(),
        });
    }
    added
}

/// The heading row of an editor (`.h.between` with a `.heading`): the title, then `add_button` at the right, as high as a small button.
fn render_kv_title_row<R>(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, title): (&str, &str),
    add_button: impl FnOnce(&mut Ui) -> R,
) -> R {
    // As high as the small button, so title and button share a middle line
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = H_SM;
        ui.horizontal(|ui| {
            let words = RichText::new(title)
                .size(15.0)
                .family(weight_family(600))
                .color(draw.theme.palette().text);
            let heading = ui.label(words);
            a11y::annotate(ui.ctx(), &heading, id);
            ui.with_layout(Layout::right_to_left(Align::Center), add_button)
                .inner
        })
        .inner
    })
    .inner
}

/// The Add button (a small one with a plus).
fn render_kv_add(ui: &mut Ui, draw: &Draw<'_>, spec: &KvSpec) -> bool {
    let button = ButtonSpec {
        id: &wid(&[spec.name, "add"]),
        label: &draw.i18n.tr("cu-kv-add"),
        icon: Some(Icon::Plus),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    };
    button_ex(ui, draw.theme, &button).clicked()
}

/// The rows; Remove drops its row. True when a row was edited or removed.
fn render_kv_rows(ui: &mut Ui, draw: &Draw<'_>, spec: &KvSpec, rows: &mut Vec<Row>) -> bool {
    let mut edited = false;
    let mut removed = None;
    // One row at a time, in order
    for index in 0..rows.len() {
        // The problem is read before the row is borrowed for editing
        let problem = name_problem(rows, index);
        let (changed, remove) = render_kv_row(ui, draw, spec, index, problem, &mut rows[index]);
        edited |= changed;
        // Remember the row to drop once the loop is over
        if remove {
            removed = Some(index);
        }
    }
    edited | take_row(rows, removed)
}

/// Drops a row; true when there was one to drop.
fn take_row(rows: &mut Vec<Row>, index: Option<usize>) -> bool {
    // Nothing to drop
    let Some(at) = index else {
        return false;
    };
    rows.remove(at);
    true
}

/// One row: Name, Value and Remove, with the reason under a wrong name. Returns (edited, remove pressed).
fn render_kv_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    spec: &KvSpec,
    index: usize,
    problem: Option<Problem>,
    row: &mut Row,
) -> (bool, bool) {
    // The row's number is part of every id in it
    let at = index.to_string();
    let mut result = (false, false);
    ui.vertical(|ui| {
        a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, &wid(&[spec.name, "row", &at]));
        result = render_kv_boxes(ui, draw, spec, &at, problem.is_some(), row);
        render_kv_problem(ui, draw, spec, &at, problem);
    });
    result
}

/// The three controls of a row on one line. Returns (edited, remove pressed).
fn render_kv_boxes(
    ui: &mut Ui,
    draw: &Draw<'_>,
    spec: &KvSpec,
    at: &str,
    invalid: bool,
    row: &mut Row,
) -> (bool, bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        // The Name box shows the error border while the name is wrong
        let name_label = draw.i18n.tr("cu-kv-name");
        let name = text_field(
            ui,
            draw.theme,
            &TextFieldSpec {
                id: &wid(&[spec.name, "name", at]),
                label: &name_label,
                hint: &name_label,
                kind: TextKind::Single,
                invalid,
                enabled: true,
                width: NAME_W,
            },
            &mut row.name,
        );
        let value_label = draw.i18n.tr("cu-kv-value");
        let value = text_field_mono(
            ui,
            draw.theme,
            &TextFieldSpec {
                id: &wid(&[spec.name, "value", at]),
                label: &value_label,
                hint: &value_label,
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: value_width(ui.available_width()),
            },
            &mut row.value,
        );
        let remove = render_kv_remove(ui, draw, spec, at);
        (name.changed() || value.changed(), remove)
    })
    .inner
}

/// The Remove button of a row.
fn render_kv_remove(ui: &mut Ui, draw: &Draw<'_>, spec: &KvSpec, at: &str) -> bool {
    icon_button_sized(
        ui,
        draw.theme,
        &IconButtonSpec {
            id: &wid(&[spec.name, "remove", at]),
            icon: Icon::Trash2,
            label: &draw.i18n.tr("cu-kv-remove"),
            shortcut: None,
            variant: ButtonVariant::Default,
            active: false,
            enabled: true,
        },
        H_SM,
    )
    .clicked()
}

/// The reason a name is wrong, in the error colour under the row (the original shows it as a tooltip of the Name box; a line of
/// text can be read by a screen reader and by a test, a tooltip cannot).
fn render_kv_problem(ui: &mut Ui, draw: &Draw<'_>, spec: &KvSpec, at: &str, problem: Option<Problem>) {
    // A fine name has nothing to explain
    if let Some(problem) = problem {
        render_problem_text(ui, draw, &wid(&[spec.name, "error", at]), problem);
    }
}

/// One line of error text with its id.
fn render_problem_text(ui: &mut Ui, draw: &Draw<'_>, id: &str, problem: Problem) {
    let text = problem_text(draw.i18n, problem);
    let line = ui.label(RichText::new(text).size(12.0).color(draw.theme.palette().error));
    a11y::annotate(ui.ctx(), &line, id);
}

/// Draws a text box with a variable menu over `text`; returns the new text when it was typed or a variable was inserted.
pub fn render_variable_field(ui: &mut Ui, draw: &Draw<'_>, spec: &VarSpec<'_>, text: &str) -> Option<String> {
    let mut value = text.to_owned();
    let response = render_variable_box(ui, draw, spec, &mut value);
    // A pick of the menu names the variable to insert
    let picked = render_variable_menu(draw, spec, &response);
    let inserted = picked
        .and_then(|i| spec.vars.get(i))
        .map(|var| insert_at_caret(ui.ctx(), response.id, &value, var.insert));
    edit_of(response.changed(), inserted, value)
}

/// The box itself: a line, or the multi-line editor.
fn render_variable_box(ui: &mut Ui, draw: &Draw<'_>, spec: &VarSpec<'_>, value: &mut String) -> Response {
    let id = wid(spec.parts);
    // The request data is an editor of several lines, everything else a single line
    if spec.multiline {
        text_area(
            ui,
            draw.theme,
            &TextAreaSpec {
                id: &id,
                label: spec.label,
                hint: "",
                rows: DATA_ROWS,
                read_only: false,
                mono: true,
                enabled: true,
                width: spec.width,
            },
            value,
        )
    } else {
        // A single-line variable field is monospace (`<VariableField mono>`)
        text_field_mono(
            ui,
            draw.theme,
            &TextFieldSpec {
                id: &id,
                label: spec.label,
                hint: "",
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: spec.width,
            },
            value,
        )
    }
}

/// The right-click menu of a box; returns the position of the variable picked.
fn render_variable_menu(draw: &Draw<'_>, spec: &VarSpec<'_>, response: &Response) -> Option<usize> {
    let menu_id = id_with(spec.parts, &["variables"]);
    let ids: Vec<String> = spec
        .vars
        .iter()
        .map(|v| id_with(spec.parts, &["var", v.key]))
        .collect();
    let labels: Vec<String> = spec.vars.iter().map(|v| draw.i18n.tr(v.label)).collect();
    // One item per variable: its label, with the text it inserts as the hint at the right
    let entries: Vec<MenuEntry<'_>> = ids
        .iter()
        .zip(&labels)
        .zip(spec.vars)
        .map(|((id, label), var)| {
            MenuEntry::Item(MenuItem {
                id,
                label,
                icon: None,
                shortcut: Some(var.insert),
                kind: MenuKind::Normal,
                enabled: true,
            })
        })
        .collect();
    context_menu(response, draw.theme, &menu_id, &entries)
}

/// The id of a part of a box: the box's words, then more.
fn id_with(parts: &[&str], more: &[&str]) -> String {
    let mut all = parts.to_vec();
    all.extend_from_slice(more);
    wid(&all)
}

/// The text with a variable placed over the box's selection (its caret; the end when it never had one).
fn insert_at_caret(ctx: &egui::Context, id: Id, text: &str, insert: &str) -> String {
    let range = egui::text_edit::TextEditState::load(ctx, id).and_then(|state| state.cursor.char_range());
    let (start, end) = caret_of(range, text.chars().count());
    insert_at(text, start, end, insert)
}
