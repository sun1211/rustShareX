//! Drawing of the image effects screens. Every branch is one `render_*` call (convention §8); decisions are in `model`.

use super::model::{
    Editor, EffectRow, EffectsView, GradientView, MenuGroup, PackagerView, ParamRow, color_text_value,
    int_list_value, number_to_value,
};
use crate::host::BrowseKind;
use crate::session::Action;
use egui::{Color32, Rect, Sense, TextureHandle, Ui, Vec2, WidgetInfo, accesskit};
use sx_contracts::message::MessageArg;
use sx_effects::color_to_value;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, describe_ui, make_id};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_MD, H_SM, ICON_MD, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ColorInputSpec, ConfirmButton, ConfirmSpec, IconButtonSpec, MenuEntry,
    MenuItem, MenuKind, NumberFieldSpec, OverlayCardSpec, SelectOption, SelectSpec, StatusKind,
    TextFieldSpec, TextKind, TileTone, ToggleKind, button, button_ex, checker_cells, color_input,
    confirm_dialog, empty_block, field as field_column, icon_button_glyph, inset_list_frame,
    list_row_surface, menu_list, number_field, overlay_card, select, status_icon, switch_row, text_field,
    text_field_mono, toggle, toggle_unlabelled,
};

/// The footer's padding at the sides and above and below (`.footer { padding: 12px 16px }`).
const FOOTER_SIDE: i8 = 16;
/// The footer's padding above and below.
const FOOTER_TOP: i8 = 12;
/// The width of the Presets, Effects and options columns, their right line included (`.fx-col { width: 260px }`).
const COLUMN: f32 = 260.0;
/// The space between two columns (`.h { gap: 8px }`).
const COLUMN_GAP: i8 = 8;
/// The padding of a column and of the preview (`.p16`).
const COLUMN_PAD: i8 = 16;
/// The space between a column's heading and its controls (`.v.g8`).
const BLOCK_GAP: f32 = 8.0;
/// The space between the blocks of the options column (`.fx-col { gap: 12px }`).
const OPTION_GAP: f32 = 12.0;
/// The line of a column's heading (`.heading`: 15 / 20, 600).
const HEADING_SIZE: f32 = 15.0;
/// The line height of a column's heading.
const HEADING_LINE: f32 = 20.0;
/// The space between two command buttons (`.h.g2`).
const TOOL_GAP: f32 = 2.0;
/// The height of an effect row (`.li`).
const ROW: f32 = 34.0;
/// Where an effect row's check box starts.
const ROW_BOX_LEFT: f32 = 10.0;
/// Where an effect row's name starts: after the box, its empty label's gap and the row's gap.
const ROW_NAME_LEFT: f32 = 46.0;
/// The list frame's padding and line on one side (`.list { padding: 4px; border: 1px }`).
const LIST_EDGE: f32 = 5.0;
/// The width of a number box of a margin, point or size.
const INT_WIDTH: f32 = 72.0;
/// The height of the preview's size pill (`.badge`).
const PILL_HEIGHT: f32 = 22.0;
/// The pill's padding at each side.
const PILL_SIDE: f32 = 9.0;
/// How far the pill stands from the preview's right and bottom edges.
const PILL_INSET: f32 = 10.0;
/// The pill's fill: rgba(15, 16, 20, .78) (`.fx-preview-box .badge.size`).
const PILL_FILL: Color32 = Color32::from_rgba_premultiplied(12, 12, 16, 199);

/// What a frame draws from.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The screen's data.
    pub view: &'a EffectsView,
    /// The preview's texture, once uploaded.
    pub texture: Option<&'a TextureHandle>,
}

/// What a frame reported.
#[derive(Debug, Default)]
pub struct Frame {
    /// What the user asked for.
    pub actions: Vec<Action>,
}

/// Draws the window and the dialogs above it.
pub fn show_effects(ui: &mut Ui, draw: &Draw<'_>) -> Frame {
    let mut frame = Frame::default();
    // The window names itself for the screen tree
    describe_ui(
        ui,
        egui::accesskit::Role::Group,
        &draw.i18n.tr("fx-window"),
        "s-fx-01",
    );
    egui::Panel::bottom("fx-footer")
        .frame(get_footer_frame(draw))
        .show(ui, |ui| render_footer(ui, draw, &mut frame));
    let p = draw.theme.palette();
    // Presets, effects and options from the left, then the preview in what is left
    render_column(ui, draw, ("fx-presets-column", 0, p.bg_panel), |ui| {
        render_presets(ui, draw, &mut frame);
    });
    render_column(ui, draw, ("fx-effects-column", COLUMN_GAP, p.bg_app), |ui| {
        render_effects(ui, draw, &mut frame);
    });
    render_column(ui, draw, ("fx-options-column", COLUMN_GAP, p.bg_app), |ui| {
        render_options(ui, draw, &mut frame);
    });
    let margin = egui::Margin {
        left: COLUMN_GAP + COLUMN_PAD,
        ..egui::Margin::same(COLUMN_PAD)
    };
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(p.bg_app).inner_margin(margin))
        .show(ui, |ui| render_preview(ui, draw));
    // The dialogs float above the window
    if draw.view.packager.is_some() {
        render_packager(ui, draw, &mut frame);
    }
    // Only act when the condition holds
    if draw.view.confirm {
        render_confirm(ui, draw, &mut frame);
    }
    frame
}

/// A button that reports `action` when clicked.
fn render_action_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    id: &str,
    key: &str,
    action: Action,
) {
    let label = draw.i18n.tr(key);
    // Only act when the condition holds
    if button(ui, draw.theme, id, &label, ButtonVariant::Default, false, true).clicked() {
        frame.actions.push(action);
    }
}

/// An icon button that reports `action` when clicked.
fn render_tool(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    (id, icon, key): (&str, Icon, &str),
    (variant, enabled, action): (ButtonVariant, bool, Action),
) {
    let label = draw.i18n.tr(key);
    let spec = IconButtonSpec {
        id,
        icon,
        label: &label,
        shortcut: None,
        variant,
        active: false,
        enabled,
    };
    // A press reports the command
    if icon_button_glyph(ui, draw.theme, &spec, (H_SM, ICON_MD)).clicked() {
        frame.actions.push(action);
    }
}

