//! Drawing of the bars, the colour panel and the picker dialogs. Every branch is one `render_*` call (convention §8);
//! the decisions are in `bars`.

use super::bars::{
    BarAction, BarsView, CustomRow, CustomizeAction, CustomizeView, EmojiView, InsertView, PanelView,
};
use super::events::code_of;
use crate::option_bar::{Choice, Control, OptionValue};
use crate::toolbar::{BarButton, BarKind, ToolbarAction, ToolbarEntry};
use egui::{Color32, Context, Event, Modifiers, Ui};
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ChoiceCell, ColorPanelSpec, DialogSpec, IconButtonSpec, MenuEntry, MenuItem, MenuKind,
    SelectOption, SelectSpec, SliderSpec, Swatch, TextFieldSpec, TextKind, ToggleKind, button, choice_grid,
    click_menu, color_panel, dialog, icon_button, separator, slider, text_field, toggle,
};

/// What the bars draw from.
pub struct BarDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The bars' data.
    pub view: &'a BarsView,
}

/// The glyph of a Lucide name; an unknown name shows the file glyph.
fn get_icon(name: &str) -> Icon {
    Icon::ALL
        .iter()
        .copied()
        .find(|icon| icon.name() == name)
        .unwrap_or(Icon::File)
}

/// A translation with its English fallback.
fn text(draw: &BarDraw<'_>, key: &str, default: &str) -> String {
    draw.i18n.tr_or(key, default)
}

/// The main toolbar row.
pub fn render_toolbar(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    ui.horizontal_wrapped(|ui| {
        // One button or divider per entry
        for entry in &draw.view.toolbar {
            render_toolbar_entry(ui, draw, entry, out);
        }
    });
}

/// A button or a divider.
fn render_toolbar_entry(ui: &mut Ui, draw: &BarDraw<'_>, entry: &ToolbarEntry, out: &mut Vec<BarAction>) {
    // Dividers and buttons draw differently
    match entry {
        ToolbarEntry::Separator => render_divider(ui, draw),
        ToolbarEntry::Button(button) => render_toolbar_button(ui, draw, button, out),
    }
}

/// A vertical divider between groups.
fn render_divider(ui: &mut Ui, draw: &BarDraw<'_>) {
    separator(ui, draw.theme, "editor-toolbar-separator", true);
}

/// One icon button; the File button also owns the File menu.
fn render_toolbar_button(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    item: &crate::toolbar::ToolbarButton,
    out: &mut Vec<BarAction>,
) {
    let spec = IconButtonSpec {
        id: &item.id,
        icon: get_icon(item.icon),
        label: &item.tooltip,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: item.pressed,
        enabled: item.enabled,
    };
    let response = icon_button(ui, draw.theme, &spec);
    // The File button opens the menu, the others report themselves
    render_file_menu(draw, &response, item.action, out);
    render_favorites_menu(draw, &response, item.action, out);
    push_if_clicked(&response, item.action, out);
}

/// Reports a click of a button that is not the File button.
fn push_if_clicked(response: &egui::Response, action: ToolbarAction, out: &mut Vec<BarAction>) {
    // File only opens its menu; every other button is an action
    if response.clicked() && action != ToolbarAction::File {
        out.push(BarAction::Toolbar(action));
    }
}

/// The File menu on the File button.
fn render_file_menu(
    draw: &BarDraw<'_>,
    response: &egui::Response,
    action: ToolbarAction,
    out: &mut Vec<BarAction>,
) {
    // Only the File button has the menu
    if action != ToolbarAction::File {
        return;
    }
    let entries: Vec<MenuEntry<'_>> = draw
        .view
        .file_menu
        .iter()
        .map(|row| menu_entry_of(&row.id, &row.label, row.separator))
        .collect();
    // A picked row is reported by its position
    if let Some(index) = click_menu(response, draw.theme, "editor-file-menu", &entries) {
        out.push(BarAction::File(draw.view.file_menu[index].id.clone()));
    }
}

