//! Draws the hotkey window: the toolbar, one row per workflow, the job menu and the reset confirmation.
//!
//! Original: `HotkeySettingsControl`. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/hotkey-settings.tsx`. Every
//! `if` and `match` arm below is one `render_*` call; the rules are in `hotkey_state` and `hotkey_rows`.
use super::hotkey_rows::{HotkeyRow, RowStatus};
use super::hotkey_state::{HotkeyAction, HotkeyState};
use super::job_picker::{JobCategory, get_job_icon, get_job_name};
use egui::{Align, Color32, Layout, Margin, Rect, Sense, Ui, UiBuilder, Vec2, WidgetInfo, accesskit};
use sx_hotkeys_model::RecorderKeyEvent;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, make_id, set_selected, set_value};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ChoiceSpec, ConfirmButton, ConfirmSpec, IconButtonSpec, KeysSpec, TileTone,
    button, button_ex, choice_button, confirm_dialog, empty_block, icon_button_sized, keys_button,
    list_row_surface,
};

/// The height of a toolbar button (`.btn.sm`).
const TOOL_H: f32 = 28.0;
/// The padding of the toolbar (`.toolbar { padding: 6px 10px }`) and the gap between its buttons.
const TOOLBAR_PAD: Margin = Margin::symmetric(10, 6);
/// The space between two toolbar buttons.
const TOOL_GAP: f32 = 4.0;
/// The height of a row (`padding: 6px 10px; min-height: 44px` around a 34 px button) and the space between rows.
const ROW_H: f32 = 46.0;
/// The space between two rows.
const ROW_GAP: f32 = 2.0;
/// The padding inside a row and around the list.
const ROW_PAD: Vec2 = Vec2::new(10.0, 6.0);
/// The padding around the list (`.p12`).
const LIST_PAD: f32 = 12.0;
/// The space between the parts of a row.
const PART_GAP: f32 = 10.0;
/// The widths of the job button, the key button and the status cell.
const JOB_W: f32 = 230.0;
/// The width of the key button.
const KEY_W: f32 = 210.0;
/// The side of the status cell.
const STATUS_W: f32 = 28.0;
/// The line of the column headers and the space between them and the list (`.caption`: 11 px / 600).
const HEADER_H: f32 = 14.0;
/// Letter spacing of a caption (`letter-spacing: .06em` of 11 px).
const CAPTION_SPACING: f32 = 0.66;

/// What one frame of the window reads.
pub struct HotkeyDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The rows of the list.
    pub rows: &'a [HotkeyRow],
    /// The window's memory.
    pub state: &'a HotkeyState,
    /// The job categories of the menu.
    pub categories: &'a [JobCategory],
    /// Whether a job can run here (a job that cannot is listed but disabled).
    pub job_enabled: &'a dyn Fn(&str) -> bool,
    /// The hotkeys are switched on.
    pub hotkeys_enabled: bool,
}

/// Draws the whole window body and returns what the user did.
pub fn show_hotkeys(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Vec<HotkeyAction> {
    let mut actions = Vec::new();
    // Key presses come first: Esc also drops the focus, which must not end the recording before the key is read
    actions.extend(
        draw.state
            .recording
            .map(|_| render_recorder(ui))
            .into_iter()
            .flatten(),
    );
    ui.scope(|ui| {
        // The toolbar, the headers and the list space themselves
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        actions.extend(render_toolbar(ui, draw));
        // The banner shows only while the hotkeys are off
        actions.extend((!draw.hotkeys_enabled).then(|| render_banner(ui, draw)).flatten());
        render_header(ui, draw);
        actions.extend(render_list(ui, draw));
        // An empty list says how to start
        draw.rows.is_empty().then(|| render_empty(ui, draw));
    });
    actions.extend(
        draw.state
            .confirm_reset
            .then(|| render_confirm(ui, draw))
            .flatten(),
    );
    actions
}

/// The message of an empty list.
fn render_empty(ui: &mut Ui, draw: &HotkeyDraw<'_>) {
    empty_block(
        ui,
        draw.theme,
        &make_id(&["hotkeys", "empty"]),
        Icon::Keyboard,
        &draw.i18n.tr("wf-hk-empty"),
        "",
    );
}

/// The "hotkeys are off" banner with its button.
fn render_banner(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Option<HotkeyAction> {
    // The button is shown next to the text and reports a click
    let mut action = None;
    egui::Frame::new().inner_margin(LIST_PAD).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = PART_GAP;
            ui.label(draw.i18n.tr("wf-hk-disabled"));
            let on = button(
                ui,
                draw.theme,
                &make_id(&["hotkeys", "enable"]),
                &draw.i18n.tr("wf-hk-enable"),
                ButtonVariant::Default,
                false,
                true,
            )
            .clicked();
            action = on.then_some(HotkeyAction::EnableHotkeys);
        });
    });
    action
}