/// The footer (`.footer`: 12 px / 16 px of padding, 8 px between the buttons, the panel colour under a 1 px line).
fn get_footer_frame(draw: &Draw<'_>) -> egui::Frame {
    egui::Frame::new()
        .fill(draw.theme.palette().bg_panel)
        .inner_margin(egui::Margin::symmetric(FOOTER_SIDE, FOOTER_TOP))
}

/// The buttons of the window as the old one lays them out: the picture-loading ones, Package and Page on the left; Save,
/// Upload and Close on the right of the spacer (the right group is laid out from the edge, so Close is added first).
fn render_footer(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // The line along the top of the band
    let band = ui.max_rect();
    ui.painter().hline(
        band.x_range(),
        band.top() - f32::from(FOOTER_TOP),
        egui::Stroke::new(1.0, draw.theme.palette().border),
    );
    ui.horizontal(|ui| {
        // The buttons sit 8 px apart
        ui.spacing_mut().item_spacing.x = 8.0;
        // Only a tool opened on a picture has a result to hand over
        if draw.view.tool_mode {
            render_load_buttons(ui, draw, frame);
        }
        render_small_button(
            ui,
            draw,
            frame,
            ("s-fx-package", "fx-package", Icon::Package),
            Action::PackOpen,
        );
        render_small_button(
            ui,
            draw,
            frame,
            ("s-fx-page", "fx-page", Icon::ExternalLink),
            Action::Page,
        );
        // The spacer: the rest is laid out from the right edge
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            render_action_button(ui, draw, frame, "s-fx-close", "fx-close", Action::Close);
            // Only a tool opened on a picture has a result to hand over
            if draw.view.tool_mode {
                render_output_buttons(ui, draw, frame);
            }
        });
    });
}

/// A small button (28 px) with its glyph that reports `action` when clicked.
fn render_small_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    (id, key, icon): (&str, &str, Icon),
    action: Action,
) {
    let mut out = Vec::new();
    render_footer_button_h(
        ui,
        draw,
        &mut out,
        ((id, key, Some(icon)), H_SM),
        (ButtonVariant::Default, true, action),
    );
    frame.actions.extend(out);
}

/// Open image and the clipboard button: the left of the bar.
fn render_load_buttons(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    render_small_button(
        ui,
        draw,
        frame,
        ("s-fx-open-image", "fx-open-image", Icon::FolderOpen),
        Action::OpenImage,
    );
    render_small_button(
        ui,
        draw,
        frame,
        ("s-fx-clipboard", "fx-clipboard", Icon::ClipboardPaste),
        Action::Clipboard,
    );
}

/// Save and upload, added right to left so that they read Save, Upload, Close.
fn render_output_buttons(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    render_small_button(
        ui,
        draw,
        frame,
        ("s-fx-upload", "fx-upload", Icon::CloudUpload),
        Action::Upload,
    );
    render_small_button(
        ui,
        draw,
        frame,
        ("s-fx-save", "fx-save", Icon::Save),
        Action::Save,
    );
}

/// One column at the left of what is still free: `gap` of space, the padding, the content and the 1 px line at its right.
fn render_column(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, gap, fill): (&'static str, i8, Color32),
    add_contents: impl FnOnce(&mut Ui),
) {
    let margin = egui::Margin {
        left: gap + COLUMN_PAD,
        // The line takes the last pixel of the column
        right: COLUMN_PAD + 1,
        top: COLUMN_PAD,
        bottom: COLUMN_PAD,
    };
    let shown = egui::Panel::left(id)
        .exact_size(COLUMN + f32::from(gap))
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(fill).inner_margin(margin))
        .show(ui, add_contents);
    let rect = shown.response.rect;
    let line = egui::Stroke::new(1.0, draw.theme.palette().border);
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), line);
}

/// A column's heading in a row `height` high, with `trailing` (its commands) after it.
fn render_head(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, title, height): (&str, &str, f32),
    trailing: impl FnOnce(&mut Ui),
) {
    let size = Vec2::new(ui.available_width(), height);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    // The row keeps the height asked for, so commands beside the title are centred on it
    ui.allocate_ui_with_layout(size, layout, |ui| {
        let text = egui::RichText::new(title)
            .font(sx_ui_kit::fonts::font(HEADING_SIZE, 600))
            .color(draw.theme.palette().text)
            .line_height(Some(HEADING_LINE));
        let response = ui.label(text);
        response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, title));
        annotate(ui.ctx(), &response, id);
        trailing(ui);
    });
}

/// The preset column: the commands, the chosen preset and its name.
fn render_presets(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    ui.spacing_mut().item_spacing.y = BLOCK_GAP;
    let title = draw.i18n.tr("fx-presets");
    // The heading with its commands, the chosen preset, then its name
    render_head(ui, draw, ("s-fx-presets", &title, H_SM), |ui| {
        render_preset_tools(ui, draw, frame);
    });
    render_preset_select(ui, draw, frame);
    render_preset_name(ui, draw, frame);
}

/// The space before a row of `count` command buttons that ends at the right edge.
fn get_tool_space(available: f32, count: f32) -> f32 {
    (available - count * H_SM - (count - 1.0) * TOOL_GAP).max(0.0)
}

/// Add, remove, duplicate and move, at the right of the heading.
fn render_preset_tools(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    ui.spacing_mut().item_spacing.x = TOOL_GAP;
    ui.add_space(get_tool_space(ui.available_width(), 5.0));
    let tools = [
        ("s-fx-preset-add", Icon::Plus, "fx-preset-add", Action::PresetAdd),
        (
            "s-fx-preset-remove",
            Icon::Minus,
            "fx-preset-remove",
            Action::PresetRemove,
        ),
        (
            "s-fx-preset-duplicate",
            Icon::Copy,
            "fx-preset-duplicate",
            Action::PresetDuplicate,
        ),
        ("s-fx-preset-up", Icon::ArrowUp, "fx-preset-up", Action::PresetUp),
        (
            "s-fx-preset-down",
            Icon::ArrowDown,
            "fx-preset-down",
            Action::PresetDown,
        ),
    ];
    // One button per command; the list always keeps a preset, so none is disabled
    for (id, icon, key, action) in tools {
        let look = (ButtonVariant::Ghost, !draw.view.presets.is_empty(), action);
        render_tool(ui, draw, frame, (id, icon, key), look);
    }
}

