//! Draws the custom uploader window (S-CU-01): the library on the left, the editor of the selected uploader on the right and the
//! status bar under both. Every `if` and `match` arm below is one `render_*` call; the rules are in `custom_logic`.
//!
//! Original: `CustomUploaderSettingsWindow.axaml`. Ported from: `$TS custom-uploader-settings.tsx` (`CustomUploaderSettings`,
//! `renderLibraryList`, `renderEditor`, `renderEditorHeader`).

use super::custom_logic::{count_text, empty_text, row_label, status_text, wid};
use super::custom_model::{Action, Draw, Local, Section};
use super::custom_overlays::render_overlays;
use super::custom_sections::render_section;
use egui::{RichText, Ui};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonVariant, IconButtonSpec, ListItem, StatusKind, TabSpec, TextFieldSpec, TextKind, button,
    empty_block, icon_button, list_box, panel_head, status_bar, status_icon, tabs, text_field,
};

/// Width of the library pane, in points.
const LIBRARY_W: f32 = 300.0;

/// Height kept under the list for the footer buttons, in points.
const FOOTER_H: f32 = 96.0;

/// Draws the whole window body and returns what the user did.
pub fn show_custom(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // The screen root of S-CU-01, so a test can tell the window is drawn
    a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, "s-cu-01");
    let mut actions = Vec::new();
    // The status bar goes first: a bottom panel has to exist before the panels that fill what is left
    egui::Panel::bottom("cu-status").show(ui, |ui| render_status(ui, draw));
    egui::Panel::left("cu-library")
        .exact_size(LIBRARY_W)
        .show(ui, |ui| actions.extend(render_library(ui, draw, local)));
    egui::CentralPanel::default().show(ui, |ui| actions.extend(render_editor_area(ui, draw, local)));
    actions.extend(render_overlays(&ui.ctx().clone(), draw, local));
    actions
}

/// The status bar: a check mark and the line.
fn render_status(ui: &mut Ui, draw: &Draw<'_>) {
    let text = status_text(draw.i18n, draw.status);
    ui.horizontal(|ui| {
        status_icon(
            ui,
            draw.theme,
            &wid(&["status", "icon"]),
            StatusKind::Success,
            &text,
        );
        status_bar(ui, draw.theme, &wid(&["status"]), &[&text]);
    });
}

// ---- Library ----

/// The pane: header, search, New and Import, the list and the footer.
fn render_library(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // Top to bottom: header, search, New and Import, the list, the footer buttons
    let mut actions = Vec::new();
    actions.extend(render_library_head(ui, draw));
    render_search(ui, draw, local);
    actions.extend(render_library_tools(ui, draw));
    actions.extend(render_library_list(ui, draw));
    actions.extend(render_library_footer(ui, draw));
    actions
}

/// "Uploader library", the count and the guide button.
fn render_library_head(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let title = draw.i18n.tr("cu-library");
    panel_head(ui, draw.theme, &wid(&["library"]), &title, |ui| {
        // Right to left: the guide button first, the count next to it
        let guide = render_guide(ui, draw);
        render_count(ui, draw);
        guide
    })
    .inner
}

/// The help button that opens the guide.
fn render_guide(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let pressed = icon_button(
        ui,
        draw.theme,
        &IconButtonSpec {
            id: &wid(&["guide"]),
            icon: Icon::CircleHelp,
            label: &draw.i18n.tr("cu-guide"),
            shortcut: None,
            variant: ButtonVariant::Default,
            active: false,
            enabled: true,
        },
    )
    .clicked();
    pressed.then_some(Action::Guide)
}

/// "12 uploaders", or "3 of 12" while the search filters.
fn render_count(ui: &mut Ui, draw: &Draw<'_>) {
    let text = count_text(
        draw.i18n,
        draw.library.items.len(),
        draw.shown.len(),
        draw.filtered,
    );
    let badge = ui.label(
        RichText::new(text)
            .size(12.0)
            .color(draw.theme.palette().text_secondary),
    );
    a11y::annotate(ui.ctx(), &badge, &wid(&["count"]));
}

