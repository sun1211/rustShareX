//! Drawing of the browser window. Each function draws one part and returns what the user did this frame; the decisions live
//! in `logic`, so every branch here is one `render_*` call.
//!
//! Original: `RemoteStorageBrowserWindow.axaml`. Ported from: `$TS packages/ui-dom/src/tools/remote-storage/*.tsx`.

use super::logic::{Action, Status, date_text, is_enabled};
use crate::model::{BrowserColumn, RemoteItem, format_size};
use crate::service::ProviderInfo;
use egui::{Align, Layout, RichText, Sense, Ui, Vec2};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, ConfirmSpec, MenuEntry, MenuItem, MenuKind, OverlayCardSpec, SelectOption,
    SelectSpec, TextFieldSpec, TextKind, TileTone, button, confirm_dialog, context_menu, empty_block,
    overlay_card, select, text_field,
};

/// Height of one list row in points.
const ROW_HEIGHT: f32 = 26.0;
/// Width of the size column in points.
const SIZE_WIDTH: f32 = 90.0;
/// Width of the date column in points.
const DATE_WIDTH: f32 = 150.0;

/// What a frame of any part reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// The id of a widget: `s-rs-<parts…>`.
fn wid(parts: &[&str]) -> String {
    let mut all = vec!["rs"];
    all.extend_from_slice(parts);
    a11y::make_id(&all)
}

/// The folder text of the location row: the root shows a slash.
fn get_location(path: &str) -> &str {
    // An empty path is the server root
    if path.is_empty() { "/" } else { path }
}

/// Up works when there is a parent and no call is running.
fn is_up_enabled(can_up: bool, busy: bool) -> bool {
    can_up && !busy
}

/// A plain button.
fn press(ui: &mut Ui, draw: &Draw<'_>, parts: &[&str], key: &str, enabled: bool) -> bool {
    button(
        ui,
        draw.theme,
        &wid(parts),
        &draw.i18n.tr(key),
        ButtonVariant::Default,
        false,
        enabled,
    )
    .clicked()
}

/// A footer button: `(label key, primary)`; true when pressed.
fn press_with(ui: &mut Ui, draw: &Draw<'_>, parts: &[&str], (key, primary): (&str, bool)) -> bool {
    button(
        ui,
        draw.theme,
        &wid(parts),
        &draw.i18n.tr(key),
        ButtonVariant::Default,
        primary,
        true,
    )
    .clicked()
}

/// What the top rows asked for.
#[derive(Default)]
pub struct TopEvents {
    /// The index of the provider picked.
    pub provider: Option<usize>,
    /// Create folder or Upload.
    pub action: Option<Action>,
    /// Up.
    pub up: bool,
    /// Refresh.
    pub refresh: bool,
    /// The search text changed.
    pub searched: bool,
}

/// The provider row: the combo and the toolbar buttons.
pub fn render_provider_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    providers: &[ProviderInfo],
    current: usize,
    busy: bool,
    events: &mut TopEvents,
) {
    ui.horizontal(|ui| {
        let options: Vec<SelectOption<'_>> = providers
            .iter()
            .map(|p| SelectOption {
                label: &p.label,
                enabled: true,
            })
            .collect();
        let label = draw.i18n.tr("rs-provider");
        let spec = SelectSpec {
            id: &wid(&["provider"]),
            label: &label,
            options: &options,
            placeholder: &label,
            // The combo is disabled while a call runs
            enabled: !busy && !providers.is_empty(),
            width: 320.0,
        };
        let mut index = Some(current);
        // A pick of another provider is reported by its index
        if select(ui, draw.theme, &spec, &mut index).changed() {
            events.provider = index;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // The upload button sits at the right of the toolbar
            if press(ui, draw, &["upload"], "rs-upload", !busy) {
                events.action = Some(Action::Upload);
            }
            // Create folder comes next to it
            if press(ui, draw, &["create"], "rs-create-folder", !busy) {
                events.action = Some(Action::CreateFolder);
            }
        });
    });
}