/// The list box that chooses the preset.
fn render_preset_select(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    let options: Vec<SelectOption<'_>> = draw
        .view
        .presets
        .iter()
        .map(|row| SelectOption {
            label: &row.label,
            enabled: true,
        })
        .collect();
    let label = draw.i18n.tr("fx-presets");
    let mut index = Some(draw.view.preset_selected);
    let spec = SelectSpec {
        id: "s-fx-preset-select",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: ui.available_width(),
    };
    select(ui, draw.theme, &spec, &mut index);
    // A pick of another preset selects it
    if let Some(picked) = index.filter(|i| *i != draw.view.preset_selected) {
        frame.actions.push(Action::PresetSelect(picked));
    }
}

/// The name of the selected preset, under its label.
fn render_preset_name(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    let mut name = draw.view.preset_name.clone();
    let label = draw.i18n.tr("fx-preset-name");
    let hint = draw.i18n.tr("fx-preset-unnamed");
    field_column(ui, draw.theme, &label, None, |ui| {
        let spec = TextFieldSpec {
            id: "s-fx-preset-name",
            label: &label,
            hint: &hint,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        // Typing renames the preset
        if text_field(ui, draw.theme, &spec, &mut name).changed() {
            frame.actions.push(Action::PresetRename(name.clone()));
        }
    });
}

/// The effect column: Refresh, the custom name, the effect list and its commands under it.
fn render_effects(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    ui.spacing_mut().item_spacing.y = BLOCK_GAP;
    let title = draw.i18n.tr("fx-effects");
    render_head(ui, draw, ("s-fx-effects", &title, H_SM), |ui| {
        ui.add_space(get_tool_space(ui.available_width(), 1.0));
        let tool = ("s-fx-refresh", Icon::RefreshCw, "fx-refresh");
        render_tool(
            ui,
            draw,
            frame,
            tool,
            (ButtonVariant::Ghost, true, Action::Refresh),
        );
    });
    render_effect_name(ui, draw, frame);
    // The list takes what the commands under it leave
    let height = ui.available_height() - BLOCK_GAP - H_SM;
    render_effect_list(ui, draw, frame, height);
    render_effect_tools(ui, draw, frame);
}

/// The box that names the selected effect.
fn render_effect_name(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    let mut name = draw.view.effect_name.clone();
    let label = draw.i18n.tr("fx-effect-name");
    let spec = TextFieldSpec {
        id: "s-fx-effect-name",
        label: &label,
        hint: &label,
        kind: TextKind::Single,
        invalid: false,
        enabled: draw.view.has_effect,
        width: ui.available_width(),
    };
    // Typing names the effect; an emptied box removes the name
    if text_field(ui, draw.theme, &spec, &mut name).changed() {
        frame.actions.push(Action::EffectRename(name));
    }
}

/// The inset list of the preset's effects, `height` high.
fn render_effect_list(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, height: f32) {
    let inner = height - 2.0 * LIST_EDGE;
    inset_list_frame(ui, draw.theme, |ui| {
        // The rows scroll when the preset has many effects, and their bar stays on screen
        sx_ui_kit::widgets::visible_scroll_bars(ui);
        egui::ScrollArea::vertical()
            .id_salt("fx-effect-rows")
            .max_height(inner)
            .min_scrolled_height(inner)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Visit each item in turn
                for row in &draw.view.effects {
                    render_effect_row(ui, draw, frame, row);
                }
            });
    });
}

/// Add, remove, duplicate, move and clear, under the list.
fn render_effect_tools(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // Steps of `render_effect_tools`, in order:
    // The row is as high as its small buttons, not egui's 34 px line
    ui.spacing_mut().interact_size.y = H_SM;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = TOOL_GAP;
        let has = draw.view.has_effect;
        let add = draw.i18n.tr("fx-effect-add");
        let spec = IconButtonSpec {
            id: "s-fx-effect-add",
            icon: Icon::Plus,
            label: &add,
            shortcut: None,
            variant: ButtonVariant::Default,
            active: false,
            enabled: true,
        };
        let response = icon_button_glyph(ui, draw.theme, &spec, (H_SM, ICON_MD));
        egui::Popup::menu(&response).show(|ui| render_add_menu(ui, draw, frame));
        let tools = [
            (
                ("s-fx-effect-remove", Icon::Minus, "fx-effect-remove"),
                (has, Action::EffectRemove),
            ),
            (
                ("s-fx-effect-duplicate", Icon::Copy, "fx-effect-duplicate"),
                (has, Action::EffectDuplicate),
            ),
            (
                ("s-fx-effect-up", Icon::ArrowUp, "fx-effect-up"),
                (has, Action::EffectUp),
            ),
            (
                ("s-fx-effect-down", Icon::ArrowDown, "fx-effect-down"),
                (has, Action::EffectDown),
            ),
            (
                ("s-fx-effect-clear", Icon::Eraser, "fx-effect-clear"),
                (!draw.view.effects.is_empty(), Action::EffectClear),
            ),
        ];
        // One button per command
        for (tool, (enabled, action)) in tools {
            render_tool(ui, draw, frame, tool, (ButtonVariant::Default, enabled, action));
        }
    });
}

/// The categories of the add-effect menu.
fn render_add_menu(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // The 100+ entries scroll instead of running off the screen
    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        // Visit each item in turn
        for group in &draw.view.groups {
            render_menu_group(ui, draw, frame, group);
        }
    });
}

/// One category: its name and its effects.
fn render_menu_group(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, group: &MenuGroup) {
    ui.strong(draw.i18n.tr(group.label_key));
    let entries: Vec<MenuEntry<'_>> = group
        .rows
        .iter()
        .map(|row| {
            MenuEntry::Item(MenuItem {
                id: &row.id,
                label: &row.label,
                icon: None,
                shortcut: None,
                kind: MenuKind::Normal,
                enabled: true,
            })
        })
        .collect();
    let menu_id = format!("s-{}", group.label_key);
    // A pick adds that effect and closes the menu
    if let Some(index) = menu_list(ui, draw.theme, &menu_id, &entries) {
        render_menu_pick(ui, frame, &group.rows[index].effect_id);
    }
}

