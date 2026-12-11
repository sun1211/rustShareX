//! The list cards of a destination page: a list of objects with Add / Duplicate / Remove and the details of the selected one (FTP
//! accounts, shared folders), and the picked-folder row with the folder browser of OneDrive, Box and MEGA.
//!
//! Original: the list and folder cards of `DestinationSettingsPageBuilder`. Ported from: `$TS editors.tsx` (`ObjectListEditor`,
//! `SelectedFolderEditor`, `FolderBrowser`).

use super::logic::{
    browsable, browser_status, cid, clamp_selected, folder_name, item_label, read_at, with_member,
};
use super::model::{Action, Browser, Draw, ListOp, Local, Step};
use super::render::{render_field, render_row};
use super::render_service::render_message;
use crate::mega::Folder;
use crate::page_model::{Control, class_field_controls};
use egui::Ui;
use serde_json::Value;
use sx_contracts::message::MessageArg;
use sx_ui_kit::widgets::{ButtonVariant, ListItem, button, list_box, list_box_opening};

/// Width of a list box in points.
const LIST_W: f32 = 200.0;
/// Height of a list box in points.
const LIST_H: f32 = 170.0;

/// A small button of the card.
fn press(ui: &mut Ui, draw: &Draw<'_>, id: &str, key: &str, enabled: bool) -> bool {
    button(
        ui,
        draw.theme,
        id,
        &draw.i18n.tr(key),
        ButtonVariant::Default,
        false,
        enabled,
    )
    .clicked()
}

/// A list of objects: the rows, the details of the selected item, then Add / Duplicate / Remove.
pub fn render_list(
    ui: &mut Ui,
    draw: &Draw<'_>,
    local: &mut Local,
    control: &Control,
    class: &'static str,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let path = control.path.clone().unwrap_or_default();
    let items: Vec<Value> = read_at(draw.config, &path)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let at = clamp_selected(local.lists.get(&control.id).copied().unwrap_or(0), items.len());
    ui.horizontal_top(|ui| {
        let picked = render_rows(ui, draw, control, &items, at);
        // A click on a row selects it
        if let Some(index) = picked {
            local.lists.insert(control.id.clone(), index);
        }
        actions.extend(render_details(ui, draw, control, class, &path, &items, at));
    });
    actions.extend(render_list_buttons(ui, draw, control, class, &path, &items, at));
    actions
}

/// The rows of a list as a list box; returns the index of a clicked row.
fn render_rows(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    items: &[Value],
    at: Option<usize>,
) -> Option<usize> {
    // One stable id per row: the list's id and the row's position
    let ids: Vec<String> = (0..items.len())
        .map(|i| cid(&["list", "item"], &format!("{}-{i}", control.id)))
        .collect();
    let labels: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(i, item)| item_label(item, i))
        .collect();
    let rows: Vec<ListItem<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, label)| ListItem { id, label })
        .collect();
    ui.allocate_ui(egui::vec2(LIST_W, LIST_H), |ui| {
        list_box(
            ui,
            draw.theme,
            &cid(&["list"], &control.id),
            &control.label,
            &rows,
            at,
        )
    })
    .inner
}

/// The fields of the selected item; a change writes the whole list with that member replaced.
fn render_details(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    class: &'static str,
    path: &str,
    items: &[Value],
    at: Option<usize>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    // Nothing selected: no details
    if let Some((index, item)) = at.and_then(|i| items.get(i).map(|item| (i, item))) {
        ui.vertical(|ui| {
            ui.set_min_width(360.0);
            // One field control per member of the item's class
            for field in class_field_controls(class, &control.id) {
                let member = field.path.clone().unwrap_or_default();
                let changed = render_field(ui, draw, &field, item.get(&member));
                // A changed member goes back into the list
                actions.extend(
                    changed.map(|v| Action::Set(path.to_owned(), with_member(items, index, &member, v))),
                );
            }
        });
    }
    actions
}

/// Add, Duplicate and Remove under the list.
fn render_list_buttons(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    class: &'static str,
    path: &str,
    items: &[Value],
    at: Option<usize>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        let list = |op| Action::List {
            path: path.to_owned(),
            class,
            op,
            items: items.to_vec(),
        };
        let add = press(
            ui,
            draw,
            &cid(&["list", "add"], &control.id),
            "dest-list-add",
            true,
        );
        actions.extend(add.then(|| list(ListOp::Add)));
        // Duplicate and Remove act on the selected item
        let duplicate = press(
            ui,
            draw,
            &cid(&["list", "duplicate"], &control.id),
            "dest-list-duplicate",
            at.is_some(),
        );
        actions.extend(at.filter(|_| duplicate).map(|i| list(ListOp::Duplicate(i))));
        let remove = press(
            ui,
            draw,
            &cid(&["list", "remove"], &control.id),
            "dest-list-remove",
            at.is_some(),
        );
        actions.extend(at.filter(|_| remove).map(|i| list(ListOp::Remove(i))));
    });
    actions
}