/// The favourite effects on a right click of the Image effects button; a pick runs the effect.
fn render_favorites_menu(
    draw: &BarDraw<'_>,
    response: &egui::Response,
    action: ToolbarAction,
    out: &mut Vec<BarAction>,
) {
    // Only the Image effects button has the menu
    if action != ToolbarAction::ImageEffects {
        return;
    }
    let entries: Vec<MenuEntry<'_>> = draw
        .view
        .favorites
        .iter()
        .map(|(id, name)| menu_entry_of(id, name, false))
        .collect();
    // A picked row runs that effect as if chosen in the browser
    if let Some(index) =
        sx_ui_kit::widgets::context_menu(response, draw.theme, "editor-favorites-menu", &entries)
    {
        out.push(BarAction::Panel(super::panels::PanelAction::Choose(
            draw.view.favorites[index].0.clone(),
        )));
    }
}

/// A row of the kit's menu.
fn menu_entry_of<'a>(id: &'a str, label: &'a str, divider: bool) -> MenuEntry<'a> {
    // A divider or a command
    if divider {
        return MenuEntry::Separator;
    }
    MenuEntry::Item(MenuItem {
        id,
        label,
        icon: None,
        shortcut: None,
        kind: MenuKind::Normal,
        enabled: true,
    })
}

/// The options of the active tool, then the colour panel when one is open.
pub fn render_options(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    ui.horizontal_wrapped(|ui| {
        // One control per option
        for control in &draw.view.options {
            render_control(ui, draw, control, out);
        }
    });
    // The shadow popup sits under the bar
    if let Some(shadow) = &draw.view.shadow {
        render_shadow_popup(ui, draw, shadow, out);
    }
    // The open colour panel sits under the bar
    if let Some(panel) = &draw.view.panel {
        render_panel(ui, draw, panel, out);
    }
}

/// The shadow popup: the colour swatch and one slider per number.
fn render_shadow_popup(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    shadow: &super::bars::ShadowView,
    out: &mut Vec<BarAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(text(draw, "editor-shadow-title", "Shadow"));
        render_color_control(ui, draw, "shadow-color", "Shadow color", &shadow.color, out);
        // One slider per number: blur, opacity in percent, offsets
        render_shadow_slider(ui, draw, ("shadow-blur", "Blur"), (shadow.blur, 0.0, 200.0), out);
        render_shadow_slider(
            ui,
            draw,
            ("shadow-opacity", "Opacity"),
            (shadow.opacity, 0.0, 1.0),
            out,
        );
        render_shadow_slider(
            ui,
            draw,
            ("shadow-offset-x", "Offset X"),
            (shadow.offset_x, -200.0, 200.0),
            out,
        );
        render_shadow_slider(
            ui,
            draw,
            ("shadow-offset-y", "Offset Y"),
            (shadow.offset_y, -200.0, 200.0),
            out,
        );
    });
}

/// The step of a shadow slider: opacity (max 1) moves in hundredths, the others in whole pixels.
fn shadow_step(max: f64) -> f64 {
    // A unit-range slider is the opacity
    if max <= 1.0 { 0.01 } else { 1.0 }
}

/// One slider of the shadow popup.
fn render_shadow_slider(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    (id, label): (&str, &str),
    range: (f64, f64, f64),
    out: &mut Vec<BarAction>,
) {
    let name = text(draw, &format!("editor-{id}"), label);
    let spec = SliderSpec {
        id,
        label: &name,
        min: range.1,
        max: range.2,
        step: shadow_step(range.2),
        suffix: "",
        show_value: true,
        enabled: true,
        width: 160.0,
    };
    let mut value = range.0;
    // A moved thumb reports the number
    if slider(ui, draw.theme, &spec, &mut value).changed() {
        out.push(BarAction::Option(id.to_owned(), OptionValue::Number(value)));
    }
}