/// Reports the picked effect and closes the menu.
fn render_menu_pick(ui: &mut Ui, frame: &mut Frame, effect_id: &str) {
    frame.actions.push(Action::EffectAdd(effect_id.to_owned()));
    ui.close();
}

/// One effect: the list row that selects it, with its switch in front of the name.
fn render_effect_row(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &EffectRow) {
    let (response, rect) = list_row_surface(ui, draw.theme, (&row.id, &row.label), row.selected, ROW);
    // The name is the row's own text
    ui.painter_at(rect).text(
        egui::pos2(rect.left() + ROW_NAME_LEFT, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &row.label,
        sx_ui_kit::fonts::font(13.0, 400),
        draw.theme.palette().text,
    );
    let slot = Rect::from_min_max(
        egui::pos2(rect.left() + ROW_BOX_LEFT, rect.top()),
        egui::pos2(rect.left() + ROW_NAME_LEFT, rect.bottom()),
    );
    // A child of its own, so the box does not move the list's cursor; drawn last, it takes its own presses
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(slot).layout(layout));
    render_effect_box(&mut child, draw, frame, row);
    // A press on the row selects the effect
    if response.clicked() {
        frame.actions.push(Action::EffectSelect(row_index(row)));
    }
}

/// The switch of an effect row.
fn render_effect_box(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &EffectRow) {
    let mut on = row.enabled;
    let label = draw.i18n.tr("fx-effect-enabled");
    toggle_unlabelled(
        ui,
        draw.theme,
        (&row.enabled_id, &label),
        (&mut on, ToggleKind::Checkbox),
        true,
    );
    // The toggle flips the value in place, so a difference is a click
    if on != row.enabled {
        frame.actions.push(Action::EffectEnable(row_index(row), on));
    }
}

/// The position of a row (the number its id ends with).
fn row_index(row: &EffectRow) -> usize {
    row.id
        .rsplit('-')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// The options column of the selected effect.
fn render_options(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    ui.spacing_mut().item_spacing.y = OPTION_GAP;
    let title = get_options_title(draw);
    render_head(ui, draw, ("s-fx-options-head", &title, HEADING_LINE), |_| {});
    egui::ScrollArea::vertical()
        .id_salt("fx-options")
        .auto_shrink([false, false])
        .show(ui, |ui| render_option_rows(ui, draw, frame));
}

/// The editors of the selected effect, or the sentence that stands for them.
fn render_option_rows(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // No effect, or one without parameters, shows a sentence instead of editors
    if let Some(key) = get_options_note(draw.view) {
        render_note(ui, draw, &draw.i18n.tr(key));
    }
    // Visit each item in turn
    for row in &draw.view.params {
        render_param(ui, draw, frame, row);
    }
    render_gradient(ui, draw, frame);
}

/// The sentence an options column without editors shows, if it has none.
fn get_options_note(view: &EffectsView) -> Option<&'static str> {
    // Nothing selected comes before an effect without properties
    if view.options_name.is_none() {
        return Some("fx-options-none");
    }
    view.params.is_empty().then_some("fx-options-empty")
}

/// A small muted sentence (`p.small.muted`).
fn render_note(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    let ink = draw.theme.palette().text_secondary;
    let text = egui::RichText::new(text)
        .font(sx_ui_kit::fonts::font(12.0, 400))
        .color(ink)
        .line_height(Some(16.0));
    ui.add(egui::Label::new(text).wrap());
}

/// The title of the options panel.
fn get_options_title(draw: &Draw<'_>) -> String {
    match &draw.view.options_name {
        Some(name) => draw.i18n.tr_args(
            "fx-options-title",
            &[("name", MessageArg::Text(name.clone()))],
            None,
        ),
        None => draw.i18n.tr("fx-options-default"),
    }
}

/// The window's title: with a rendered preview, its size and render time (`$TS` `document.title`).
#[must_use]
pub fn get_window_title(i18n: &I18n, view: &EffectsView) -> String {
    // Before the first render the title is the window's name alone
    let Some((width, height)) = view.preview_size else {
        return i18n.tr("fx-title");
    };
    i18n.tr_args(
        "fx-title-preview",
        &[
            ("width", MessageArg::Text(width.to_string())),
            ("height", MessageArg::Text(height.to_string())),
            ("millis", MessageArg::Text(view.preview_millis.to_string())),
        ],
        None,
    )
}

/// One parameter: its editor by kind.
fn render_param(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &ParamRow) {
    match &row.editor {
        Editor::Switch(on) => render_switch(ui, draw, frame, row, *on),
        Editor::Number {
            value,
            min,
            max,
            step,
            whole,
        } => {
            render_number(ui, draw, frame, row, [*value, *min, *max, *step], *whole);
        }
        Editor::Choice {
            labels,
            values,
            selected,
        } => render_choice(ui, draw, frame, row, labels, values, *selected),
        Editor::Color(color) => render_color(ui, draw, frame, row, *color, false),
        Editor::ColorText(color) => render_color(ui, draw, frame, row, *color, true),
        Editor::IntList { labels, values } => render_int_list(ui, draw, frame, row, labels, values),
        Editor::Gradient => render_gradient_button(ui, draw, frame, row),
        Editor::Text { value, browse } => render_text(ui, draw, frame, row, value, *browse),
    }
}

/// A switch.
fn render_switch(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &ParamRow, on: bool) {
    let mut value = on;
    toggle(
        ui,
        draw.theme,
        &row.id,
        &row.label,
        &mut value,
        ToggleKind::Switch,
        true,
    );
    // The toggle flips the value in place, so a difference is a click
    if value != on {
        frame
            .actions
            .push(Action::Param(row.key.clone(), sx_sharex_json::Value::Bool(value)));
    }
}

/// A number field.
fn render_number(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    range: [f64; 4],
    whole: bool,
) {
    let mut value = range[0];
    field_column(ui, draw.theme, &row.label, None, |ui| {
        let spec = NumberFieldSpec {
            id: &row.id,
            label: &row.label,
            min: range[1],
            max: range[2],
            step: range[3],
            enabled: true,
            width: ui.available_width(),
            suffix: None,
        };
        number_field(ui, draw.theme, &spec, &mut value);
    });
    // The field commits typed text on blur, so only a different value counts
    if value != range[0] {
        frame
            .actions
            .push(Action::Param(row.key.clone(), number_to_value(value, whole)));
    }
}

