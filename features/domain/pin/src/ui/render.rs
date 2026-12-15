//! Drawing of the pin screens. Every branch is one `render_*` call; what to show is decided in `model` (convention §8).

use super::model::{OptionsDraft, PinnedView, StartupView};
use egui::{
    Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, pos2,
};
use sx_capture_math::pin::Placement;
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ColorInputSpec, IconButtonSpec, NumberFieldSpec, SelectOption, SelectSpec, ToggleKind,
    button, color_input, icon_button, number_field, select, toggle,
};

/// What the start-up window asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupAction {
    /// Pick a screen region.
    Region,
    /// Pin the clipboard image.
    Clipboard,
    /// Pin an image file.
    File,
}

/// What a pinned window asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinAction {
    /// Copy the picture.
    Copy,
    /// Close the pin.
    Close,
    /// Open the options window.
    Options,
    /// Scale 100 %.
    ResetScale,
    /// Double click: minimise or restore.
    ToggleMinimized,
    /// A press started on the picture: the window follows the pointer.
    Drag,
}

/// What the options window asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsAction {
    /// Store the draft.
    Save,
    /// Throw the draft away.
    Cancel,
}

/// What a frame of a pinned window reports.
#[derive(Debug, Default)]
pub struct PinFrame {
    /// The buttons and gestures of the frame.
    pub actions: Vec<PinAction>,
    /// The window's picture area.
    pub rect: Option<Rect>,
    /// A right click: closes the pin.
    pub close_requested: bool,
}

/// Everything a screen is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// The start-up window body.
pub fn render_startup(ui: &mut Ui, look: &Look<'_>, view: &StartupView) -> Vec<StartupAction> {
    // Heading, body, the three source buttons and the optional error line
    let mut actions = Vec::new();
    ui.vertical(|ui| {
        ui.add_space(16.0);
        ui.heading(look.i18n.tr("pin-startup-heading"));
        ui.label(look.i18n.tr("pin-startup-body"));
        ui.add_space(12.0);
        ui.horizontal(|ui| render_startup_buttons(ui, look, &mut actions));
        render_startup_error(ui, look, view);
    });
    actions
}

/// The three source buttons.
fn render_startup_buttons(ui: &mut Ui, look: &Look<'_>, actions: &mut Vec<StartupAction>) {
    let rows = [
        ("pin-startup-screen", "pin-startup-screen", StartupAction::Region),
        (
            "pin-startup-clipboard",
            "pin-startup-clipboard",
            StartupAction::Clipboard,
        ),
        ("pin-startup-file", "pin-startup-file", StartupAction::File),
    ];
    // One button per source
    for (id, key, action) in rows {
        let label = look.i18n.tr(key);
        let clicked = button(ui, look.theme, id, &label, ButtonVariant::Default, false, true).clicked();
        actions.extend(clicked.then_some(action));
    }
}

/// The failure line; nothing without one.
fn render_startup_error(ui: &mut Ui, look: &Look<'_>, view: &StartupView) {
    // Only a failed attempt shows the line
    let Some(key) = view.error_key else {
        return;
    };
    let text = egui::RichText::new(look.i18n.tr(key)).color(look.theme.palette().error);
    ui.add_space(8.0);
    let response = ui.add(egui::Label::new(text));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "pin-startup-error");
}

/// The pinned picture with its decorations and hover toolbar.
pub fn render_pinned(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &PinnedView,
    texture: Option<&TextureHandle>,
) -> PinFrame {
    // Draws the picture, then the decor, then the hover toolbar, and reports the drag and clicks
    // The frame collects what the user did
    let mut frame = PinFrame::default();
    // The picture sits inside the inset left for border and shadow
    let area = ui.max_rect();
    let picture = area.shrink(view.inset - view.border.map_or(0.0, |b| b.0).min(view.inset));
    let response = ui.interact(area, ui.scope_id().with("pin-body"), Sense::click_and_drag());
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "pin");
    render_pin_decor(ui, view, area, picture);
    render_pin_picture(ui, view, picture, texture);
    frame.rect = Some(picture);
    frame
        .actions
        .extend(response.drag_started().then_some(PinAction::Drag));
    frame
        .actions
        .extend(response.double_clicked().then_some(PinAction::ToggleMinimized));
    frame.close_requested = response.secondary_clicked();
    render_pin_toolbar(ui, look, view, picture, &mut frame.actions);
    frame
}