/// One control of the bar.
fn render_control(ui: &mut Ui, draw: &BarDraw<'_>, control: &Control, out: &mut Vec<BarAction>) {
    // Each kind of control draws on its own
    match control {
        Control::Color { id, label, hex } => render_color_control(ui, draw, id, label, hex, out),
        Control::Choice {
            id,
            label,
            value,
            choices,
            ..
        } => render_choice_control(ui, draw, id, label, value, choices, out),
        Control::Toggle { id, label, pressed } => render_toggle_control(ui, draw, id, label, *pressed, out),
        Control::Strength {
            id,
            label,
            value,
            min,
            max,
        } => render_strength_control(ui, draw, id, label, (*value, *min, *max), out),
    }
}

/// The colour of a stored hex for painting; unreadable text is transparent.
fn get_color(hex: &str) -> Color32 {
    // Unreadable values draw nothing
    crate::colors::parse_hex(hex).map_or(Color32::TRANSPARENT, |c| {
        Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
    })
}

/// A swatch that opens its panel.
fn render_color_control(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    id: &str,
    label: &str,
    hex: &str,
    out: &mut Vec<BarAction>,
) {
    let name = text(draw, &format!("editor-opt-{id}"), label);
    let swatch = [Swatch {
        id,
        label: &name,
        color: get_color(hex),
        selected: false,
    }];
    // The click opens or closes the panel
    if sx_ui_kit::widgets::swatch_row(ui, draw.theme, &swatch).is_some() {
        out.push(BarAction::TogglePanel(id.to_owned()));
    }
}

/// A drop-down list.
fn render_choice_control(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    id: &str,
    label: &str,
    value: &str,
    choices: &[Choice],
    out: &mut Vec<BarAction>,
) {
    let name = text(draw, &format!("editor-opt-{id}"), label);
    let options: Vec<SelectOption<'_>> = choices
        .iter()
        .map(|c| SelectOption {
            label: &c.text,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id,
        label: &name,
        options: &options,
        placeholder: &name,
        enabled: true,
        width: 140.0,
    };
    let mut selected = choices.iter().position(|c| c.value == value);
    let before = selected;
    sx_ui_kit::widgets::select(ui, draw.theme, &spec, &mut selected);
    // A different pick reports its canonical value
    if let Some(index) = selected.filter(|i| Some(*i) != before) {
        out.push(BarAction::Option(
            id.to_owned(),
            OptionValue::Text(choices[index].value.clone()),
        ));
    }
}

/// A switch button.
fn render_toggle_control(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    id: &str,
    label: &str,
    pressed: bool,
    out: &mut Vec<BarAction>,
) {
    let name = text(draw, &format!("editor-opt-{id}"), label);
    let mut on = pressed;
    // Only the first line is the visible label; the rest (a usage hint) is the tooltip
    let (shown, hint) = name.split_once('\n').unwrap_or((name.as_str(), ""));
    let response = toggle(ui, draw.theme, id, shown, &mut on, ToggleKind::Switch, true);
    // A hint becomes the hover text
    let response = if hint.is_empty() {
        response
    } else {
        response.on_hover_text(hint)
    };
    // A flip reports the new state
    if on != pressed {
        out.push(BarAction::Option(id.to_owned(), OptionValue::Flag(on)));
    }
    // The shadow toggle's right click opens its popup (the shadow colour, blur, opacity and offsets)
    if id == "opt-shadow" && response.secondary_clicked() {
        out.push(BarAction::ShadowPopup);
    }
}

/// A slider with its value.
fn render_strength_control(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    id: &str,
    label: &str,
    range: (f64, f64, f64),
    out: &mut Vec<BarAction>,
) {
    let name = text(draw, &format!("editor-opt-{id}"), label);
    let spec = SliderSpec {
        id,
        label: &name,
        min: range.1,
        max: range.2,
        step: 1.0,
        suffix: "",
        show_value: true,
        enabled: true,
        width: 220.0,
    };
    let mut value = range.0;
    // A moved thumb reports the number
    if slider(ui, draw.theme, &spec, &mut value).changed() {
        out.push(BarAction::Option(id.to_owned(), OptionValue::Number(value)));
    }
}

/// The colour panel under the bar.
fn render_panel(ui: &mut Ui, draw: &BarDraw<'_>, panel: &PanelView, out: &mut Vec<BarAction>) {
    // Steps of `render_panel`, in order
    let to_swatches = |views: &'_ [super::bars::SwatchView]| -> Vec<(String, Color32)> {
        views.iter().map(|s| (s.id.clone(), get_color(&s.hex))).collect()
    };
    let (palette, recent) = (to_swatches(&panel.swatches), to_swatches(&panel.recent));
    let swatches: Vec<Swatch<'_>> = swatch_list(&panel.swatches, &palette);
    let recents: Vec<Swatch<'_>> = swatch_list(&panel.recent, &recent);
    let (hex_label, opacity_label) = (
        text(draw, "editor-hex", "Hex"),
        text(draw, "editor-opacity", "Opacity"),
    );
    let spec = ColorPanelSpec {
        id: &panel.id,
        hex_label: &hex_label,
        opacity_label: &opacity_label,
        swatches: &swatches,
        recent: &recents,
    };
    let (mut hex, mut opacity) = (panel.hex.clone(), panel.opacity);
    let result = color_panel(ui, draw.theme, &spec, &mut hex, &mut opacity);
    report_panel(&panel.swatches, &panel.recent, &result, (hex, opacity), out);
}