/// A select over names.
fn render_choice(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    labels: &[String],
    values: &[String],
    selected: Option<usize>,
) {
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let mut index = selected;
    field_column(ui, draw.theme, &row.label, None, |ui| {
        let spec = SelectSpec {
            id: &row.id,
            label: &row.label,
            options: &options,
            placeholder: "",
            enabled: true,
            width: ui.available_width(),
        };
        select(ui, draw.theme, &spec, &mut index);
    });
    // A different pick stores that member's name
    if let Some(value) = index.filter(|_| index != selected).and_then(|i| values.get(i)) {
        frame.actions.push(Action::Param(
            row.key.clone(),
            sx_sharex_json::Value::String(value.clone()),
        ));
    }
}

/// A colour (object or converter text).
fn render_color(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &ParamRow, color: [u8; 4], text: bool) {
    let mut value = Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
    let spec = ColorInputSpec {
        id: &row.id,
        label: &row.label,
        enabled: true,
    };
    let before = value;
    field_column(ui, draw.theme, &row.label, None, |ui| {
        color_input(ui, draw.theme, &spec, &mut value);
    });
    // The field edits the colour in place, so a difference is a pick
    if value != before {
        render_color_pick(frame, row, value, text);
    }
}

/// Reports the picked colour in the stored form of its parameter.
fn render_color_pick(frame: &mut Frame, row: &ParamRow, color: Color32, text: bool) {
    let picked = [color.r(), color.g(), color.b(), color.a()];
    frame
        .actions
        .push(Action::Param(row.key.clone(), get_color_value(picked, text)));
}

/// The stored form of a picked colour.
fn get_color_value(color: [u8; 4], text: bool) -> sx_sharex_json::Value {
    // Converter text for the legacy kinds, an object for the catalog's
    if text {
        return color_text_value(color);
    }
    color_to_value(sx_color::Rgba {
        r: color[0],
        g: color[1],
        b: color[2],
        a: color[3],
    })
}

/// One number field per component of a point, size or margins, each after its letter; letters and boxes flow onto the
/// next line when the column is full (`.fx-col .field > .h.g8`).
fn render_int_list(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    labels: &[&str],
    values: &[i64],
) {
    field_column(ui, draw.theme, &row.label, None, |ui| {
        // Every letter and every box is an item of the flow, in that order
        let widths: Vec<f32> = labels
            .iter()
            .flat_map(|label| [get_letter_width(ui, label), INT_WIDTH])
            .collect();
        ui.spacing_mut().item_spacing = Vec2::splat(BLOCK_GAP);
        // A line is as high as a number box
        ui.spacing_mut().interact_size.y = H_MD;
        // One line per run of items that fits
        for line in get_flow_lines(&widths, BLOCK_GAP, ui.available_width()) {
            ui.horizontal(|ui| {
                // Visit each item of the line in turn
                for item in line {
                    render_int_item(ui, draw, frame, row, item, (labels, values));
                }
            });
        }
    });
}

/// The font of the letter before a number box (`.lbl`).
fn get_letter_font() -> egui::FontId {
    sx_ui_kit::fonts::font(13.0, 500)
}

/// How wide a box's letter is drawn.
fn get_letter_width(ui: &Ui, label: &str) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), get_letter_font(), Color32::WHITE);
    galley.size().x
}

/// Splits items of `widths`, `gap` apart, into lines no wider than `room` (CSS `flex-wrap`).
fn get_flow_lines(widths: &[f32], gap: f32, room: f32) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    // Each item joins the line while it fits, or starts the next one
    for (index, width) in widths.iter().enumerate() {
        // The line's first item needs no gap before it
        if index > start && used + gap + width > room {
            lines.push(start..index);
            (start, used) = (index, *width);
        } else {
            // It joins this line, a gap after the item before it
            used += if index > start { gap + width } else { *width };
        }
    }
    lines.push(start..widths.len());
    lines
}

/// Item `item` of the flow: the letter of a component at the even places, its number box at the odd ones.
fn render_int_item(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    item: usize,
    (labels, values): (&[&str], &[i64]),
) {
    let index = item / 2;
    // Even places are the letters
    let Some(label) = labels.get(index) else {
        return;
    };
    // The letter comes first, then its box
    if item.is_multiple_of(2) {
        render_int_letter(ui, label);
    } else {
        render_int_part(ui, draw, frame, row, (index, label), values);
    }
}

/// The letter before a component's number box.
fn render_int_letter(ui: &mut Ui, label: &str) {
    ui.label(egui::RichText::new(label).font(get_letter_font()));
}

/// The number box of one component of an integer list.
fn render_int_part(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    part: (usize, &str),
    values: &[i64],
) {
    let (index, label) = part;
    let id = make_id(&["fx", "param", &row.key, label]);
    let mut value = values.get(index).copied().unwrap_or(0) as f64;
    let spec = NumberFieldSpec {
        id: &id,
        label,
        min: f64::from(i32::MIN),
        max: f64::from(i32::MAX),
        step: 1.0,
        enabled: true,
        width: INT_WIDTH,
        suffix: None,
    };
    let before = value;
    number_field(ui, draw.theme, &spec, &mut value);
    // The field commits typed text on blur, so only a different value counts
    if value != before {
        render_int_pick(frame, row, values, (index, value));
    }
}

/// Reports the list with one component replaced.
fn render_int_pick(frame: &mut Frame, row: &ParamRow, values: &[i64], part: (usize, f64)) {
    let mut next = values.to_vec();
    next[part.0] = part.1.round() as i64;
    frame
        .actions
        .push(Action::Param(row.key.clone(), int_list_value(&next)));
}