/// One button of the toolbar: its id, label key, glyph, whether it reacts and what it does.
struct Tool {
    id: &'static str,
    key: &'static str,
    icon: Icon,
    enabled: bool,
    action: HotkeyAction,
}

/// The toolbar: Add and Reset always work; the others need a chosen row, the arrows also somewhere to go (`$TS` `canMove`).
fn render_toolbar(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Vec<HotkeyAction> {
    let has = draw.state.selected.is_some_and(|i| i < draw.rows.len());
    let can_move = has && draw.rows.len() > 1;
    let tool = |id, key, icon, enabled, action| Tool {
        id,
        key,
        icon,
        enabled,
        action,
    };
    let texts = [
        tool("add", "wf-hk-add", Icon::Plus, true, HotkeyAction::Add),
        tool("remove", "wf-hk-remove", Icon::Trash2, has, HotkeyAction::Remove),
        tool("edit", "wf-hk-edit", Icon::Pencil, has, HotkeyAction::EditTask),
        tool(
            "duplicate",
            "wf-hk-duplicate",
            Icon::Copy,
            has,
            HotkeyAction::Duplicate,
        ),
    ];
    let arrows = [
        tool("up", "wf-hk-up", Icon::ArrowUp, can_move, HotkeyAction::MoveUp),
        tool(
            "down",
            "wf-hk-down",
            Icon::ArrowDown,
            can_move,
            HotkeyAction::MoveDown,
        ),
    ];
    let reset = tool(
        "reset",
        "wf-hk-reset",
        Icon::RotateCcw,
        true,
        HotkeyAction::AskReset,
    );
    let mut actions = Vec::new();
    let fill = draw.theme.palette().bg_toolbar;
    egui::Frame::new()
        .fill(fill)
        .inner_margin(TOOLBAR_PAD)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // The row takes its height from this before it lays its first button
            ui.spacing_mut().interact_size.y = TOOL_H;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = TOOL_GAP;
                // The buttons with text first
                for tool in texts {
                    actions.extend(render_tool(ui, draw, tool));
                }
                // Then the two arrows
                for arrow in arrows {
                    actions.extend(render_arrow(ui, draw, arrow));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    actions.extend(render_tool(ui, draw, reset));
                });
            });
        });
    // `.toolbar { border-bottom: 1px }`
    let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, draw.theme.palette().border);
    actions
}