/// The kit's swatches of the views with their colours.
fn swatch_list<'a>(views: &'a [super::bars::SwatchView], colors: &'a [(String, Color32)]) -> Vec<Swatch<'a>> {
    views
        .iter()
        .zip(colors)
        .map(|(view, (_, color))| Swatch {
            id: &view.id,
            label: &view.hex,
            color: *color,
            selected: view.selected,
        })
        .collect()
}

/// Turns what the panel reported into actions.
fn report_panel(
    palette: &[super::bars::SwatchView],
    recent: &[super::bars::SwatchView],
    result: &sx_ui_kit::widgets::ColorPanelOut,
    edited: (String, f64),
    out: &mut Vec<BarAction>,
) {
    // A palette pick, a recent pick, the hex box and the opacity each report
    if let Some(i) = result.picked {
        out.push(BarAction::PickColor(palette[i].hex.clone()));
    }
    // `if let Some(i) = result.picked_recent`: decided here
    if let Some(i) = result.picked_recent {
        out.push(BarAction::PickColor(recent[i].hex.clone()));
    }
    // `if result.hex_edited`: decided here
    if result.hex_edited {
        out.push(BarAction::Hex(edited.0));
    }
    // `if result.opacity_changed`: decided here
    if result.opacity_changed {
        out.push(BarAction::Opacity(edited.1));
    }
}

/// The bottom bar: zoom and the action or task buttons.
pub fn render_bottom(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    ui.horizontal(|ui| {
        render_zoom(ui, draw, out);
        // One button per kind
        for item in &draw.view.bottom.buttons {
            render_bar_button(ui, draw, item, out);
        }
    });
}