/// The button that opens the gradient editor.
fn render_gradient_button(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &ParamRow) {
    let label = draw.i18n.tr("fx-gradient-edit");
    field_column(ui, draw.theme, &row.label, None, |ui| {
        // A press opens the editor under the parameters
        if button(
            ui,
            draw.theme,
            &row.id,
            &label,
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked()
        {
            frame.actions.push(Action::GradientOpen(row.key.clone()));
        }
    });
}

/// A text field, with a browse button after it for paths.
fn render_text(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    value: &str,
    browse: Option<BrowseKind>,
) {
    let mut text = value.to_owned();
    field_column(ui, draw.theme, &row.label, None, |ui| {
        // Right to left, so the button takes its own width first and the field gets the rest
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), H_MD), layout, |ui| {
            // Only path parameters have a picker
            if let Some(kind) = browse {
                render_browse(ui, draw, frame, row, kind);
            }
            let spec = TextFieldSpec {
                id: &row.id,
                label: &row.label,
                hint: "",
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: ui.available_width(),
            };
            // Typing reports the value
            if text_field(ui, draw.theme, &spec, &mut text).changed() {
                frame.actions.push(Action::Param(
                    row.key.clone(),
                    sx_sharex_json::Value::String(text.clone()),
                ));
            }
        });
    });
}

/// The browse button of a path parameter.
fn render_browse(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &ParamRow, kind: BrowseKind) {
    let id = make_id(&["fx", "param", &row.key, "browse"]);
    render_action_button(
        ui,
        draw,
        frame,
        &id,
        "fx-browse",
        Action::ParamBrowse(row.key.clone(), kind),
    );
}

/// The gradient editor, when one is open.
fn render_gradient(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // Nothing open: nothing to draw
    let Some(gradient) = &draw.view.gradient else {
        return;
    };
    render_gradient_panel(ui, draw, frame, gradient);
}

/// Direction, stops and the stop commands.
fn render_gradient_panel(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, gradient: &GradientView) {
    // Steps of `render_gradient_panel`, in order:
    ui.separator();
    ui.strong(draw.i18n.tr("fx-gradient-stops"));
    render_gradient_mode(ui, draw, frame, gradient);
    // Visit each item in turn
    for (index, stop) in gradient.stops.iter().enumerate() {
        render_gradient_stop(ui, draw, frame, index, stop);
    }
    ui.horizontal(|ui| {
        render_action_button(
            ui,
            draw,
            frame,
            "s-fx-gradient-add",
            "fx-gradient-add",
            Action::GradientAdd,
        );
        let tool = ("s-fx-gradient-remove", Icon::Minus, "fx-gradient-remove");
        let look = (
            ButtonVariant::Toolbar,
            gradient.can_remove,
            Action::GradientRemove,
        );
        render_tool(ui, draw, frame, tool, look);
        render_action_button(
            ui,
            draw,
            frame,
            "s-fx-gradient-done",
            "fx-gradient-done",
            Action::GradientClose,
        );
    });
}

/// The direction select.
fn render_gradient_mode(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, gradient: &GradientView) {
    let labels: Vec<String> = gradient
        .modes
        .iter()
        .map(|m| super::model::split_words(m))
        .collect();
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let label = draw.i18n.tr("fx-gradient-direction");
    let mut index = gradient.mode;
    let spec = SelectSpec {
        id: "s-fx-gradient-mode",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: 200.0,
    };
    select(ui, draw.theme, &spec, &mut index);
    // A different direction is reported by its name
    if let Some(name) = index
        .filter(|_| index != gradient.mode)
        .and_then(|i| gradient.modes.get(i))
    {
        frame.actions.push(Action::GradientMode((*name).to_owned()));
    }
}

/// One stop: select, colour and location.
fn render_gradient_stop(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    index: usize,
    stop: &super::model::StopRow,
) {
    // Steps of `render_gradient_stop`, in order:
    ui.horizontal(|ui| {
        let n = index.to_string();
        let label = draw.i18n.tr_args(
            "fx-gradient-stop",
            &[("index", MessageArg::Text(n.clone()))],
            None,
        );
        let select_id = make_id(&["fx", "gradient", "stop", &n]);
        // Only act when the condition holds
        if button(
            ui,
            draw.theme,
            &select_id,
            &label,
            ButtonVariant::Picker,
            stop.selected,
            true,
        )
        .clicked()
        {
            frame.actions.push(Action::GradientSelect(index));
        }
        render_stop_color(ui, draw, frame, index, stop);
        render_stop_location(ui, draw, frame, index, stop);
    });
}

/// The colour of a stop.
fn render_stop_color(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    index: usize,
    stop: &super::model::StopRow,
) {
    let id = make_id(&["fx", "gradient", "color", &index.to_string()]);
    let c = stop.color;
    let mut value = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
    let spec = ColorInputSpec {
        id: &id,
        label: &draw.i18n.tr("fx-gradient-stops"),
        enabled: true,
    };
    let before = value;
    color_input(ui, draw.theme, &spec, &mut value);
    // The field edits the colour in place, so a difference is a pick
    if value != before {
        frame.actions.push(Action::GradientColor(
            index,
            [value.r(), value.g(), value.b(), value.a()],
        ));
    }
}

/// The location of a stop.
fn render_stop_location(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    index: usize,
    stop: &super::model::StopRow,
) {
    let id = make_id(&["fx", "gradient", "location", &index.to_string()]);
    let mut value = stop.location;
    let spec = NumberFieldSpec {
        id: &id,
        label: &draw.i18n.tr("fx-gradient-location"),
        min: 0.0,
        max: 100.0,
        step: 1.0,
        enabled: true,
        width: 90.0,
        suffix: None,
    };
    let before = value;
    number_field(ui, draw.theme, &spec, &mut value);
    // The field commits typed text on blur, so only a different value counts
    if value != before {
        frame.actions.push(Action::GradientLocation(index, value));
    }
}

/// The preview column: the picture centred on a checkerboard box, its size in the corner and a failure along the bottom
/// (`.preview.fx-preview-box`).
fn render_preview(ui: &mut Ui, draw: &Draw<'_>) {
    let area = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(area, Sense::hover());
    let label = draw.i18n.tr("fx-preview");
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Group, true, &label));
    annotate(ui.ctx(), &response, "s-fx-preview-area");
    // Checkerboard first, the picture on it, failures on top
    render_checker(ui, draw, area);
    render_preview_picture(ui, draw, area);
    render_preview_failures(ui, draw, area);
}