/// A toolbar button with its glyph and text.
fn render_tool(ui: &mut Ui, draw: &HotkeyDraw<'_>, tool: Tool) -> Option<HotkeyAction> {
    let spec = ButtonSpec {
        id: &make_id(&["hotkeys", tool.id]),
        label: &draw.i18n.tr(tool.key),
        icon: Some(tool.icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: tool.enabled,
        height: TOOL_H,
    };
    button_ex(ui, draw.theme, &spec).clicked().then_some(tool.action)
}

/// A toolbar button that is a glyph only (the arrows).
fn render_arrow(ui: &mut Ui, draw: &HotkeyDraw<'_>, tool: Tool) -> Option<HotkeyAction> {
    let spec = IconButtonSpec {
        id: &make_id(&["hotkeys", tool.id]),
        icon: tool.icon,
        label: &draw.i18n.tr(tool.key),
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: tool.enabled,
    };
    icon_button_sized(ui, draw.theme, &spec, TOOL_H)
        .clicked()
        .then_some(tool.action)
}

/// The column headers "TASK" and "HOTKEY", 12 px under the toolbar and over the list.
fn render_header(ui: &mut Ui, draw: &HotkeyDraw<'_>) {
    ui.add_space(LIST_PAD);
    ui.scope(|ui| {
        // The row is as high as the caption's line
        ui.spacing_mut().interact_size.y = HEADER_H;
        ui.horizontal(|ui| {
            // `.px16`, the job column, then the gap and the 34 px of the pencil's place
            ui.add_space(16.0);
            render_caption(ui, draw, "wf-hk-col-task", JOB_W);
            ui.add_space(PART_GAP + 34.0);
            render_caption(ui, draw, "wf-hk-col-hotkey", KEY_W);
        });
    });
}

/// One column header in a room of `width`.
fn render_caption(ui: &mut Ui, draw: &HotkeyDraw<'_>, key: &str, width: f32) {
    let text = egui::RichText::new(draw.i18n.tr(key))
        .size(11.0)
        .family(sx_ui_kit::fonts::weight_family(600))
        .color(draw.theme.palette().text_tertiary)
        .extra_letter_spacing(CAPTION_SPACING)
        .line_height(Some(HEADER_H));
    ui.allocate_ui_with_layout(
        Vec2::new(width, HEADER_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.add(egui::Label::new(text).selectable(false));
        },
    );
}

/// The rows, 2 px apart and 12 px in from the sides, each followed by its job menu when open.
fn render_list(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Vec<HotkeyAction> {
    let mut actions = Vec::new();
    ui.add_space(LIST_PAD);
    egui::ScrollArea::vertical()
        .id_salt("hotkey-rows")
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // One row per workflow
            for row in draw.rows {
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(LIST_PAD as i8, 0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        actions.extend(render_row(ui, draw, row));
                        // The menu of this row opens under it
                        let open = draw.state.menu.as_ref().is_some_and(|m| m.row == row.index);
                        actions.extend(open.then(|| render_job_menu(ui, draw)).into_iter().flatten());
                    });
                ui.add_space(ROW_GAP);
            }
        });
    actions
}

/// One row: the job button, the pencil, then the key button and the status mark at the right. A press anywhere on it chooses it.
fn render_row(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) -> Vec<HotkeyAction> {
    let index = row.index.to_string();
    let name = get_job_name(draw.i18n, &row.job);
    let selected = draw.state.selected == Some(row.index);
    let id = make_id(&["hotkeys", "row", &index]);
    let (surface, rect) = list_row_surface(ui, draw.theme, (&id, &name), selected, ROW_H);
    let mut actions = Vec::new();
    // A press on the empty part of the row chooses it
    actions.extend(surface.clicked().then_some(HotkeyAction::Select(row.index)));
    let inner: Rect = rect.shrink2(ROW_PAD);
    // The parts sit inside the row padding, drawn over the surface so their presses are their own
    let mut parts = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    parts.spacing_mut().item_spacing.x = PART_GAP;
    actions.extend(render_job_button(&mut parts, draw, row, &name));
    actions.extend(render_edit_button(&mut parts, draw, row));
    parts.with_layout(Layout::right_to_left(Align::Center), |ui| {
        render_status(ui, draw, row);
        actions.extend(render_key_button(ui, draw, row));
    });
    actions
}

/// The job button of a row; it opens the job menu. A press on it chooses the row too.
fn render_job_button(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow, name: &str) -> Vec<HotkeyAction> {
    let index = row.index.to_string();
    let mark_id = make_id(&["hotkeys", "custom", &index]);
    let mark_label = draw.i18n.tr("wf-hk-custom");
    // Only a workflow with task settings of its own carries the pencil mark
    let mark = row
        .custom
        .then_some((mark_id.as_str(), mark_label.as_str(), Icon::Pencil));
    let spec = ChoiceSpec {
        id: &make_id(&["hotkeys", "job", &index]),
        label: name,
        icon: get_job_icon(&row.job),
        mark,
        width: JOB_W,
    };
    let hit = choice_button(ui, draw.theme, &spec).clicked();
    let both = [
        HotkeyAction::Select(row.index),
        HotkeyAction::OpenJobMenu(row.index),
    ];
    // The press reports both, in this order
    hit.then_some(both).into_iter().flatten().collect()
}