/// The zoom dropdown.
fn render_zoom(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    let bottom = &draw.view.bottom;
    let options: Vec<SelectOption<'_>> = bottom
        .options
        .iter()
        .map(|o| SelectOption {
            label: &o.label,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: "bb-zoom",
        label: &bottom.zoom_tooltip,
        options: &options,
        placeholder: &bottom.zoom_text,
        enabled: true,
        width: 110.0,
    };
    let mut selected = bottom.options.iter().position(|o| o.value == bottom.zoom_value);
    let before = selected;
    sx_ui_kit::widgets::select(ui, draw.theme, &spec, &mut selected);
    // A different pick reports its value
    if let Some(index) = selected.filter(|i| Some(*i) != before) {
        out.push(BarAction::Zoom(bottom.options[index].value.clone()));
    }
}

/// An icon button of the action group, or a labelled button of the task group.
fn render_bar_button(ui: &mut Ui, draw: &BarDraw<'_>, item: &BarButton, out: &mut Vec<BarAction>) {
    let response = render_bar_widget(ui, draw, item);
    // A click reports the kind
    if response.clicked() {
        out.push(BarAction::Bar(item.kind));
    }
}

/// The widget of a bar button: text for Cancel and Continue, an icon for the rest.
fn render_bar_widget(ui: &mut Ui, draw: &BarDraw<'_>, item: &BarButton) -> egui::Response {
    // Buttons with a visible text are the task buttons
    match &item.text {
        Some(label) => render_text_button(ui, draw, item, label),
        None => render_icon_bar_button(ui, draw, item),
    }
}

/// Cancel or Continue.
fn render_text_button(ui: &mut Ui, draw: &BarDraw<'_>, item: &BarButton, label: &str) -> egui::Response {
    button(
        ui,
        draw.theme,
        item.id,
        label,
        get_bar_variant(item.kind),
        false,
        item.enabled,
    )
}

/// Continue is the primary button.
fn get_bar_variant(kind: BarKind) -> ButtonVariant {
    // Only Continue stands out
    if kind == BarKind::Continue {
        ButtonVariant::Default
    } else {
        ButtonVariant::Toolbar
    }
}

/// An icon-only action button with its tooltip.
fn render_icon_bar_button(ui: &mut Ui, draw: &BarDraw<'_>, item: &BarButton) -> egui::Response {
    let spec = IconButtonSpec {
        id: item.id,
        icon: get_icon(item.icon),
        label: &item.tooltip,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled: item.enabled,
    };
    icon_button(ui, draw.theme, &spec)
}

/// The picker dialogs and the customisation dialog, whichever is open.
pub fn render_dialogs(ctx: &Context, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    // Each dialog floats on its own
    if let Some(emoji) = &draw.view.emoji {
        render_emoji(ctx, draw, emoji, out);
    }
    // `if let Some(insert) = &draw.view.insert`: decided here
    if let Some(insert) = &draw.view.insert {
        render_insert(ctx, draw, insert, out);
    }
    // `if let Some(custom) = &draw.view.customize`: decided here
    if let Some(custom) = &draw.view.customize {
        render_customize(ctx, draw, custom, out);
    }
    // `if draw.view.crop_bar`: decided here
    if draw.view.crop_bar {
        render_crop_bar(ctx, draw, out);
    }
}

/// The Apply and Cancel buttons under the toolbar while a crop region waits.
fn render_crop_bar(ctx: &Context, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    egui::Area::new(egui::Id::unique("crop-bar"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -64.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (apply, cancel) = (
                    text(draw, "editor-crop-apply", "Apply crop"),
                    text(draw, "editor-crop-cancel", "Cancel crop"),
                );
                // One button per answer
                if button(
                    ui,
                    draw.theme,
                    "crop-apply",
                    &apply,
                    ButtonVariant::Default,
                    false,
                    true,
                )
                .clicked()
                {
                    out.push(BarAction::CropApply);
                }
                // The second button drops the region
                if button(
                    ui,
                    draw.theme,
                    "crop-cancel",
                    &cancel,
                    ButtonVariant::Default,
                    false,
                    true,
                )
                .clicked()
                {
                    out.push(BarAction::CropCancel);
                }
            });
        });
}