/// The location row: the path, Up, Refresh and the search box.
pub fn render_location_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    path: &str,
    can_up: bool,
    busy: bool,
    search: &mut String,
    events: &mut TopEvents,
) {
    // The location row: label, path, Up, Refresh, then the search box
    ui.horizontal(|ui| {
        ui.label(RichText::new(draw.i18n.tr("rs-location")).color(draw.theme.palette().text_secondary));
        ui.label(RichText::new(get_location(path)).monospace());
        events.up = press(ui, draw, &["up"], "rs-up", is_up_enabled(can_up, busy));
        events.refresh = press(ui, draw, &["refresh"], "rs-refresh", !busy);
        let label = draw.i18n.tr("rs-search");
        let spec = TextFieldSpec {
            id: &wid(&["search"]),
            label: &label,
            hint: &label,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 260.0,
        };
        events.searched = text_field(ui, draw.theme, &spec, search).changed();
    });
}

/// The column headers; the clicked column, if any.
pub fn render_header(ui: &mut Ui, draw: &Draw<'_>, sort: (BrowserColumn, bool)) -> Option<BrowserColumn> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        // One button per column, with the direction arrow on the sorted one
        for (column, part, key, width) in [
            (
                BrowserColumn::Name,
                "name",
                "rs-col-name",
                ui.available_width() - SIZE_WIDTH - DATE_WIDTH - 24.0,
            ),
            (BrowserColumn::Size, "size", "rs-col-size", SIZE_WIDTH),
            (BrowserColumn::Modified, "modified", "rs-col-modified", DATE_WIDTH),
        ] {
            // The sorted column shows its direction
            let arrow = if sort.0 != column {
                ""
            } else if sort.1 {
                " ▲"
            } else {
                " ▼"
            };
            let text = format!("{}{arrow}", draw.i18n.tr(key));
            ui.allocate_ui(Vec2::new(width.max(60.0), ROW_HEIGHT), |ui| {
                // A click on a header reports the column
                if button(
                    ui,
                    draw.theme,
                    &wid(&["col", part]),
                    &text,
                    ButtonVariant::Default,
                    false,
                    true,
                )
                .clicked()
                {
                    clicked = Some(column);
                }
            });
        }
    });
    clicked
}

/// What the rows asked for.
#[derive(Default)]
pub struct RowEvents {
    /// A click on a row.
    pub clicked: Option<usize>,
    /// A double click.
    pub opened: Option<usize>,
    /// A right click, which selects the row first.
    pub secondary: Option<usize>,
    /// The menu entry that was picked.
    pub menu: Option<Action>,
}

/// One menu entry as the list draws it: the action, its translated text, its widget id and whether it works on the row.
pub type MenuLabel = (Action, String, String, bool);

/// The menu entries with the translated text.
fn menu_entries<'a>(labels: &'a [MenuLabel]) -> (Vec<MenuEntry<'a>>, Vec<Option<Action>>) {
    let mut entries = Vec::new();
    let mut map = Vec::new();
    let mut last = None;
    // A divider goes between two groups
    for (action, label, id, enabled) in labels {
        // A new group starts after a divider
        if last.is_some_and(|g| g != action.group()) {
            entries.push(MenuEntry::Separator);
            map.push(None);
        }
        last = Some(action.group());
        entries.push(MenuEntry::Item(MenuItem {
            id,
            label,
            icon: None,
            shortcut: None,
            kind: MenuKind::Normal,
            // An entry the row cannot use (View on a text file) is listed but greyed out
            enabled: *enabled,
        }));
        map.push(Some(*action));
    }
    (entries, map)
}

/// The translated menu of one row (`None` is the empty area).
pub fn menu_labels(draw: &Draw<'_>, actions: &[Action], item: Option<&RemoteItem>) -> Vec<MenuLabel> {
    actions
        .iter()
        .map(|a| {
            (
                *a,
                draw.i18n.tr(a.label_key()),
                wid(&["act", a.id()]),
                is_enabled(*a, item),
            )
        })
        .collect()
}