/// The pencil of a row: opens the task settings of that row.
fn render_edit_button(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) -> Vec<HotkeyAction> {
    let spec = IconButtonSpec {
        id: &make_id(&["hotkeys", "edit", &row.index.to_string()]),
        icon: Icon::Pencil,
        label: &draw.i18n.tr("wf-hk-edit-row"),
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled: true,
    };
    let hit = icon_button_sized(ui, draw.theme, &spec, TOOL_H).clicked();
    hit.then_some([HotkeyAction::Select(row.index), HotkeyAction::EditTask])
        .into_iter()
        .flatten()
        .collect()
}

/// The button showing the hotkey; it records a new one.
fn render_key_button(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) -> Vec<HotkeyAction> {
    let recording = draw.state.recording == Some(row.index);
    let label = get_key_text(draw, row, recording);
    let caps = get_key_caps(row, recording);
    let spec = KeysSpec {
        id: &make_id(&["hotkeys", "key", &row.index.to_string()]),
        label: &label,
        caps: &caps,
        active: recording,
        width: KEY_W,
    };
    let hit = keys_button(ui, draw.theme, &spec);
    let mut actions = Vec::new();
    // A press on a button that already records is not a new start
    actions.extend((hit.clicked() && !recording).then_some(HotkeyAction::StartRecording(row.index)));
    // The recording button keeps the key focus; losing it ends the recording
    hit.clicked().then(|| hit.request_focus());
    actions.extend((recording && hit.lost_focus()).then_some(HotkeyAction::Blur));
    actions
}

/// The accessible name of the key button, and its text when there is no key to show.
fn get_key_text(draw: &HotkeyDraw<'_>, row: &HotkeyRow, recording: bool) -> String {
    // While recording the button asks for a key instead of showing the hotkey
    match recording {
        true => draw.i18n.tr("wf-hk-press"),
        false => row.label.clone(),
    }
}

/// The keys of the button, one per cap; none while recording or without a hotkey.
fn get_key_caps(row: &HotkeyRow, recording: bool) -> Vec<&str> {
    // "None" is a word, not a key
    let shows = !recording && row.label != "None";
    // The label's parts, or no caps at all
    match shows {
        true => row.label.split('+').map(str::trim).collect(),
        false => Vec::new(),
    }
}

/// The glyph, colour and words of a registration state.
fn get_status_look(theme: &Theme, status: RowStatus) -> (Icon, Color32, &'static str) {
    let p = theme.palette();
    // One look per state
    match status {
        RowStatus::Registered => (Icon::CircleCheck, p.success, "wf-hk-status-registered"),
        RowStatus::Failed => (Icon::CircleX, p.error, "wf-hk-status-failed"),
        RowStatus::NotConfigured => (Icon::CircleDashed, p.text_tertiary, "wf-hk-status-not-configured"),
    }
}

/// The registration mark of a row. Its name and value are the state; a row that shares its hotkey has a second node saying
/// so (the old window keeps that as `data-conflict`), and the tooltip says both.
fn render_status(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) {
    // The mark of the state, in its colour
    let (icon, color, key) = get_status_look(draw.theme, row.status);
    let words = draw.i18n.tr(key);
    let index = row.index.to_string();
    let (cell, response) = ui.allocate_exact_size(Vec2::splat(STATUS_W), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, words.clone()));
    set_value(ui.ctx(), &response, &words);
    annotate(ui.ctx(), &response, &make_id(&["hotkeys", "status", &index]));
    let glyph = Rect::from_center_size(cell.center(), Vec2::splat(16.0));
    icon.image(16.0).tint(color).paint_at(ui, glyph);
    let conflict = row.conflict.then(|| render_conflict(ui, draw, cell, &index));
    let tip: Vec<String> = std::iter::once(words).chain(conflict).collect();
    response.on_hover_text(tip.join(" · "));
}