/// The transparency checkerboard inside its 1 px line.
fn render_checker(ui: &Ui, draw: &Draw<'_>, area: Rect) {
    let p = draw.theme.palette();
    let painter = ui.painter_at(area);
    painter.rect_filled(area, RADIUS_SM, p.checker_a);
    // Every other cell takes the second colour
    for (cell, second) in checker_cells(area.shrink(1.0)) {
        painter.rect_filled(cell, 0.0, get_cell_color(draw, second));
    }
    let line = egui::Stroke::new(1.0, p.border);
    painter.rect_stroke(area, RADIUS_SM, line, egui::StrokeKind::Inside);
}

/// The colour of a checkerboard cell.
fn get_cell_color(draw: &Draw<'_>, second: bool) -> Color32 {
    let p = draw.theme.palette();
    // The two colours alternate
    if second { p.checker_b } else { p.checker_a }
}

/// The rendered picture, fitted and centred, with its size; the note that there is none yet otherwise.
fn render_preview_picture(ui: &mut Ui, draw: &Draw<'_>, area: Rect) {
    // Nothing rendered yet
    let Some((width, height)) = draw.view.preview_size else {
        render_preview_empty(ui, draw, area);
        // Leave early: nothing more to do here
        return;
    };
    let size = Vec2::new(width as f32, height as f32);
    let picture = Rect::from_center_size(area.center(), size * get_fit_zoom(area.size(), size));
    let response = ui.interact(picture, ui.scope_id().with("fx-preview-picture"), Sense::hover());
    let label = draw.i18n.tr("fx-preview");
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, &label));
    annotate(ui.ctx(), &response, "s-fx-preview");
    render_preview_texture(ui, draw, area, picture);
    render_size_pill(ui, draw, area, (width, height));
}

/// The rendered picture at `picture`, cut to the box; its texture follows the render by a frame.
fn render_preview_texture(ui: &Ui, draw: &Draw<'_>, area: Rect, picture: Rect) {
    // Nothing to paint until the texture is loaded
    let Some(texture) = draw.texture else {
        return;
    };
    let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    ui.painter_at(area)
        .image(texture.id(), picture, whole, Color32::WHITE);
}

/// The block that stands in the box before the first render.
fn render_preview_empty(ui: &mut Ui, draw: &Draw<'_>, area: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    empty_block(
        &mut child,
        draw.theme,
        "s-fx-preview-empty",
        Icon::Image,
        &draw.i18n.tr("fx-preview"),
        &draw.i18n.tr("fx-preview-empty"),
    );
}

/// The picture's size in the box's bottom right corner (`.badge.size`).
fn render_size_pill(ui: &mut Ui, draw: &Draw<'_>, area: Rect, (width, height): (u32, u32)) {
    let text = draw.i18n.tr_args(
        "fx-preview-size",
        &[
            ("width", MessageArg::Text(width.to_string())),
            ("height", MessageArg::Text(height.to_string())),
        ],
        None,
    );
    // A pill just wide enough for the text, set in from the box's corner
    let font = sx_ui_kit::fonts::font(12.0, 500);
    let galley = ui.painter().layout_no_wrap(text.clone(), font, Color32::WHITE);
    let size = Vec2::new(galley.size().x + 2.0 * PILL_SIDE, PILL_HEIGHT);
    let corner = area.right_bottom() - Vec2::splat(PILL_INSET);
    let pill = Rect::from_min_size(corner - size, size);
    ui.painter().rect_filled(pill, PILL_HEIGHT / 2.0, PILL_FILL);
    let at = pill.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, Color32::WHITE);
    let response = ui.interact(pill, ui.scope_id().with("fx-preview-size"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, &text));
    annotate(ui.ctx(), &response, "s-fx-preview-size");
}

/// A failed render or a refused package, along the bottom of the box (`.fx-error`).
fn render_preview_failures(ui: &mut Ui, draw: &Draw<'_>, area: Rect) {
    let layout = egui::Layout::bottom_up(egui::Align::Min);
    let inner = area.shrink(BLOCK_GAP);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(layout));
    // A failed render shows its message over the last picture
    if let Some(message) = &draw.view.preview_error {
        render_preview_error(&mut child, draw, message);
    }
    // A refused package says why, until the next import
    if let Some(code) = &draw.view.import_error {
        render_import_error(&mut child, draw, code);
    }
}

/// Why a dropped package was refused.
fn render_import_error(ui: &mut Ui, draw: &Draw<'_>, code: &str) {
    let text = draw.i18n.tr_args(
        "fx-import-invalid",
        &[("code", MessageArg::Text(code.to_owned()))],
        None,
    );
    status_icon(ui, draw.theme, "s-fx-import-error", StatusKind::Error, &text);
    ui.label(text);
}

/// The message of a failed render.
fn render_preview_error(ui: &mut Ui, draw: &Draw<'_>, message: &str) {
    let text = draw.i18n.tr_args(
        "fx-preview-error",
        &[("message", MessageArg::Text(message.to_owned()))],
        None,
    );
    status_icon(ui, draw.theme, "s-fx-preview-error", StatusKind::Error, &text);
    ui.label(text);
}

/// The zoom that fits the picture into the space (never above 100%).
fn get_fit_zoom(space: Vec2, image: Vec2) -> f32 {
    // The smaller ratio makes both sides fit
    let fit = (space.x / image.x).min(space.y / image.y);
    fit.clamp(0.05, 1.0)
}

/// S-FX-02 (`packager-dialog.tsx:55`): 680 wide, a `package` tile with the heading, the two paths, the overwrite switch and the message
/// in the body, and a footer with Open folder, Create (primary) and Close; Escape and a scrim press close it.
fn render_packager(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // Without a value there is nothing to do
    let Some(view) = &draw.view.packager else {
        // Leave early: nothing more to do here
        return;
    };
    let title = draw.i18n.tr("fx-pack-title");
    let spec = OverlayCardSpec {
        id: "s-fx-02",
        title: &title,
        width: 680.0,
        icon: Icon::Package,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_packager_body(ui, draw, frame, view),
        |ui, _| render_packager_footer(ui, draw, view),
    );
    // The footer's answers, then Escape or a click on the scrim
    frame.actions.extend(outcome.foot);
    // Escape or a click on the scrim closes the packager
    if outcome.cancelled {
        frame.actions.push(Action::PackClose);
    }
}