/// The search box.
fn render_search(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) {
    let label = draw.i18n.tr("cu-search");
    text_field(
        ui,
        draw.theme,
        &TextFieldSpec {
            id: &wid(&["search"]),
            label: &label,
            hint: &label,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        },
        &mut local.search,
    );
}

/// New and Import.
fn render_library_tools(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    ui.horizontal(|ui| {
        // New is the main action of the pane
        let new = render_tool(ui, draw, "new", "cu-new", true, true);
        let import = render_tool(ui, draw, "import", "cu-import", false, true);
        let mut actions = Vec::new();
        actions.extend(new.then_some(Action::New));
        actions.extend(import.then_some(Action::Import));
        actions
    })
    .inner
}

/// A button of the pane; true when pressed.
fn render_tool(
    ui: &mut Ui,
    draw: &Draw<'_>,
    name: &str,
    label_key: &str,
    active: bool,
    enabled: bool,
) -> bool {
    button(
        ui,
        draw.theme,
        &wid(&[name]),
        &draw.i18n.tr(label_key),
        ButtonVariant::Default,
        active,
        enabled,
    )
    .clicked()
}

/// The list of uploaders, scrolling above the footer; the empty hint when nothing is listed.
fn render_library_list(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let height = (ui.available_height() - FOOTER_H).max(120.0);
    egui::ScrollArea::vertical()
        .max_height(height)
        .auto_shrink(false)
        .show(ui, |ui| render_items_or_hint(ui, draw))
        .inner
}

/// The rows, or the reason there are none.
fn render_items_or_hint(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    // Nothing to list: say why
    if draw.shown.is_empty() {
        return render_empty(ui, draw);
    }
    render_items(ui, draw)
}

/// "Create a custom uploader or import an .sxcu file." / "No uploaders match this search."
fn render_empty(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    empty_block(
        ui,
        draw.theme,
        &wid(&["empty"]),
        Icon::Braces,
        &empty_text(draw.i18n, !draw.library.items.is_empty()),
        "",
    );
    None
}

/// One row per uploader the search lets through; returns the pick.
fn render_items(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    // One list row per uploader the search lets through, selected by the one on show
    let ids: Vec<String> = draw
        .shown
        .iter()
        .map(|i| wid(&["item", &i.index.to_string()]))
        .collect();
    let labels: Vec<String> = draw.shown.iter().map(|i| row_label(i)).collect();
    let items: Vec<ListItem<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, label)| ListItem { id, label })
        .collect();
    let selected = draw.shown.iter().position(|i| Some(i.index) == draw.effective);
    let picked = list_box(
        ui,
        draw.theme,
        &wid(&["list"]),
        &draw.i18n.tr("cu-library"),
        &items,
        selected,
    );
    picked
        .and_then(|at| draw.shown.get(at))
        .map(|summary| Action::Select(summary.index))
}

/// Duplicate, Export and Remove of the selected uploader, then Export all and Clear all.
fn render_library_footer(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    actions.extend(render_selection_tools(ui, draw));
    actions.extend(render_bulk_tools(ui, draw));
    actions
}

/// The three icon buttons that work on the selected uploader.
fn render_selection_tools(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    ui.horizontal(|ui| {
        let has_pick = draw.effective.is_some();
        let duplicate = render_icon_tool(ui, draw, "duplicate", Icon::Copy, "cu-duplicate", has_pick);
        // Export always works: it says why when nothing is selected
        let export = render_icon_tool(ui, draw, "export", Icon::Upload, "cu-export", true);
        let remove = render_icon_tool(ui, draw, "remove", Icon::Trash2, "cu-remove", has_pick);
        let mut actions = Vec::new();
        actions.extend(duplicate.then_some(Action::Duplicate));
        actions.extend(export.then_some(Action::ExportSelected));
        actions.extend(remove.then_some(Action::Remove));
        actions
    })
    .inner
}

/// An icon button of the footer; true when pressed.
fn render_icon_tool(
    ui: &mut Ui,
    draw: &Draw<'_>,
    name: &str,
    icon: Icon,
    label_key: &str,
    enabled: bool,
) -> bool {
    icon_button(
        ui,
        draw.theme,
        &IconButtonSpec {
            id: &wid(&[name]),
            icon,
            label: &draw.i18n.tr(label_key),
            shortcut: None,
            variant: ButtonVariant::Default,
            active: false,
            enabled,
        },
    )
    .clicked()
}