/// The picked-folder row (name and reset) and, for OneDrive, Box and MEGA, the folder browser.
pub fn render_folder(
    ui: &mut Ui,
    draw: &Draw<'_>,
    local: &mut Local,
    control: &Control,
    class: &'static str,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let path = control.path.clone().unwrap_or_default();
    let name = read_at(draw.config, &path).and_then(folder_name);
    let shown = name.map_or_else(|| draw.i18n.tr("dest-folder-root"), str::to_owned);
    render_row(ui, draw, &draw.i18n.tr("dest-folder-selected"), |ui| {
        ui.label(shown)
            .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, "folder"))
    });
    // Use root folder writes the class default back
    let reset = press(
        ui,
        draw,
        &cid(&["folder", "reset"], &control.id),
        "dest-folder-reset",
        name.is_some(),
    );
    actions.extend(reset.then(|| Action::ResetFolder {
        path: path.clone(),
        class,
    }));
    // Only the services whose original page browses folders get the browser
    if let Some(service) = browsable(class) {
        actions.extend(render_browser(ui, draw, local, control, (class, service, &path)));
    }
    actions
}

/// The folder list with Refresh / Open folder / Back / Root folder and its status line.
fn render_browser(
    ui: &mut Ui,
    draw: &Draw<'_>,
    local: &mut Local,
    control: &Control,
    (class, service, path): (&'static str, &'static str, &str),
) -> Vec<Action> {
    let mut actions = Vec::new();
    // One browser per service, created on first use
    let state = local.browsers.entry(service.to_owned()).or_default();
    // The list first (a click picks, a double click also goes in), then the buttons and the status line
    let (picked, opened) = render_folders(ui, draw, control, state);
    actions.extend(picked.map(|folder| Action::PickFolder {
        path: path.to_owned(),
        class,
        folder,
    }));
    // The double click comes after the pick, so Open folder finds the folder highlighted
    actions.extend(opened.then_some(Action::Browse(service, Step::Open)));
    actions.extend(render_browser_buttons(ui, draw, control, state, service));
    render_browser_status(ui, draw, control, state);
    actions
}

/// The loaded folders as a list box; returns the folder a click picked and whether a double click opens it.
fn render_folders(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    state: &Browser,
) -> (Option<Folder>, bool) {
    // The rows are the loaded folders (none before the first Refresh), each with its own id
    let items = state.items.clone().unwrap_or_default();
    let ids: Vec<String> = items
        .iter()
        .map(|f| cid(&["browser", "item"], &format!("{}-{}", control.id, f.id)))
        .collect();
    let rows: Vec<ListItem<'_>> = ids
        .iter()
        .zip(&items)
        .map(|(id, f)| ListItem { id, label: &f.name })
        .collect();
    let highlighted = items
        .iter()
        .position(|f| state.highlighted.as_deref() == Some(f.id.as_str()));
    let label = draw.i18n.tr("dest-folder-folders");
    let out = ui
        .scope(|ui| {
            ui.set_min_height(110.0);
            list_box_opening(
                ui,
                draw.theme,
                &cid(&["browser"], &control.id),
                &label,
                &rows,
                highlighted,
            )
        })
        .inner;
    // A double click always comes with the click that picks the row
    (
        out.selected.and_then(|i| items.get(i).cloned()),
        out.opened.is_some(),
    )
}

/// Refresh, Open folder, Back and Root folder.
fn render_browser_buttons(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    state: &Browser,
    service: &'static str,
) -> Vec<Action> {
    let mut actions = Vec::new();
    // Back and Root folder only work below the root
    let at_root = state.path.is_empty();
    // One button per move; each press is reported as the move
    ui.horizontal(|ui| {
        let refresh = press(
            ui,
            draw,
            &cid(&["browser", "refresh"], &control.id),
            "dest-folder-refresh",
            true,
        );
        actions.extend(refresh.then_some(Action::Browse(service, Step::Refresh)));
        let open = press(
            ui,
            draw,
            &cid(&["browser", "open"], &control.id),
            "dest-folder-open",
            state.highlighted.is_some(),
        );
        actions.extend(open.then_some(Action::Browse(service, Step::Open)));
        let back = press(
            ui,
            draw,
            &cid(&["browser", "back"], &control.id),
            "dest-folder-back",
            !at_root,
        );
        actions.extend(back.then_some(Action::Browse(service, Step::Back)));
        let root = press(
            ui,
            draw,
            &cid(&["browser", "root"], &control.id),
            "dest-folder-root",
            !at_root,
        );
        actions.extend(root.then_some(Action::Browse(service, Step::Root)));
    });
    actions
}

/// The browser's status line: the failure, "Select Refresh to load folders", "No child folders" or the count.
fn render_browser_status(ui: &mut Ui, draw: &Draw<'_>, control: &Control, state: &Browser) {
    // A failure says why; otherwise the status text
    render_message(
        ui,
        draw,
        &cid(&["browser", "status"], &control.id),
        &state.message,
    );
    // The status text follows unless the last listing failed
    if let Some(text) = status_text(draw, state) {
        ui.label(
            egui::RichText::new(text)
                .small()
                .color(draw.theme.palette().text_secondary),
        );
    }
}

/// The text of the browser's status line, `None` while a failure is shown instead.
fn status_text(draw: &Draw<'_>, state: &Browser) -> Option<String> {
    let (key, count) = browser_status(state.items.as_deref(), &state.message)?;
    Some(draw.i18n.tr_args(
        key,
        &[("count", MessageArg::Int(count.unwrap_or(0) as i64))],
        None,
    ))
}
