//! Drawing of the image effects screens. Every branch is one `render_*` call (convention §8); decisions are in `model`.

use super::model::{
    Editor, EffectRow, EffectsView, GradientView, MenuGroup, PackagerView, ParamRow, color_text_value,
    int_list_value, number_to_value,
};
use crate::host::BrowseKind;
use crate::session::Action;
use egui::{Color32, Rect, TextureHandle, Ui, Vec2};
use sx_contracts::message::MessageArg;
use sx_effects::color_to_value;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{describe_ui, make_id};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ColorInputSpec, ConfirmButton, ConfirmSpec, IconButtonSpec, ImageCanvasSpec,
    ListItem, MenuEntry, MenuItem, MenuKind, NumberFieldSpec, OverlayCardSpec, SelectOption, SelectSpec,
    StatusKind, TextFieldSpec, TextKind, TileTone, ToggleKind, button, button_ex, capsule, color_input,
    confirm_dialog, empty_block, icon_button, image_canvas, list_box, menu_list, number_field, overlay_card,
    panel_head, select, status_icon, text_field, toggle,
};

/// The footer's padding at the sides and above and below (`.footer { padding: 12px 16px }`).
const FOOTER_SIDE: i8 = 16;
/// The footer's padding above and below.
const FOOTER_TOP: i8 = 12;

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
    egui::Panel::left("fx-left")
        .exact_size(300.0)
        .show(ui, |ui| render_left(ui, draw, &mut frame));
    egui::Panel::right("fx-right")
        .exact_size(340.0)
        .show(ui, |ui| render_options(ui, draw, &mut frame));
    egui::CentralPanel::default().show(ui, |ui| render_preview(ui, draw));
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
#[allow(
    clippy::too_many_arguments,
    reason = "one call per toolbar button keeps the toolbars flat"
)]
fn render_tool(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    id: &str,
    icon: Icon,
    key: &str,
    enabled: bool,
    action: Action,
) {
    let label = draw.i18n.tr(key);
    let spec = IconButtonSpec {
        id,
        icon,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled,
    };
    // Only act when the condition holds
    if icon_button(ui, draw.theme, &spec).clicked() {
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

/// The presets and the effects of the selected one.
fn render_left(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    render_presets(ui, draw, frame);
    ui.add_space(8.0);
    render_effects(ui, draw, frame);
}

/// The preset list, its commands and the name field.
fn render_presets(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    panel_head(
        ui,
        draw.theme,
        "s-fx-presets",
        &draw.i18n.tr("fx-presets"),
        |_| {},
    );
    ui.horizontal(|ui| {
        let view = draw.view;
        let tools = [
            ("s-fx-preset-add", Icon::Plus, "fx-preset-add", Action::PresetAdd),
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
            (
                "s-fx-preset-remove",
                Icon::Minus,
                "fx-preset-remove",
                Action::PresetRemove,
            ),
        ];
        // One button per command; the list always keeps a preset, so none is disabled
        for (id, icon, key, action) in tools {
            render_tool(ui, draw, frame, id, icon, key, !view.presets.is_empty(), action);
        }
    });
    render_preset_list(ui, draw, frame);
    render_preset_name(ui, draw, frame);
}

/// The list of presets.
fn render_preset_list(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    let items: Vec<ListItem<'_>> = draw
        .view
        .presets
        .iter()
        .map(|row| ListItem {
            id: &row.id,
            label: &row.label,
        })
        .collect();
    let label = draw.i18n.tr("fx-preset-list");
    let picked = list_box(
        ui,
        draw.theme,
        "s-fx-preset-list",
        &label,
        &items,
        Some(draw.view.preset_selected),
    );
    // A pick of another preset selects it
    if let Some(index) = picked.filter(|i| *i != draw.view.preset_selected) {
        frame.actions.push(Action::PresetSelect(index));
    }
}

/// The name of the selected preset.
fn render_preset_name(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // Steps of `render_preset_name`, in order:
    let mut name = draw.view.preset_name.clone();
    let label = draw.i18n.tr("fx-preset-name");
    let spec = TextFieldSpec {
        id: "s-fx-preset-name",
        label: &label,
        hint: &draw.i18n.tr("fx-preset-unnamed"),
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 280.0,
    };
    // Only act when the condition holds
    if text_field(ui, draw.theme, &spec, &mut name).changed() {
        frame.actions.push(Action::PresetRename(name));
    }
}

/// The effect list with its commands and the add menu.
fn render_effects(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    panel_head(
        ui,
        draw.theme,
        "s-fx-effects",
        &draw.i18n.tr("fx-effects"),
        |_| {},
    );
    render_effect_tools(ui, draw, frame);
    // The rows scroll when the preset has many effects, and their bar stays on screen
    sx_ui_kit::widgets::visible_scroll_bars(ui);
    egui::ScrollArea::vertical()
        .id_salt("fx-effect-rows")
        .show(ui, |ui| {
            // Visit each item in turn
            for row in &draw.view.effects {
                render_effect_row(ui, draw, frame, row);
            }
        });
}

/// Add, duplicate, move, remove and clear.
fn render_effect_tools(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // Steps of `render_effect_tools`, in order:
    ui.horizontal(|ui| {
        let has = draw.view.has_effect;
        let add = draw.i18n.tr("fx-effect-add");
        let spec = IconButtonSpec {
            id: "s-fx-effect-add",
            icon: Icon::Plus,
            label: &add,
            shortcut: None,
            variant: ButtonVariant::Toolbar,
            active: false,
            enabled: true,
        };
        let response = icon_button(ui, draw.theme, &spec);
        egui::Popup::menu(&response).show(|ui| render_add_menu(ui, draw, frame));
        render_tool(
            ui,
            draw,
            frame,
            "s-fx-effect-duplicate",
            Icon::Copy,
            "fx-effect-duplicate",
            has,
            Action::EffectDuplicate,
        );
        render_tool(
            ui,
            draw,
            frame,
            "s-fx-effect-up",
            Icon::ArrowUp,
            "fx-effect-up",
            has,
            Action::EffectUp,
        );
        render_tool(
            ui,
            draw,
            frame,
            "s-fx-effect-down",
            Icon::ArrowDown,
            "fx-effect-down",
            has,
            Action::EffectDown,
        );
        render_tool(
            ui,
            draw,
            frame,
            "s-fx-effect-remove",
            Icon::Minus,
            "fx-effect-remove",
            has,
            Action::EffectRemove,
        );
        render_tool(
            ui,
            draw,
            frame,
            "s-fx-effect-clear",
            Icon::Eraser,
            "fx-effect-clear",
            !draw.view.effects.is_empty(),
            Action::EffectClear,
        );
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

/// One effect: its switch and its selectable name.
fn render_effect_row(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame, row: &EffectRow) {
    ui.horizontal(|ui| {
        let mut on = row.enabled;
        let label = draw.i18n.tr("fx-effect-enabled");
        toggle(
            ui,
            draw.theme,
            &row.enabled_id,
            &label,
            &mut on,
            ToggleKind::Checkbox,
            true,
        );
        // The toggle flips the value in place, so a difference is a click
        if on != row.enabled {
            frame.actions.push(Action::EffectEnable(row_index(row), on));
        }
        // Only act when the condition holds
        if button(
            ui,
            draw.theme,
            &row.id,
            &row.label,
            ButtonVariant::Picker,
            row.selected,
            true,
        )
        .clicked()
        {
            frame.actions.push(Action::EffectSelect(row_index(row)));
        }
    });
}

/// The position of a row (the number its id ends with).
fn row_index(row: &EffectRow) -> usize {
    row.id
        .rsplit('-')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// The options panel of the selected effect.
fn render_options(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    let title = get_options_title(draw);
    panel_head(ui, draw.theme, "s-fx-options-head", &title, |_| {});
    egui::ScrollArea::vertical().id_salt("fx-options").show(ui, |ui| {
        // No effect, or one without parameters, shows a sentence instead of editors
        if draw.view.options_name.is_none() {
            ui.label(draw.i18n.tr("fx-options-none"));
        } else if draw.view.params.is_empty() {
            ui.label(draw.i18n.tr("fx-options-empty"));
        }
        // Visit each item in turn
        for row in &draw.view.params {
            render_param(ui, draw, frame, row);
        }
        render_gradient(ui, draw, frame);
    });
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
    let spec = NumberFieldSpec {
        id: &row.id,
        label: &row.label,
        min: range[1],
        max: range[2],
        step: range[3],
        enabled: true,
        width: 160.0,
        suffix: None,
    };
    number_field(ui, draw.theme, &spec, &mut value);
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
    let spec = SelectSpec {
        id: &row.id,
        label: &row.label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: 200.0,
    };
    select(ui, draw.theme, &spec, &mut index);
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
    color_input(ui, draw.theme, &spec, &mut value);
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

/// One number field per component of a point, size or margins.
fn render_int_list(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    labels: &[&str],
    values: &[i64],
) {
    ui.label(&row.label);
    ui.horizontal(|ui| {
        // Visit each item in turn
        for (index, label) in labels.iter().enumerate() {
            render_int_part(ui, draw, frame, row, (index, label), values);
        }
    });
}

/// One component of an integer list.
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
        width: 72.0,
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
    ui.label(&row.label);
    // Only act when the condition holds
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
}

/// A text field, with a browse button for paths.
fn render_text(
    ui: &mut Ui,
    draw: &Draw<'_>,
    frame: &mut Frame,
    row: &ParamRow,
    value: &str,
    browse: Option<BrowseKind>,
) {
    let mut text = value.to_owned();
    let spec = TextFieldSpec {
        id: &row.id,
        label: &row.label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 220.0,
    };
    // Only act when the condition holds
    if text_field(ui, draw.theme, &spec, &mut text).changed() {
        frame.actions.push(Action::Param(
            row.key.clone(),
            sx_sharex_json::Value::String(text),
        ));
    }
    // Only path parameters have a picker
    if let Some(kind) = browse {
        render_browse(ui, draw, frame, row, kind);
    }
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
        render_tool(
            ui,
            draw,
            frame,
            "s-fx-gradient-remove",
            Icon::Minus,
            "fx-gradient-remove",
            gradient.can_remove,
            Action::GradientRemove,
        );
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

/// The preview with its size badge, time and failure.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>) {
    panel_head(
        ui,
        draw.theme,
        "s-fx-preview-head",
        &draw.i18n.tr("fx-preview"),
        |ui| {
            render_preview_badges(ui, draw);
        },
    );
    // A failed render shows its message over the last picture
    if let Some(message) = &draw.view.preview_error {
        render_preview_error(ui, draw, message);
    }
    // A refused package says why, until the next import
    if let Some(code) = &draw.view.import_error {
        render_import_error(ui, draw, code);
    }
    render_preview_canvas(ui, draw);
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

/// The size and the time of the last render.
fn render_preview_badges(ui: &mut Ui, draw: &Draw<'_>) {
    // Without a value there is nothing to do
    // Steps of `render_preview_badges`, in order:
    let Some((width, height)) = draw.view.preview_size else {
        // Leave early: nothing more to do here
        return;
    };
    let time = draw.i18n.tr_args(
        "fx-preview-time",
        &[("millis", MessageArg::Text(draw.view.preview_millis.to_string()))],
        None,
    );
    capsule(ui, draw.theme, "s-fx-preview-time", &time);
    let size = draw.i18n.tr_args(
        "fx-preview-size",
        &[
            ("width", MessageArg::Text(width.to_string())),
            ("height", MessageArg::Text(height.to_string())),
        ],
        None,
    );
    capsule(ui, draw.theme, "s-fx-preview-size", &size);
}

/// The picture fitted into the free space.
fn render_preview_canvas(ui: &mut Ui, draw: &Draw<'_>) {
    // Without a value there is nothing to do
    // Steps of `render_preview_canvas`, in order:
    let Some((width, height)) = draw.view.preview_size else {
        empty_block(
            ui,
            draw.theme,
            "s-fx-preview-empty",
            Icon::Image,
            &draw.i18n.tr("fx-preview"),
            &draw.i18n.tr("fx-preview-empty"),
        );
        // Leave early: nothing more to do here
        return;
    };
    let size = Vec2::new(width as f32, height as f32);
    let zoom = get_fit_zoom(ui.available_size(), size);
    let spec = ImageCanvasSpec {
        texture: draw.texture,
        image_size: size,
        zoom,
        offset: Vec2::ZERO,
        markers: &[],
        label: &draw.i18n.tr("fx-preview"),
    };
    image_canvas(ui, draw.theme, "s-fx-preview", &spec);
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
    toggle(
        ui,
        draw.theme,
        "s-fx-pack-overwrite",
        &label,
        &mut overwrite,
        ToggleKind::Checkbox,
        true,
    );
    // The toggle flips the value in place, so a difference is a click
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
    // The folder is only worth opening after the package was written
    render_footer_button(
        ui,
        draw,
        &mut out,
        (
            "s-fx-pack-open-folder",
            "fx-pack-open-folder",
            Some(Icon::FolderOpen),
        ),
        (ButtonVariant::Default, view.created, Action::PackOpenFolder),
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
    ui.horizontal(|ui| {
        let spec = TextFieldSpec {
            id,
            label: &label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 340.0,
        };
        // Only act when the condition holds
        if text_field(ui, draw.theme, &spec, &mut text).changed() {
            frame.actions.push(get_path_action(assets, text.clone()));
        }
        let browse_id = format!("{id}-browse");
        render_action_button(
            ui,
            draw,
            frame,
            &browse_id,
            "fx-browse",
            get_browse_action(assets),
        );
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
    // Without a value there is nothing to do
    // Steps of `render_pack_message`, in order:
    let Some((key, ok)) = view.message else {
        // Leave early: nothing more to do here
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