/// Export all and Clear all (Clear all needs something to clear).
fn render_bulk_tools(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // Clear all needs something to clear; Export all always asks (an empty export writes nothing)
    ui.horizontal(|ui| {
        let has_any = !draw.library.items.is_empty();
        let export_all = render_tool(ui, draw, "export-all", "cu-export-all", false, true);
        // Deviation from `$TS`: Clear all is a danger button there, `ButtonVariant` has no danger look
        let clear = render_tool(ui, draw, "clear", "cu-clear-all", false, has_any);
        let mut actions = Vec::new();
        actions.extend(export_all.then_some(Action::ExportAll));
        actions.extend(clear.then_some(Action::ClearAsk));
        actions
    })
    .inner
}

// ---- Editor ----

/// The editor of the selected uploader, or the hint to select one.
fn render_editor_area(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // Nothing to edit: the original's hint
    if draw.item.is_none() {
        return render_select_hint(ui, draw);
    }
    render_editor(ui, draw, local)
}

/// "Select an uploader to edit".
fn render_select_hint(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    empty_block(
        ui,
        draw.theme,
        &wid(&["select", "hint"]),
        Icon::Braces,
        &draw.i18n.tr("cu-select-to-edit"),
        "",
    );
    Vec::new()
}

/// The header, the tabs and the tab on show.
fn render_editor(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // Header and tabs stay put, the tab on show scrolls
    let mut actions = Vec::new();
    render_editor_header(ui, draw);
    ui.add_space(8.0);
    actions.extend(render_tabs(ui, draw, local.section));
    ui.add_space(8.0);
    let section = local.section;
    actions.extend(
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| render_section(ui, draw, local, section))
            .inner,
    );
    actions
}

/// The title and the host of the selected uploader.
fn render_editor_header(ui: &mut Ui, draw: &Draw<'_>) {
    // The title and the host of the uploader on show, each readable by its id
    let (title, host) = header_texts(draw);
    ui.horizontal(|ui| {
        ui.add(Icon::Braces.image(20.0).tint(draw.theme.accent.start));
        ui.vertical(|ui| {
            let line = ui.label(RichText::new(title).size(16.0).strong());
            a11y::annotate(ui.ctx(), &line, &wid(&["editor", "title"]));
            let host_line = ui.label(
                RichText::new(host)
                    .size(12.0)
                    .color(draw.theme.palette().text_secondary),
            );
            a11y::annotate(ui.ctx(), &host_line, &wid(&["editor", "host"]));
        });
    });
}

/// The title and the host of the uploader on show.
fn header_texts(draw: &Draw<'_>) -> (String, String) {
    draw.summary
        .map(|s| (s.title.clone(), s.host.clone()))
        .unwrap_or_default()
}

/// The Overview / Request / Body / Response / Test tabs; returns the tab the user chose.
fn render_tabs(ui: &mut Ui, draw: &Draw<'_>, section: Section) -> Option<Action> {
    // One tab per section; the response names the one the user chose
    let ids: Vec<String> = Section::ALL.iter().map(|s| wid(&["tab", s.key()])).collect();
    let labels: Vec<String> = Section::ALL.iter().map(|s| draw.i18n.tr(s.label())).collect();
    let specs: Vec<TabSpec<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, label)| TabSpec {
            id,
            label,
            enabled: true,
        })
        .collect();
    let mut at = section.index();
    let changed = tabs(
        ui,
        draw.theme,
        &wid(&["tab"]),
        &draw.i18n.tr("cu-sections"),
        &specs,
        &mut at,
    );
    tab_action(changed, at)
}

/// The action of a tab choice, when the tabs changed.
fn tab_action(changed: bool, at: usize) -> Option<Action> {
    // Nothing changed: the tab stays
    if !changed {
        return None;
    }
    Section::ALL.get(at).map(|s| Action::Section(*s))
}