/// The list of entries; `menu` gives the entries of a row (`None` is the empty area).
pub fn render_rows(
    ui: &mut Ui,
    draw: &Draw<'_>,
    items: &[RemoteItem],
    selected: Option<usize>,
    menu: &dyn Fn(Option<usize>) -> Vec<MenuLabel>,
) -> RowEvents {
    let mut events = RowEvents::default();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // One row per item
            for (index, item) in items.iter().enumerate() {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
                let id = wid(&["row", &index.to_string()]);
                a11y::annotate(ui.ctx(), &response, &id);
                // The selected row has its own background
                if selected == Some(index) {
                    ui.painter()
                        .rect_filled(rect, 2.0, draw.theme.palette().control_pressed);
                }
                let mut inner = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                // A click selects the row
                let icon = if item.is_directory {
                    Icon::Folder
                } else {
                    Icon::File
                };
                sx_ui_kit::icons::show(&mut inner, icon, 16.0, draw.theme.palette().text_secondary);
                inner.allocate_ui(
                    Vec2::new(
                        (rect.width() - SIZE_WIDTH - DATE_WIDTH - 40.0).max(60.0),
                        ROW_HEIGHT,
                    ),
                    |ui| {
                        // A selectable label (egui's default) would take the clicks meant for the row
                        ui.add(egui::Label::new(&item.name).selectable(false));
                    },
                );
                inner.allocate_ui(Vec2::new(SIZE_WIDTH, ROW_HEIGHT), |ui| {
                    ui.add(
                        egui::Label::new(item.size.map(format_size).unwrap_or_default()).selectable(false),
                    );
                });
                inner.add(egui::Label::new(date_text(item.modified_ms)).selectable(false));
                // The pointer's work on the row
                if response.clicked() {
                    events.clicked = Some(index);
                }
                // A double click opens a folder
                if response.double_clicked() {
                    events.opened = Some(index);
                }
                // A right click selects the row and opens its menu
                if response.secondary_clicked() {
                    events.secondary = Some(index);
                }
                let labels = menu(Some(index));
                let (entries, map) = menu_entries(&labels);
                let picked = context_menu(&response, draw.theme, &wid(&["menu"]), &entries);
                events.menu = events.menu.or(picked.and_then(|i| map.get(i).copied().flatten()));
            }
            // The empty area below the rows offers its own menu
            let rest = ui.allocate_response(
                Vec2::new(ui.available_width(), ui.available_height().max(1.0)),
                Sense::click(),
            );
            let labels = menu(None);
            let (entries, map) = menu_entries(&labels);
            let picked = context_menu(&rest, draw.theme, &wid(&["menu", "area"]), &entries);
            events.menu = events.menu.or(picked.and_then(|i| map.get(i).copied().flatten()));
        });
    events
}

/// The empty text of a folder with no entries, or no match.
pub fn render_empty(ui: &mut Ui, draw: &Draw<'_>, filtered: bool, no_providers: bool) {
    // Three texts: nothing set up, nothing matches, nothing inside
    let key = if no_providers {
        "rs-no-providers"
    } else if filtered {
        "rs-no-match"
    } else {
        "rs-empty"
    };
    empty_block(
        ui,
        draw.theme,
        &wid(&["empty"]),
        Icon::Folder,
        &draw.i18n.tr(key),
        "",
    );
}

/// The drop overlay while files hover over the window.
pub fn render_drop(ui: &mut Ui, draw: &Draw<'_>) {
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, 4.0, draw.theme.palette().scrim_soft);
    ui.put(
        rect,
        egui::Label::new(RichText::new(draw.i18n.tr("rs-drop")).strong().size(16.0)),
    );
}