/// Shadow, border and background behind the picture.
fn render_pin_decor(ui: &mut Ui, view: &PinnedView, area: Rect, picture: Rect) {
    let painter = ui.painter();
    // The shadow is a faint frame in the margin around the picture
    let shadow = Color32::from_black_alpha(if_shadow(view.shadow));
    painter.rect_filled(area.shrink(2.0), CornerRadius::same(6), shadow);
    painter.rect_filled(picture, CornerRadius::ZERO, view.background);
    // The border sits on the picture's edge
    let stroke = view.border.map_or(Stroke::NONE, |(w, c)| Stroke::new(w, c));
    painter.rect_stroke(picture, CornerRadius::ZERO, stroke, StrokeKind::Outside);
}

/// Alpha of the shadow layer: 0 without a shadow.
fn if_shadow(on: bool) -> u8 {
    u8::from(on) * 60
}

/// The picture itself, drawn at the pin's opacity.
fn render_pin_picture(ui: &mut Ui, view: &PinnedView, picture: Rect, texture: Option<&TextureHandle>) {
    // Before the texture exists only the background shows
    let Some(texture) = texture else {
        return;
    };
    let tint = Color32::from_white_alpha((view.opacity * 255.0).round() as u8);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), picture, uv, tint);
}

/// The hover toolbar; nothing while the pointer is away.
fn render_pin_toolbar(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &PinnedView,
    picture: Rect,
    actions: &mut Vec<PinAction>,
) {
    // Hidden unless the model says so
    if !view.toolbar {
        return;
    }
    let bar = Rect::from_min_size(
        picture.min + Vec2::splat(4.0),
        Vec2::new(picture.width() - 8.0, 32.0),
    );
    ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| {
        ui.horizontal(|ui| render_toolbar_buttons(ui, look, view, actions));
    });
}

/// Copy, scale, options and close.
fn render_toolbar_buttons(ui: &mut Ui, look: &Look<'_>, view: &PinnedView, actions: &mut Vec<PinAction>) {
    // One button per toolbar action; a click is pushed to the action list
    render_toolbar_icon(ui, look, ("pin-copy", Icon::Copy, PinAction::Copy), actions);
    let scale = look.i18n.tr("pin-reset-scale");
    let reset = button(
        ui,
        look.theme,
        "pin-scale",
        &view.scale_text,
        ButtonVariant::Toolbar,
        false,
        true,
    );
    reset.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &scale));
    actions.extend(reset.clicked().then_some(PinAction::ResetScale));
    render_toolbar_icon(
        ui,
        look,
        ("pin-options", Icon::Settings, PinAction::Options),
        actions,
    );
    render_toolbar_icon(ui, look, ("pin-close", Icon::X, PinAction::Close), actions);
}

/// One toolbar icon: its id doubles as the label key.
fn render_toolbar_icon(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, icon, action): (&str, Icon, PinAction),
    actions: &mut Vec<PinAction>,
) {
    let label = look.i18n.tr(id);
    let spec = IconButtonSpec {
        id,
        icon,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled: true,
    };
    actions.extend(icon_button(ui, look.theme, &spec).clicked().then_some(action));
}

/// The options window body.
pub fn render_options(ui: &mut Ui, look: &Look<'_>, draft: &mut OptionsDraft) -> Option<OptionsAction> {
    // The footer stays at the bottom of the window; the groups scroll above it when the window is short
    let action = egui::Panel::bottom("pin-opt-footer")
        .show(ui, |ui| render_options_buttons(ui, look))
        .inner;
    // The groups' bar stays on screen while they overflow
    sx_ui_kit::widgets::visible_scroll_bars(ui);
    egui::ScrollArea::vertical().show(ui, |ui| {
        render_options_size(ui, look, draft);
        render_options_placement(ui, look, draft);
        render_options_appearance(ui, look, draft);
        render_options_minimize(ui, look, draft);
        ui.label(look.i18n.tr("pin-opt-hint"));
    });
    action
}

/// One labelled number.
fn render_number(ui: &mut Ui, look: &Look<'_>, id: &str, min: f64, max: f64, enabled: bool, value: &mut f64) {
    // A labelled drag value clamped to its range
    let label = look.i18n.tr(id);
    let spec = NumberFieldSpec {
        id,
        label: &label,
        min,
        max,
        step: 1.0,
        enabled,
        width: 120.0,
        suffix: None,
    };
    ui.horizontal(|ui| {
        ui.label(&label);
        number_field(ui, look.theme, &spec, value);
    });
}

/// One labelled switch.
fn render_flag(ui: &mut Ui, look: &Look<'_>, id: &str, value: &mut bool) {
    let label = look.i18n.tr(id);
    toggle(ui, look.theme, id, &label, value, ToggleKind::Checkbox, true);
}