/// The node that says a row shares its hotkey; returns its words.
fn render_conflict(ui: &mut Ui, draw: &HotkeyDraw<'_>, cell: Rect, index: &str) -> String {
    // A node of its own over the same place as the mark
    let words = draw.i18n.tr("wf-hk-conflict");
    let id = make_id(&["hotkeys", "conflict", index]);
    let node = ui.interact(cell, ui.make_persistent_id(&id), Sense::hover());
    node.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, words.clone()));
    annotate(ui.ctx(), &node, &id);
    words
}

/// The category buttons and the jobs of the open category.
fn render_job_menu(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Vec<HotkeyAction> {
    let open = draw.state.menu.as_ref().and_then(|m| m.category);
    let mut actions = Vec::new();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(TOOL_GAP);
        // One button per category; the open one looks pressed
        for category in draw.categories {
            let id = make_id(&["hotkeys", "category", category.id]);
            let label = draw.i18n.tr(&format!("wf-hk-cat-{}", category.id));
            let active = open == Some(category.id);
            let hit = button(ui, draw.theme, &id, &label, ButtonVariant::Picker, active, true);
            set_selected(ui.ctx(), &hit, active);
            actions.extend(hit.clicked().then_some(HotkeyAction::OpenCategory(category.id)));
        }
    });
    // Only the open category lists its jobs
    for category in draw.categories.iter().filter(|c| open == Some(c.id)) {
        actions.extend(render_jobs(ui, draw, category));
    }
    actions
}

/// The jobs of one category; a job this platform cannot run is disabled.
fn render_jobs(ui: &mut Ui, draw: &HotkeyDraw<'_>, category: &JobCategory) -> Vec<HotkeyAction> {
    let mut actions = Vec::new();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(TOOL_GAP);
        // One button per job
        for job in &category.jobs {
            let id = make_id(&["hotkeys", "pick", job]);
            let enabled = (draw.job_enabled)(job);
            let hit = button(
                ui,
                draw.theme,
                &id,
                &get_job_name(draw.i18n, job),
                ButtonVariant::Picker,
                false,
                enabled,
            );
            actions.extend(hit.clicked().then(|| HotkeyAction::PickJob(job.clone())));
        }
    });
    actions
}

/// The key presses of this frame as recorder events.
fn render_recorder(ui: &mut Ui) -> Vec<HotkeyAction> {
    // Every key-down event, with the modifiers held at that moment
    ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| {
                // Only a fresh key-down is a recorder event
                let egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    // Anything but a fresh key-down is not a recorder event
                } = event
                else {
                    return None; // not a key-down
                };
                Some(HotkeyAction::Key(RecorderKeyEvent {
                    code: super::keys::code_of(physical_key.unwrap_or(*key)),
                    ctrl: modifiers.ctrl,
                    shift: modifiers.shift,
                    alt: modifiers.alt,
                    meta: modifiers.mac_cmd,
                }))
            })
            .collect()
    })
}

/// The reset confirmation; Cancel keeps the list.
fn render_confirm(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Option<HotkeyAction> {
    let confirm = draw.i18n.tr("wf-hk-reset-confirm");
    let cancel = draw.i18n.tr("wf-hk-cancel");
    // `hotkey-settings.tsx:54`: 440 wide, a warning tile, a small muted message, Cancel then the **danger** Reset, Escape answers Cancel
    let buttons = [
        ConfirmButton {
            id: &make_id(&["hotkeys", "reset", "cancel"]),
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: &make_id(&["hotkeys", "reset", "confirm"]),
            label: &confirm,
            variant: ButtonVariant::Danger,
            icon: None,
        },
    ];
    let spec = ConfirmSpec {
        id: &make_id(&["hotkeys", "reset", "dialog"]),
        title: &draw.i18n.tr("wf-hk-reset-title"),
        message: &draw.i18n.tr("wf-hk-reset-message"),
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 440.0,
        size: 12.0,
        muted: true,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    // Button 1 confirms; Cancel, Escape and the scrim keep the list
    confirm_dialog(ui.ctx(), draw.theme, &spec).map(|i| {
        // Button 1 is the confirm button
        if i == 1 {
            HotkeyAction::ConfirmReset
        } else {
            HotkeyAction::CancelReset
        }
    })
}