/// S-ED-06: search, group and grid of emojis.
fn render_emoji(ctx: &Context, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    let title = text(draw, "editor-emoji-title", "Emoji");
    let spec = DialogSpec {
        id: "s-ed-06",
        title: &title,
        width: 560.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = dialog(ctx, draw.theme, &spec, |ui| {
        render_emoji_body(ui, draw, view, out)
    });
    // Escape or a scrim press closes
    if shown.cancelled {
        out.push(BarAction::EmojiCancel);
    }
}

/// The search box, the group list, the summary and the grid.
fn render_emoji_body(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    render_emoji_search(ui, draw, view, out);
    render_emoji_group(ui, draw, view, out);
    ui.label(&view.summary);
    render_emoji_cells(ui, draw, view, out);
    let cancel = text(draw, "editor-cancel", "Cancel");
    // Cancel closes without inserting
    if button(
        ui,
        draw.theme,
        "emoji-cancel",
        &cancel,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        out.push(BarAction::EmojiCancel);
    }
}

/// The search box.
fn render_emoji_search(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    let label = text(draw, "editor-emoji-search", "Search emojis");
    let spec = TextFieldSpec {
        id: "emoji-search",
        label: &label,
        hint: &label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 520.0,
    };
    let mut query = view.query.clone();
    // A typed change reports the new text
    if text_field(ui, draw.theme, &spec, &mut query).changed() {
        out.push(BarAction::EmojiQuery(query));
    }
}

/// The group list.
fn render_emoji_group(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    let label = text(draw, "editor-emoji-group", "Emoji group");
    let options: Vec<SelectOption<'_>> = view
        .groups
        .iter()
        .map(|g| SelectOption {
            label: g,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: "emoji-group",
        label: &label,
        options: &options,
        placeholder: &label,
        enabled: true,
        width: 240.0,
    };
    let mut selected = view.groups.iter().position(|g| *g == view.group);
    let before = selected;
    sx_ui_kit::widgets::select(ui, draw.theme, &spec, &mut selected);
    // A different group reports its name
    if let Some(index) = selected.filter(|i| Some(*i) != before) {
        out.push(BarAction::EmojiGroup(view.groups[index].clone()));
    }
}

/// The grid, or the empty message.
fn render_emoji_cells(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    // No match shows the message instead of the grid
    if view.empty {
        render_emoji_empty(ui, draw);
    } else {
        render_emoji_grid(ui, draw, view, out);
    }
}

/// The scrolling grid of cells.
fn render_emoji_grid(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    let cells: Vec<ChoiceCell<'_>> = view
        .cells
        .iter()
        .map(|c| ChoiceCell {
            id: &c.id,
            label: &c.text,
            selected: false,
            enabled: true,
        })
        .collect();
    // The picked cell reports its sequence
    if let Some(index) = egui::ScrollArea::vertical()
        .max_height(280.0)
        .show(ui, |ui| choice_grid(ui, draw.theme, &cells, 8))
        .inner
    {
        out.push(BarAction::EmojiPick(
            view.cells[index].id.trim_start_matches("emoji-").to_owned(),
        ));
    }
}

/// "No emojis match this search."
fn render_emoji_empty(ui: &mut Ui, draw: &BarDraw<'_>) {
    sx_ui_kit::widgets::empty_block(
        ui,
        draw.theme,
        "emoji-empty",
        Icon::Search,
        &text(draw, "editor-emoji-empty", "No emojis match this search."),
        &text(draw, "editor-emoji-empty-hint", "Try a different keyword."),
    );
}

/// S-ED-05: where the incoming picture goes.
fn render_insert(ctx: &Context, draw: &BarDraw<'_>, view: &InsertView, out: &mut Vec<BarAction>) {
    let title = text(draw, "editor-insert-title", "Insert image");
    let spec = DialogSpec {
        id: "s-ed-05",
        title: &title,
        width: 460.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = dialog(ctx, draw.theme, &spec, |ui| {
        render_insert_body(ui, draw, view, out)
    });
    // Escape or a scrim press closes
    if shown.cancelled {
        out.push(BarAction::InsertClose);
    }
}

/// The size line, the three choices and Close.
fn render_insert_body(ui: &mut Ui, draw: &BarDraw<'_>, view: &InsertView, out: &mut Vec<BarAction>) {
    ui.label(&view.size_text);
    // One button per placement
    for row in &view.rows {
        render_insert_row(ui, draw, row, out);
    }
    let close = text(draw, "editor-close", "Close");
    // Close leaves the canvas as it was
    if button(
        ui,
        draw.theme,
        "insert-close",
        &close,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        out.push(BarAction::InsertClose);
    }
}

/// A placement choice: title and explanation.
fn render_insert_row(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    row: &super::bars::InsertRow,
    out: &mut Vec<BarAction>,
) {
    let label = format!("{} — {}", row.title, row.detail);
    // A click places the picture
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
        out.push(BarAction::Insert(row.placement));
    }
}

/// S-ED-08: the customisation dialog.
fn render_customize(ctx: &Context, draw: &BarDraw<'_>, view: &CustomizeView, out: &mut Vec<BarAction>) {
    let title = text(draw, "editor-toolbar-customization", "Customize Toolbar");
    let spec = DialogSpec {
        id: "s-ed-08",
        title: &title,
        width: 760.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = dialog(ctx, draw.theme, &spec, |ui| {
        render_customize_body(ui, draw, view, out)
    });
    // Escape or a scrim press cancels
    if shown.cancelled {
        out.push(BarAction::Customize(CustomizeAction::Cancel));
    }
}

/// Hint, reset, the rows, the error and the footer.
fn render_customize_body(ui: &mut Ui, draw: &BarDraw<'_>, view: &CustomizeView, out: &mut Vec<BarAction>) {
    let reset = text(draw, "editor-reset-toolbar", "Reset toolbar to default");
    // Reset restores the default items
    if button(
        ui,
        draw.theme,
        "tbc-reset",
        &reset,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        out.push(BarAction::Customize(CustomizeAction::Reset));
    }
    egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
        // One row per item
        for (index, row) in view.rows.iter().enumerate() {
            render_custom_row(ui, draw, index, row, out);
        }
    });
    render_customize_error(ui, view);
    render_customize_footer(ui, draw, view, out);
}

/// The first hotkey problem, when there is one.
fn render_customize_error(ui: &mut Ui, view: &CustomizeView) {
    // Nothing to show when every hotkey is valid and unique
    if let Some(error) = &view.error {
        ui.colored_label(Color32::LIGHT_RED, error);
    }
}

/// Cancel and OK; OK waits for a clean draft.
fn render_customize_footer(ui: &mut Ui, draw: &BarDraw<'_>, view: &CustomizeView, out: &mut Vec<BarAction>) {
    let (cancel, ok) = (
        text(draw, "editor-cancel", "Cancel"),
        text(draw, "editor-ok", "OK"),
    );
    ui.horizontal(|ui| {
        // Cancel closes without saving
        if button(
            ui,
            draw.theme,
            "tbc-cancel",
            &cancel,
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked()
        {
            out.push(BarAction::Customize(CustomizeAction::Cancel));
        }
        // OK stores the draft
        if button(
            ui,
            draw.theme,
            "tbc-save",
            &ok,
            ButtonVariant::Default,
            true,
            view.can_save,
        )
        .clicked()
        {
            out.push(BarAction::Customize(CustomizeAction::Save));
        }
    });
}

/// One item row: icon, name, hotkey box, move buttons, group and visibility.
fn render_custom_row(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    index: usize,
    row: &CustomRow,
    out: &mut Vec<BarAction>,
) {
    // Steps of `render_custom_row`, in order
    ui.horizontal(|ui| {
        sx_ui_kit::icons::show(ui, get_icon(row.icon), 16.0, draw.theme.palette().text);
        ui.label(&row.name);
        render_hotkey_box(ui, draw, row, out);
        render_move_button(ui, draw, (index, -1), row, out);
        render_move_button(ui, draw, (index, 1), row, out);
        render_group_button(ui, draw, row, out);
        render_visible_switch(ui, draw, row, out);
    });
}

/// The key press a focused hotkey box takes: web-style code and modifiers.
fn take_key_press(ui: &Ui, focused: bool) -> Option<(String, Modifiers)> {
    // Only the focused box records
    if !focused {
        return None;
    }
    ui.input_mut(|input| {
        let at = input
            .events
            .iter()
            .position(|e| matches!(e, Event::Key { pressed: true, .. }))?;
        // The press is the box's: removing it keeps Escape and Tab from reaching the dialog
        let Event::Key { key, modifiers, .. } = input.events.remove(at) else {
            // The position was found by matching a key event
            return None;
        };
        code_of(key).map(|code| (code, modifiers))
    })
}

/// The hotkey box: a button that records the next key press while focused.
fn render_hotkey_box(ui: &mut Ui, draw: &BarDraw<'_>, row: &CustomRow, out: &mut Vec<BarAction>) {
    let shown = Some(row.hotkey.as_str()).filter(|h| !h.is_empty()).unwrap_or("—");
    let id = format!("tbc-hotkey-{}", row.id);
    let response = button(
        ui,
        draw.theme,
        &id,
        shown,
        ButtonVariant::Default,
        false,
        row.hotkey_editable,
    );
    // A key pressed while the box has the focus is recorded
    if let Some((code, m)) = take_key_press(ui, response.has_focus()) {
        out.push(key_action(&row.id, code, m));
    }
}

/// Move up (`-1`) or down (`1`).
fn render_move_button(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    at: (usize, isize),
    row: &CustomRow,
    out: &mut Vec<BarAction>,
) {
    let (up, id, icon) = get_move_parts(at.1, row);
    let label = text(draw, "editor-move", "Move");
    let spec = IconButtonSpec {
        id: &format!("{id}-{}", row.id),
        icon,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled: up,
    };
    // A click moves the item by the step
    if icon_button(ui, draw.theme, &spec).clicked() {
        out.push(BarAction::Customize(CustomizeAction::Move(at.0, at.1)));
    }
}

/// Whether the move is possible, the id prefix and the icon.
fn get_move_parts(delta: isize, row: &CustomRow) -> (bool, &'static str, Icon) {
    // Up and down differ in id, icon and bound
    if delta < 0 {
        (row.can_up, "tbc-up", Icon::ArrowUp)
    } else {
        (row.can_down, "tbc-down", Icon::ArrowDown)
    }
}

/// The begin-group button.
fn render_group_button(ui: &mut Ui, draw: &BarDraw<'_>, row: &CustomRow, out: &mut Vec<BarAction>) {
    let label = text(draw, "editor-begin-group", "Begin group");
    let spec = IconButtonSpec {
        id: &format!("tbc-group-{}", row.id),
        icon: Icon::ArrowRightFromLine,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: row.group,
        enabled: true,
    };
    // A click flips the group start
    if icon_button(ui, draw.theme, &spec).clicked() {
        out.push(BarAction::Customize(CustomizeAction::Group(row.id.clone())));
    }
}

/// The show/hide switch.
fn render_visible_switch(ui: &mut Ui, draw: &BarDraw<'_>, row: &CustomRow, out: &mut Vec<BarAction>) {
    let label = text(draw, "editor-show-hide", "Show / Hide");
    let mut on = row.visible;
    let id = format!("tbc-visible-{}", row.id);
    toggle(
        ui,
        draw.theme,
        &id,
        &label,
        &mut on,
        ToggleKind::Switch,
        row.visible_editable,
    );
    // A flip reports the item
    if on != row.visible {
        out.push(BarAction::Customize(CustomizeAction::Visible(row.id.clone())));
    }
}

/// The customisation action of a recorded key press.
fn key_action(id: &str, code: String, m: Modifiers) -> BarAction {
    // ⌘ counts as the meta key on macOS
    let meta = m.command || m.mac_cmd;
    BarAction::Customize(CustomizeAction::Key(
        id.to_owned(),
        code,
        m.ctrl,
        m.shift,
        m.alt,
        meta,
    ))
}