/// One labelled colour.
fn render_color(ui: &mut Ui, look: &Look<'_>, id: &str, enabled: bool, value: &mut Color32) {
    // A labelled colour button bound to the draft value
    let label = look.i18n.tr(id);
    let spec = ColorInputSpec {
        id,
        label: &label,
        enabled,
    };
    ui.horizontal(|ui| {
        ui.label(&label);
        color_input(ui, look.theme, &spec, value);
    });
}

/// Initial and step values of scale and opacity.
fn render_options_size(ui: &mut Ui, look: &Look<'_>, d: &mut OptionsDraft) {
    // The width and height fields of the initial size
    ui.strong(look.i18n.tr("pin-opt-size-section"));
    render_number(
        ui,
        look,
        "pin-opt-initial-scale",
        20.0,
        500.0,
        true,
        &mut d.initial_scale,
    );
    render_number(
        ui,
        look,
        "pin-opt-scale-step",
        1.0,
        100.0,
        true,
        &mut d.scale_step,
    );
    render_number(
        ui,
        look,
        "pin-opt-initial-opacity",
        10.0,
        100.0,
        true,
        &mut d.initial_opacity,
    );
    render_number(
        ui,
        look,
        "pin-opt-opacity-step",
        1.0,
        90.0,
        true,
        &mut d.opacity_step,
    );
    render_flag(ui, look, "pin-opt-high-quality", &mut d.high_quality_scale);
}

/// Where new pins appear.
fn render_options_placement(ui: &mut Ui, look: &Look<'_>, d: &mut OptionsDraft) {
    // The placement combo and the offset fields
    ui.strong(look.i18n.tr("pin-opt-placement-section"));
    let labels: Vec<String> = Placement::ALL
        .iter()
        .map(|p| look.i18n.tr(&format!("pin-placement-{}", p.name())))
        .collect();
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let name = look.i18n.tr("pin-opt-placement");
    let spec = SelectSpec {
        id: "pin-opt-placement",
        label: &name,
        options: &options,
        placeholder: "",
        enabled: true,
        width: 200.0,
    };
    ui.horizontal(|ui| {
        ui.label(&name);
        select(ui, look.theme, &spec, &mut d.placement);
    });
    render_number(
        ui,
        look,
        "pin-opt-placement-offset",
        0.0,
        300.0,
        true,
        &mut d.placement_offset,
    );
    render_flag(ui, look, "pin-opt-keep-center", &mut d.keep_center_location);
}

/// Window flags and colours.
fn render_options_appearance(ui: &mut Ui, look: &Look<'_>, d: &mut OptionsDraft) {
    // Opacity, scale, border and shadow fields
    ui.strong(look.i18n.tr("pin-opt-appearance-section"));
    render_flag(ui, look, "pin-opt-top-most", &mut d.top_most);
    render_flag(ui, look, "pin-opt-shadow", &mut d.shadow);
    render_flag(ui, look, "pin-opt-border", &mut d.border);
    let border_on = d.is_border_color_enabled();
    render_number(
        ui,
        look,
        "pin-opt-border-size",
        1.0,
        30.0,
        border_on,
        &mut d.border_size,
    );
    render_color(ui, look, "pin-opt-border-color", border_on, &mut d.border_color);
    render_color(ui, look, "pin-opt-background", true, &mut d.background_color);
}

/// The minimised preview size.
fn render_options_minimize(ui: &mut Ui, look: &Look<'_>, d: &mut OptionsDraft) {
    ui.strong(look.i18n.tr("pin-opt-minimize-section"));
    render_number(
        ui,
        look,
        "pin-opt-minimize-width",
        10.0,
        10_000.0,
        true,
        &mut d.minimize_width,
    );
    render_number(
        ui,
        look,
        "pin-opt-minimize-height",
        10.0,
        10_000.0,
        true,
        &mut d.minimize_height,
    );
}

/// Save and Cancel.
fn render_options_buttons(ui: &mut Ui, look: &Look<'_>) -> Option<OptionsAction> {
    // The Save and Cancel footer buttons
    let mut out = None;
    ui.horizontal(|ui| {
        let save = look.i18n.tr("pin-opt-save");
        let cancel = look.i18n.tr("pin-opt-cancel");
        let saved = button(
            ui,
            look.theme,
            "pin-opt-save",
            &save,
            ButtonVariant::Default,
            true,
            true,
        )
        .clicked();
        let cancelled = button(
            ui,
            look.theme,
            "pin-opt-cancel",
            &cancel,
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked();
        out = saved
            .then_some(OptionsAction::Save)
            .or(cancelled.then_some(OptionsAction::Cancel));
    });
    out
}
