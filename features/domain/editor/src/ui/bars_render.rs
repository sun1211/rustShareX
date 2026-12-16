//! Drawing of the bars, the colour panel and the picker dialogs. Every branch is one `render_*` call (convention §8);
//! the decisions are in `bars`.

use super::bars::{BarAction, BarsView, CustomizeView, EmojiView, InsertView, PanelView};
use crate::insert_image::InsertPlacement;
use crate::option_bar::{Choice, Control, OptionValue};
use crate::toolbar::{BarButton, BarKind, ToolbarAction, ToolbarEntry};
use egui::{Color32, Context, Ui};
use sx_contracts::message::MessageArg;
use sx_editor_core::DraftRow;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ColorPanelSpec, IconButtonSpec, LineSample, MenuEntry, MenuItem, MenuKind, OptionCard,
    OverlayCardSpec, PickerLead, SelectOption, SelectSpec, SliderSpec, Swatch, TextFieldSpec, TextKind,
    TileTone, button, capsule_separator, classic_scroll_rows, click_menu, color_panel, framed_picker_button,
    icon_button_glyph, icon_tile_named, named_toggle, option_cards, overlay_card, overlay_card_plain,
    picker_button, picture_button, slider, text_field,
};
use sx_ui_kit::widgets::{ToolbarDialogSpec, ToolbarLabels, ToolbarRow, toolbar_dialog};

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

/// The height of a capsule bar's divider (`.capsule-bar .vsep`).
const SEP_HEIGHT: f32 = 20.0;
/// The space between the emoji picker's blocks (`.v.g12`) and between its search box and group list (`.h.g8`).
const EMOJI_BLOCK_GAP: f32 = 12.0;
/// The gap between the search box and the group list.
const EMOJI_ROW_GAP: f32 = 8.0;
/// The width of the group list (`Select width="md"`, old picture).
const EMOJI_GROUP_W: f32 = 128.0;
/// The side of a grid cell (`.emoji-cell`: 8 to a row of 488 px with 2 px gaps; the old picture's cells are 61.25 px apart).
const EMOJI_SIDE: f32 = 59.25;
/// The gap between the cells.
const EMOJI_GAP: f32 = 2.0;
/// The cells in a row (`repeat(8, 1fr)`).
const EMOJI_COLUMNS: usize = 8;
/// The most height of the grid (`maxHeight: 360`).
const EMOJI_GRID_H: f32 = 360.0;
/// The side of a tool button (`--sx-toolbar-button`) and of its glyph (`.btn.tool .ic`).
const TOOL_SIDE: f32 = 36.0;
/// The glyph of a tool button.
const TOOL_GLYPH: f32 = 18.0;
/// The size of the chevron after the File button.
const CARET: f32 = 12.0;
/// The gap between the tools of a capsule bar.
const TOOL_GAP: f32 = 2.0;