/// The status bar.
pub fn render_status(ui: &mut Ui, draw: &Draw<'_>, status: &Status) {
    // One text per status
    let text = match status {
        Status::Loading => draw.i18n.tr("rs-loading"),
        Status::Error(text) | Status::Note(text) => text.clone(),
        Status::Summary {
            files,
            folders,
            total,
        } => draw.i18n.tr_args(
            "rs-summary",
            &[
                ("files", MessageArg::Int(i64::try_from(*files).unwrap_or(0))),
                ("folders", MessageArg::Int(i64::try_from(*folders).unwrap_or(0))),
                ("total", MessageArg::Text(total.clone())),
            ],
            None,
        ),
    };
    // A failure is drawn in the error colour
    let color = if matches!(status, Status::Error(_)) {
        draw.theme.palette().error
    } else {
        draw.theme.palette().text_secondary
    };
    ui.label(RichText::new(text).color(color));
}

/// A prompt with one text box (`history/modals.tsx` `PromptModal`): 460 wide, the accent `pencil` tile with the title, the box, and
/// Cancel then the primary OK; `Some(true)` is OK, `Some(false)` cancel (Escape, a scrim press and the Cancel button too).
pub fn render_text_prompt(
    ui: &mut Ui,
    draw: &Draw<'_>,
    part: &str,
    title_key: &str,
    text: &mut String,
) -> Option<bool> {
    let title = draw.i18n.tr(title_key);
    let spec = OverlayCardSpec {
        id: &wid(&["prompt", part]),
        title: &title,
        width: 460.0,
        icon: Icon::Pencil,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: true,
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_prompt_input(ui, draw, (part, &title), text),
        |ui, _| render_prompt_footer(ui, draw, part),
    );
    // Enter in the box confirms; otherwise the footer answers; dismissing the card cancels
    if outcome.body {
        Some(true)
    } else if outcome.foot.is_some() {
        outcome.foot
    } else {
        outcome.cancelled.then_some(false)
    }
}

/// The text box of the prompt; true when Enter ended the line edit.
fn render_prompt_input(ui: &mut Ui, draw: &Draw<'_>, (part, title): (&str, &str), text: &mut String) -> bool {
    let field = TextFieldSpec {
        id: &wid(&["prompt", part, "input"]),
        label: title,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: ui.available_width(),
    };
    let response = text_field(ui, draw.theme, &field, text);
    // Enter ends the line edit and takes its focus; this is read before the focus request below, which would give the
    // focus back at once and hide that the box lost it
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    // The box takes the focus on open
    response.request_focus();
    entered
}

/// The footer of the prompt: Cancel then the primary OK, laid out right to left; `Some(true)` for OK, `Some(false)` for Cancel.
fn render_prompt_footer(ui: &mut Ui, draw: &Draw<'_>, part: &str) -> Option<bool> {
    let mut answer = None;
    // The right-most button is added first
    if press_with(ui, draw, &["prompt", part, "ok"], ("rs-ok", true)) {
        answer = Some(true);
    }
    // Cancel keeps the folder as it was
    if press_with(ui, draw, &["prompt", part, "cancel"], ("rs-cancel", false)) {
        answer = Some(false);
    }
    answer
}

/// The delete question; `Some(true)` confirms.
pub fn render_delete_prompt(ui: &mut Ui, draw: &Draw<'_>, key: &str, name: &str) -> Option<bool> {
    // The question has a title, a message and two buttons
    let title = draw.i18n.tr("rs-delete-title");
    let message = draw
        .i18n
        .tr_args(key, &[("name", MessageArg::Text(name.to_owned()))], None);
    let confirm = draw.i18n.tr("rs-delete-confirm");
    let cancel = draw.i18n.tr("rs-cancel");
    // `PromptModal` without a text box (`history/modals.tsx`): 460 wide, the accent `pencil` tile, a muted message, Cancel then the
    // primary confirm button, Escape answers Cancel
    let buttons = [
        ConfirmButton {
            id: &wid(&["prompt", "delete", "cancel"]),
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: &wid(&["prompt", "delete", "ok"]),
            label: &confirm,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    let spec = ConfirmSpec {
        id: &wid(&["prompt", "delete"]),
        title: &title,
        message: &message,
        icon: Icon::Pencil,
        tone: TileTone::Accent,
        width: 460.0,
        size: 13.0,
        muted: true,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    // The second button confirms
    confirm_dialog(ui.ctx(), draw.theme, &spec).map(|i| i == 1)
}