/// The fields and the message of the packager.
fn render_packager_body(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, view: &PackagerView) {
    render_pack_path(
        ui,
        draw,
        frame,
        ("s-fx-pack-assets", "fx-pack-assets", &view.assets),
        true,
    );
    render_pack_path(
        ui,
        draw,
        frame,
        ("s-fx-pack-output", "fx-pack-output", &view.output),
        false,
    );
    let mut overwrite = view.overwrite;
    let label = draw.i18n.tr("fx-pack-overwrite");
    switch_row(
        ui,
        draw.theme,
        "s-fx-pack-overwrite",
        &label,
        &mut overwrite,
        true,
    );
    // The switch flips the value in place, so a difference is a click
    if overwrite != view.overwrite {
        frame.actions.push(Action::PackOverwrite(overwrite));
    }
    render_pack_message(ui, draw, view);
}

/// The footer, left to right: Open folder, Create (primary) and Close; laid out right to left, so Close is added first.
fn render_packager_footer(ui: &mut Ui, draw: &Draw<'_>, view: &PackagerView) -> Vec<Action> {
    let mut out = Vec::new();
    render_footer_button(
        ui,
        draw,
        &mut out,
        ("s-fx-pack-close", "fx-pack-close", None),
        (ButtonVariant::Default, true, Action::PackClose),
    );
    render_footer_button(
        ui,
        draw,
        &mut out,
        ("s-fx-pack-create", "fx-pack-create", Some(Icon::Package)),
        (ButtonVariant::Primary, true, Action::PackCreate),
    );
    // The effects folder can be opened whenever it is known (`$TS` `disabled={effectsFolder === undefined}`)
    render_footer_button(
        ui,
        draw,
        &mut out,
        (
            "s-fx-pack-open-folder",
            "fx-pack-open-folder",
            Some(Icon::FolderOpen),
        ),
        (
            ButtonVariant::Default,
            view.can_open_folder,
            Action::PackOpenFolder,
        ),
    );
    out
}

/// One footer button: `(id, label key, icon)` and `(look, enabled, action)`; reports the action when pressed.
fn render_footer_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<Action>,
    button: (&str, &str, Option<Icon>),
    look: (ButtonVariant, bool, Action),
) {
    render_footer_button_h(ui, draw, out, (button, H_MD), look);
}

/// [`render_footer_button`] of a given height (the window's footer uses the small one).
fn render_footer_button_h(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<Action>,
    ((id, key, icon), height): ((&str, &str, Option<Icon>), f32),
    (variant, enabled, action): (ButtonVariant, bool, Action),
) {
    let label = draw.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon,
        hint: None,
        variant,
        active: false,
        enabled,
        height,
    };
    // A press reports the action
    if button_ex(ui, draw.theme, &spec).clicked() {
        out.push(action);
    }
}

/// A path field with its browse button.
fn render_pack_path(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    field: (&str, &str, &str),
    assets: bool,
) {
    // Steps of `render_pack_path`, in order:
    let (id, key, value) = field;
    let mut text = value.to_owned();
    let label = draw.i18n.tr(key);
    // The label sits above its row (`.field`)
    field_column(ui, draw.theme, &label, None, |ui| {
        // Right to left, so the button takes its own width first and the field gets the rest
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), H_MD), layout, |ui| {
            let browse_id = format!("{id}-browse");
            render_action_button(
                ui,
                draw,
                frame,
                &browse_id,
                "fx-browse",
                get_browse_action(assets),
            );
            let spec = TextFieldSpec {
                id,
                label: &label,
                hint: "",
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: ui.available_width(),
            };
            // Typing reports the path
            if text_field_mono(ui, draw.theme, &spec, &mut text).changed() {
                frame.actions.push(get_path_action(assets, text.clone()));
            }
        });
    });
}

/// The action of an edited path field.
fn get_path_action(assets: bool, text: String) -> Action {
    // The first field is the assets folder, the second the package
    if assets {
        Action::PackAssets(text)
    } else {
        Action::PackOutput(text)
    }
}

/// The action of a path field's browse button.
fn get_browse_action(assets: bool) -> Action {
    // The first field is the assets folder, the second the package
    if assets {
        Action::PackBrowseAssets
    } else {
        Action::PackBrowseOutput
    }
}

/// The result of the last attempt.
fn render_pack_message(ui: &mut Ui, draw: &Draw<'_>, view: &PackagerView) {
    // Steps of `render_pack_message`, in order:
    let Some((key, ok)) = view.message else {
        // The old dialog keeps an empty status line, which adds one body gap under the switch (`renderStatus("")`)
        ui.allocate_exact_size(Vec2::ZERO, egui::Sense::hover());
        // No message: nothing more to draw
        return;
    };
    let text = draw.i18n.tr(key);
    status_icon(ui, draw.theme, "s-fx-pack-status", get_status_kind(ok), &text);
    ui.label(text);
}

/// Success or error look of a message.
fn get_status_kind(ok: bool) -> StatusKind {
    // A created package is the only success
    if ok {
        StatusKind::Success
    } else {
        StatusKind::Error
    }
}

/// S-FX-03: the confirmation (`image-effects/packager-dialog.tsx` `ConfirmDialog`): 460 wide, the accent `circle-help` tile, a small
/// muted message, **No then Yes** (Yes is the primary one), Escape answers No.
fn render_confirm(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    let title = draw.i18n.tr("fx-confirm-title");
    let message = draw.i18n.tr("fx-confirm-clear");
    let (yes, no) = (draw.i18n.tr("fx-confirm-yes"), draw.i18n.tr("fx-confirm-no"));
    let buttons = [
        ConfirmButton {
            id: "s-fx-confirm-no",
            label: &no,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "s-fx-confirm-yes",
            label: &yes,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    let spec = ConfirmSpec {
        id: "s-fx-03",
        title: &title,
        message: &message,
        icon: Icon::CircleHelp,
        tone: TileTone::Accent,
        width: 460.0,
        size: 12.0,
        muted: true,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    // No is the first button, Yes the second
    match confirm_dialog(ui.ctx(), draw.theme, &spec) {
        Some(0) => frame.actions.push(Action::ConfirmNo),
        Some(_) => frame.actions.push(Action::ConfirmYes),
        None => {}
    }
}

/// The rectangle a frame has left (kept for hosts that overlay the preview).
#[must_use]
pub fn get_rect(ui: &Ui) -> Rect {
    ui.available_rect_before_wrap()
}