/// The main toolbar row.
pub fn render_toolbar(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    // The tools of `.capsule-bar` are 2 px apart on a 36 px row (set before the row is made, so it starts that high)
    ui.spacing_mut().item_spacing.x = TOOL_GAP;
    ui.spacing_mut().interact_size.y = TOOL_SIDE;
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

/// A vertical divider between groups: 1 x 20 px with 4 px at its sides (`.capsule-bar .vsep`).
fn render_divider(ui: &mut Ui, draw: &BarDraw<'_>) {
    capsule_separator(ui, draw.theme, "editor-toolbar-separator", SEP_HEIGHT);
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
    let response = icon_button_glyph(ui, draw.theme, &spec, (TOOL_SIDE, TOOL_GLYPH));
    render_file_caret(ui, draw, item.action);
    // The File button opens the menu, the others report themselves
    render_file_menu(draw, &response, item.action, out);
    render_favorites_menu(draw, &response, item.action, out);
    push_if_clicked(&response, item.action, out);
}

/// The 12 px muted chevron right after the File button (`main-toolbar.tsx:89`); nothing after the other buttons.
fn render_file_caret(ui: &mut Ui, draw: &BarDraw<'_>, action: ToolbarAction) {
    // Only File opens a menu below it
    if action != ToolbarAction::File {
        return;
    }
    // The chevron sits against the button: the row's gap is taken back
    ui.add_space(-TOOL_GAP);
    let ink = draw.theme.palette().text_tertiary;
    ui.add(Icon::ChevronDown.image(CARET).tint(ink));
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
    // The parts of `.opt-bar` are 4 px apart on a 32 px row
    ui.spacing_mut().item_spacing.x = 4.0;
    ui.spacing_mut().interact_size.y = OPTION_ROW;
    ui.horizontal_wrapped(|ui| {
        render_tool_tile(ui, draw);
        // One control per option
        for control in &draw.view.options {
            render_separator_before(ui, draw, control);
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

/// The height of the option bar's parts.
const OPTION_ROW: f32 = 36.0;

/// The tile of the tool whose options show (`<span class="tile sm">`).
fn render_tool_tile(ui: &mut Ui, draw: &BarDraw<'_>) {
    let tile = icon_tile_named(ui, draw.theme, draw.view.options_icon, 32.0);
    let name = text(draw, "editor-tool-options", "Tool options");
    tile.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &name));
    a11y::annotate(ui.ctx(), &tile, "editor-tool-tile");
}

/// Whether a control is set apart from the ones before it: the shadow toggle.
fn get_is_shadow(control: &Control) -> bool {
    control.id() == "opt-shadow"
}

/// The divider before the shadow toggle; nothing before the other controls.
fn render_separator_before(ui: &mut Ui, draw: &BarDraw<'_>, control: &Control) {
    // The shadow toggle is the last control, after a divider
    if get_is_shadow(control) {
        capsule_separator(ui, draw.theme, "editor-options-separator", OPTION_ROW);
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
            icon_only,
        } => render_choice_control(ui, draw, (id, label), (value, choices, *icon_only), out),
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

/// A swatch picker that opens its panel.
fn render_color_control(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    id: &str,
    label: &str,
    hex: &str,
    out: &mut Vec<BarAction>,
) {
    let name = text(draw, &format!("editor-opt-{id}"), label);
    let lead = PickerLead::Swatch(get_color(hex));
    // The click opens or closes the panel
    if picker_button(ui, draw.theme, (id, &name), lead, None).clicked() {
        out.push(BarAction::TogglePanel(id.to_owned()));
    }
}

/// What a choice picker shows before its text: the dot of the thickness, the line of the style, a square for the corner, the
/// alignment's glyph.
fn get_lead<'a>(id: &str, value: &str) -> PickerLead<'a> {
    // One lead per picker that has one (`options-bar.tsx` `lead`)
    match (id, value) {
        ("opt-thickness", _) => PickerLead::Dot,
        ("opt-border-style", style) => PickerLead::Line(get_line_sample(style)),
        ("opt-corner-radius", _) => PickerLead::Icon("square"),
        ("opt-alignment", "Center") => PickerLead::Icon("align-center"),
        ("opt-alignment", "Right") => PickerLead::Icon("align-right"),
        ("opt-alignment", _) => PickerLead::Icon("align-left"),
        _ => PickerLead::None,
    }
}

/// The line sample of a border style.
fn get_line_sample(style: &str) -> LineSample {
    // The same rule as the old preview
    match crate::option_bar::border_line_style(style) {
        "dotted" => LineSample::Dotted,
        "dashed" => LineSample::Dashed,
        _ => LineSample::Solid,
    }
}

/// The text of the chosen value; a value outside the list is shown as it is.
fn get_choice_text<'a>(choices: &'a [Choice], value: &'a str) -> &'a str {
    choices
        .iter()
        .find(|c| c.value == value)
        .map_or(value, |c| c.text.as_str())
}

/// The text of a picker; none when its lead says it all (`iconOnly`).
fn get_picker_text<'a>(icon_only: bool, choices: &'a [Choice], value: &'a str) -> Option<&'a str> {
    (!icon_only).then(|| get_choice_text(choices, value))
}

/// A picker whose list opens on a click.
fn render_choice_control(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    (id, label): (&str, &str),
    (value, choices, icon_only): (&str, &[Choice], bool),
    out: &mut Vec<BarAction>,
) {
    let name = text(draw, &format!("editor-opt-{id}"), label);
    let shown = get_picker_text(icon_only, choices, value);
    let response = picker_button(ui, draw.theme, (id, &name), get_lead(id, value), shown);
    let ids: Vec<String> = (0..choices.len()).map(|n| format!("{id}-opt-{n}")).collect();
    let entries: Vec<MenuEntry<'_>> = choices
        .iter()
        .zip(&ids)
        .map(|(choice, row)| choice_entry(row, choice, value))
        .collect();
    // A picked row reports its canonical value
    if let Some(index) = click_menu(&response, draw.theme, &format!("{id}-menu"), &entries) {
        out.push(BarAction::Option(
            id.to_owned(),
            OptionValue::Text(choices[index].value.clone()),
        ));
    }
}

/// A row of a picker's list, the chosen one marked.
fn choice_entry<'a>(id: &'a str, choice: &'a Choice, value: &str) -> MenuEntry<'a> {
    MenuEntry::Item(MenuItem {
        id,
        label: &choice.text,
        icon: None,
        shortcut: None,
        kind: MenuKind::Radio(choice.value == value),
        enabled: true,
    })
}

/// The glyph of a toggle.
fn get_toggle_icon(id: &str) -> &'static str {
    // One glyph per toggle (`options-bar.tsx` `ToggleButton icon`)
    match id {
        "opt-bold" => "bold",
        "opt-italic" => "italic",
        "opt-underline" => "underline",
        "opt-ellipse" => "circle",
        "opt-freehand-arrow" => "move-up-right",
        "opt-tail" => "message-circle",
        _ => "square-dashed",
    }
}

/// An icon button that is on or off.
fn render_toggle_control(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    id: &str,
    label: &str,
    pressed: bool,
    out: &mut Vec<BarAction>,
) {
    // The old name carries the usage hint on a second line
    let name = text(draw, &format!("editor-opt-{id}"), label);
    let response = named_toggle(ui, draw.theme, (id, &name), get_toggle_icon(id), pressed);
    // A click flips the option
    if response.clicked() {
        out.push(BarAction::Option(id.to_owned(), OptionValue::Flag(!pressed)));
    }
    // The shadow toggle's right click opens its popup (the shadow colour, blur, opacity and offsets)
    if get_opens_shadow(id, &response) {
        out.push(BarAction::ShadowPopup);
    }
}

/// A right click on the shadow toggle.
fn get_opens_shadow(id: &str, response: &egui::Response) -> bool {
    id == "opt-shadow" && response.secondary_clicked()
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
    // The same capsule bar as the toolbar
    ui.spacing_mut().item_spacing.x = TOOL_GAP;
    ui.spacing_mut().interact_size.y = TOOL_SIDE;
    ui.horizontal(|ui| {
        render_zoom(ui, draw, out);
        // One button per kind
        for item in &draw.view.bottom.buttons {
            render_bar_button(ui, draw, item, out);
        }
    });
}

/// The zoom picker: the magnifier, the percent and the chevron, then the divider of `.capsule-bar`.
fn render_zoom(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    let bottom = &draw.view.bottom;
    let lead = PickerLead::Icon("zoom-in");
    let response = framed_picker_button(
        ui,
        draw.theme,
        ("bb-zoom", &bottom.zoom_tooltip),
        lead,
        Some(&bottom.zoom_text),
    )
    .on_hover_text(&bottom.zoom_tooltip);
    let ids: Vec<String> = (0..bottom.options.len())
        .map(|n| format!("bb-zoom-opt-{n}"))
        .collect();
    let entries: Vec<MenuEntry<'_>> = bottom
        .options
        .iter()
        .zip(&ids)
        .map(|(option, id)| zoom_entry(id, &option.label, option.value == bottom.zoom_value))
        .collect();
    // A picked row reports its value
    if let Some(index) = click_menu(&response, draw.theme, "bb-zoom-menu", &entries) {
        out.push(BarAction::Zoom(bottom.options[index].value.clone()));
    }
    capsule_separator(ui, draw.theme, "editor-bottom-separator", SEP_HEIGHT);
}

/// A row of the zoom list, the current one marked.
fn zoom_entry<'a>(id: &'a str, label: &'a str, chosen: bool) -> MenuEntry<'a> {
    MenuEntry::Item(MenuItem {
        id,
        label,
        icon: None,
        shortcut: None,
        kind: MenuKind::Radio(chosen),
        enabled: true,
    })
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
    icon_button_glyph(ui, draw.theme, &spec, (TOOL_SIDE, TOOL_GLYPH))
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

/// S-ED-06 (`pickers/emoji-picker.tsx:45`): a `smile` tile with the title and the summary as its subtitle, the search, the group
/// and the grid, and a footer with Cancel only; Escape and a scrim press close.
fn render_emoji(ctx: &Context, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    let title = text(draw, "editor-emoji-title", "Emoji");
    let spec = OverlayCardSpec {
        id: "s-ed-06",
        title: &title,
        width: 560.0,
        icon: Icon::Smile,
        tone: TileTone::Accent,
        subtitle: Some(&view.summary),
        head: true,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = overlay_card(
        ctx,
        draw.theme,
        &spec,
        |ui, _| render_emoji_body(ui, draw, view, out),
        |ui, _| render_emoji_footer(ui, draw),
    );
    // The footer's Cancel and Escape or a scrim press all close
    if shown.foot || shown.cancelled {
        out.push(BarAction::EmojiCancel);
    }
}

/// The search box beside the group list, the summary and the grid, 12 px apart (`.v.g12`).
fn render_emoji_body(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    ui.spacing_mut().item_spacing.y = EMOJI_BLOCK_GAP;
    ui.horizontal(|ui| {
        // `.h.g8`: the search box takes what the group list leaves
        ui.spacing_mut().item_spacing.x = EMOJI_ROW_GAP;
        render_emoji_search(ui, draw, view, out);
        render_emoji_group(ui, draw, view, out);
    });
    render_emoji_summary(ui, draw, view);
    render_emoji_cells(ui, draw, view, out);
}

/// The summary line (`.small.muted`: 12 px on a 16 px line, secondary).
fn render_emoji_summary(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView) {
    let ink = draw.theme.palette().text_secondary;
    let words = egui::RichText::new(&view.summary)
        .size(12.0)
        .line_height(Some(16.0));
    ui.label(words.color(ink));
}

/// The footer: Cancel closes without inserting; true when it was pressed.
fn render_emoji_footer(ui: &mut Ui, draw: &BarDraw<'_>) -> bool {
    let cancel = text(draw, "editor-cancel", "Cancel");
    button(
        ui,
        draw.theme,
        "emoji-cancel",
        &cancel,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
}

/// The search box; its placeholder says how many emojis there are.
fn render_emoji_search(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    let label = text(draw, "editor-emoji-search", "Search emojis");
    let count = [("count", MessageArg::Int(view.count as i64))];
    let hint = draw.i18n.tr_args(
        "editor-emoji-search-placeholder",
        &count,
        Some("Search emojis... (1595)"),
    );
    let spec = TextFieldSpec {
        id: "emoji-search",
        label: &label,
        hint: &hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: ui.available_width() - EMOJI_GROUP_W - EMOJI_ROW_GAP,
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
        width: EMOJI_GROUP_W,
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

/// The scrolling grid of cells, 8 to a row and 360 px high at most; only the rows in view are laid out.
fn render_emoji_grid(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, out: &mut Vec<BarAction>) {
    // The rows are a cell gap apart, which `show_rows` adds to each row's height
    ui.spacing_mut().item_spacing.y = EMOJI_GAP;
    let rows = view.cells.len().div_ceil(EMOJI_COLUMNS);
    classic_scroll_rows(ui, draw.theme, EMOJI_GRID_H, (EMOJI_SIDE, rows), |ui, range| {
        // One row of cells per index in view
        for row in range {
            render_emoji_row(ui, draw, view, row, out);
        }
    });
}

/// One row of the grid: a pick reports the cell's sequence.
fn render_emoji_row(ui: &mut Ui, draw: &BarDraw<'_>, view: &EmojiView, row: usize, out: &mut Vec<BarAction>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = EMOJI_GAP;
        // The cells of this row, in catalog order
        for cell in view.cells.iter().skip(row * EMOJI_COLUMNS).take(EMOJI_COLUMNS) {
            let uri = format!("bytes://{}.svg", cell.id);
            let words = (cell.id.as_str(), cell.text.as_str(), cell.name.as_str());
            // A click picks the emoji
            if picture_button(ui, draw.theme, words, (&uri, cell.picture), EMOJI_SIDE).clicked() {
                out.push(BarAction::EmojiPick(
                    cell.id.trim_start_matches("emoji-").to_owned(),
                ));
            }
        }
    });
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

/// S-ED-05 (`pickers/insert-image.tsx:50`): 620 wide, an `image-plus` tile with the title, the subtitle and a ghost close `x`, the
/// size line and the three placement cards; it has no footer. Escape, a scrim press and the close button leave the canvas as it was.
fn render_insert(ctx: &Context, draw: &BarDraw<'_>, view: &InsertView, out: &mut Vec<BarAction>) {
    let title = text(draw, "editor-insert-title", "Insert image");
    let subtitle = text(
        draw,
        "editor-insert-subtitle",
        "Choose how to place the incoming image on the current canvas.",
    );
    let close = text(draw, "editor-close", "Close");
    let spec = OverlayCardSpec {
        id: "s-ed-05",
        title: &title,
        width: 620.0,
        icon: Icon::ImagePlus,
        tone: TileTone::Accent,
        subtitle: Some(&subtitle),
        head: true,
        close_id: Some("insert-close"),
        close_label: &close,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    // `Dialog` without a footer: the cards end the dialog
    let shown = overlay_card_plain(ctx, draw.theme, &spec, |ui, _| {
        render_insert_body(ui, draw, view, out);
    });
    // The close button, Escape and a scrim press all close
    if shown.close || shown.cancelled {
        out.push(BarAction::InsertClose);
    }
}

/// The size line and the three placement cards.
fn render_insert_body(ui: &mut Ui, draw: &BarDraw<'_>, view: &InsertView, out: &mut Vec<BarAction>) {
    // The old rows are 12 px apart (`.v.g12`)
    ui.spacing_mut().item_spacing.y = 12.0;
    ui.label(get_size_job(draw.theme, &view.size_text));
    let cards: Vec<OptionCard<'_>> = view
        .rows
        .iter()
        .map(|row| OptionCard {
            id: &row.id,
            icon: get_insert_icon(row.placement),
            title: &row.title,
            detail: &row.detail,
            // The centre placement is the default one
            emphasised: row.placement == InsertPlacement::Center,
        })
        .collect();
    // A press on a card places the picture
    if let Some(index) = option_cards(ui, draw.theme, &cards, 3) {
        out.push(BarAction::Insert(view.rows[index].placement));
    }
}

/// The size line in the small muted text, the "W x H" part bold (`<b>{width} x {height}</b>`).
fn get_size_job(theme: &Theme, line: &str) -> egui::text::LayoutJob {
    let ink = theme.palette().text_secondary;
    let (from, to) = get_bold_span(line);
    let mut job = egui::text::LayoutJob::default();
    // The words before the numbers, the numbers, the unit after them
    for (part, weight) in [(&line[..from], 400), (&line[from..to], 700), (&line[to..], 400)] {
        let mut format = egui::TextFormat::simple(sx_ui_kit::fonts::font(12.0, weight), ink);
        format.line_height = Some(16.0);
        job.append(part, 0.0, format);
    }
    job
}

/// The byte range of the "W x H" part of the size line: from the first digit to the last one; empty without digits.
fn get_bold_span(line: &str) -> (usize, usize) {
    let is_digit = |c: char| c.is_ascii_digit();
    match (line.find(is_digit), line.rfind(is_digit)) {
        (Some(first), Some(last)) => (first, last + 1),
        _ => (0, 0),
    }
}

/// The glyph of a placement (`insert-image.tsx` `OPTIONS`).
fn get_insert_icon(placement: InsertPlacement) -> Icon {
    // One glyph per placement
    match placement {
        InsertPlacement::Center => Icon::LocateFixed,
        InsertPlacement::Below => Icon::ArrowDownToLine,
        InsertPlacement::Right => Icon::ArrowRightToLine,
    }
}

/// S-ED-08: the customisation dialog, drawn by the kit from the view's rows.
fn render_customize(ctx: &Context, draw: &BarDraw<'_>, view: &CustomizeView, out: &mut Vec<BarAction>) {
    let labels = ToolbarLabels::resolve(&|key, default| text(draw, key, default));
    let rows: Vec<ToolbarRow<'_>> = view.rows.iter().map(row_of).collect();
    let spec = ToolbarDialogSpec {
        rows: &rows,
        error: view.error.as_deref(),
        can_save: view.can_save,
        labels: &labels,
    };
    out.extend(
        toolbar_dialog(ctx, draw.theme, &spec)
            .into_iter()
            .map(BarAction::Customize),
    );
}

/// The kit's row of a draft row.
fn row_of(row: &DraftRow) -> ToolbarRow<'_> {
    ToolbarRow {
        id: &row.id,
        name: &row.name,
        icon: row.icon,
        hotkey: &row.hotkey,
        hotkey_editable: row.hotkey_editable,
        visible: row.visible,
        visible_editable: row.visible_editable,
        group: row.group,
        can_up: row.can_up,
        can_down: row.can_down,
    }
}
