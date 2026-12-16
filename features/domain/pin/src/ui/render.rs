//! Drawing of the pin screens. Every branch is one `render_*` call; what to show is decided in `model` (convention §8).

use super::model::{OptionsDraft, PinnedView, StartupView};
use egui::{
    Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, pos2,
};
use sx_capture_math::pin::Placement;
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_MD, RADIUS_MD};
use sx_ui_kit::widgets::{
    BigButtonSpec, ButtonVariant, ColorInputSpec, ConfirmButton, DialogHead, HeadTile, IconButtonSpec,
    NumberFieldSpec, SelectOption, SelectSpec, TileTone, ToggleKind, big_button, button, classic_scroll_area,
    color_input, dialog_head, field, footer_buttons, hint_label, icon_button, number_field, select, toggle,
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

/// The padding round the start-up window's content (`.sx-pin-startup { padding: 24px }`).
const STARTUP_PAD: i8 = 24;
/// The space between the head and the first row: the column's 12 px gap and the body's 12 px top padding.
const STARTUP_HEAD_GAP: f32 = 24.0;
/// The side padding of the body (`.dlg-body`).
const BODY_SIDE: i8 = 20;
/// The space between two source rows (`.v.g8`).
const SOURCE_GAP: f32 = 8.0;

/// The start-up window body (`pin-startup.tsx:30`): the head with its pin tile, then one full-width row per source.
pub fn render_startup(ui: &mut Ui, look: &Look<'_>, view: &StartupView) -> Vec<StartupAction> {
    let mut actions = Vec::new();
    egui::Frame::new()
        .inner_margin(egui::Margin::same(STARTUP_PAD))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // The head tile and titles, then the three source rows and the last error
            render_startup_head(ui, look);
            ui.add_space(STARTUP_HEAD_GAP);
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(BODY_SIDE, 0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = SOURCE_GAP;
                    render_startup_buttons(ui, look, &mut actions);
                    render_startup_error(ui, look, view);
                });
        });
    actions
}

/// The head: the pin tile, "Choose an image" and what the window is for.
fn render_startup_head(ui: &mut Ui, look: &Look<'_>) {
    let title = look.i18n.tr("pin-startup-heading");
    let body = look.i18n.tr("pin-startup-body");
    let head = DialogHead {
        text: &title,
        text_id: None,
        subtitle: Some(&body),
        tile: Some(HeadTile {
            icon: Icon::Pin,
            tone: TileTone::Accent,
            id: None,
            label: "",
        }),
    };
    dialog_head(ui, look.theme, &head);
}

/// The three source rows.
fn render_startup_buttons(ui: &mut Ui, look: &Look<'_>, actions: &mut Vec<StartupAction>) {
    let rows = [
        ("pin-startup-screen", Icon::Scan, StartupAction::Region),
        (
            "pin-startup-clipboard",
            Icon::ClipboardPaste,
            StartupAction::Clipboard,
        ),
        ("pin-startup-file", Icon::FolderOpen, StartupAction::File),
    ];
    let width = ui.available_width();
    // One row per source; the id is also the label's message key
    for (id, icon, action) in rows {
        let label = look.i18n.tr(id);
        let spec = BigButtonSpec {
            id,
            title: &label,
            line: None,
            icon,
            hint: None,
            primary: false,
            enabled: true,
            width,
        };
        // A press asks for that source
        let clicked = big_button(ui, look.theme, &spec).clicked();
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

/// The padding round the options window (`.win-body.sx-pin-options { padding: 16px }`) and the gap between its two columns.
const OPTIONS_PAD: f32 = 16.0;
/// The gap between the two columns, and between two cards.
const GRID_GAP: f32 = 12.0;
/// The padding of the scrolled column (`.p20`).
const COLUMN_PAD: i8 = 20;
/// The padding of a card with its border (`.card { padding: 16px }`).
const CARD_PAD: f32 = 17.0;
/// The space between two parts of a card (`.card { gap: 12px }`).
const CARD_GAP: f32 = 12.0;
/// The size of a card title's glyph, and its distance to the title (`.card-h { gap: 8px }`).
const TITLE_ICON: f32 = 18.0;
/// The distance between the glyph and the title.
const TITLE_ICON_GAP: f32 = 8.0;
/// The line height of a card title (`.card-h { line-height: 20px }`).
const TITLE_LINE: f32 = 20.0;

/// One card of the options grid: its glyph, its title's message key and what draws its rows.
type CardSpec = (Icon, &'static str, fn(&mut Ui, &Look<'_>, &mut OptionsDraft));

/// The options window body (`pin-options.tsx:28`): a scrolled 2 x 2 grid of cards on the left, Cancel and Save on the right.
pub fn render_options(ui: &mut Ui, look: &Look<'_>, draft: &mut OptionsDraft) -> Option<OptionsAction> {
    let area = ui.available_rect_before_wrap().shrink(OPTIONS_PAD);
    let column = (area.width() - GRID_GAP) / 2.0;
    let left = Rect::from_min_size(area.min, Vec2::new(column, area.height()));
    let right = Rect::from_min_max(pos2(left.right() + GRID_GAP, area.top()), area.max);
    let mut cards = ui.new_child(UiBuilder::new().max_rect(left));
    render_options_cards(&mut cards, look, draft);
    let action = render_options_footer(ui, look, right);
    // The window's content is the whole area
    ui.allocate_rect(area, Sense::hover());
    action
}

/// The left column: the two rows of cards and the hint, with the classic scroll bar while they overflow.
fn render_options_cards(ui: &mut Ui, look: &Look<'_>, draft: &mut OptionsDraft) {
    let height = ui.available_height();
    classic_scroll_area(ui, look.theme, height, |ui| {
        egui::Frame::new()
            .inner_margin(egui::Margin::same(COLUMN_PAD))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = GRID_GAP;
                // Two rows of two cards: size and placement, appearance and minimized preview
                let size: CardSpec = (Icon::Maximize, "pin-opt-size-section", render_options_size);
                let placement: CardSpec = (Icon::Move, "pin-opt-placement-section", render_options_placement);
                render_card_row(ui, look, draft, [size, placement]);
                let appearance: CardSpec = (
                    Icon::Paintbrush,
                    "pin-opt-appearance-section",
                    render_options_appearance,
                );
                let minimize: CardSpec = (
                    Icon::Minimize2,
                    "pin-opt-minimize-section",
                    render_options_minimize,
                );
                render_card_row(ui, look, draft, [appearance, minimize]);
                hint_label(ui, look.theme, &look.i18n.tr("pin-opt-hint"));
            });
    });
}

/// Two cards side by side, both as tall as the taller one (a grid row). The card surfaces are painted under the rows once the
/// height is known.
fn render_card_row(ui: &mut Ui, look: &Look<'_>, draft: &mut OptionsDraft, cards: [CardSpec; 2]) {
    let total = ui.available_width();
    let width = (total - GRID_GAP) / 2.0;
    let top = ui.cursor().min;
    let surfaces = [
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
    ];
    let lefts = [top.x, top.x + width + GRID_GAP];
    let mut height = 0.0_f32;
    // Each card draws in its own column from the row's top
    for ((icon, title, rows), x) in cards.into_iter().zip(lefts) {
        let inner = Rect::from_min_size(
            pos2(x + CARD_PAD, top.y + CARD_PAD),
            Vec2::new(width - 2.0 * CARD_PAD, f32::INFINITY),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
        child.spacing_mut().item_spacing.y = CARD_GAP;
        render_card_title(&mut child, look, icon, &look.i18n.tr(title));
        rows(&mut child, look, draft);
        height = height.max(child.min_rect().height() + 2.0 * CARD_PAD);
    }
    let palette = look.theme.palette();
    // Both surfaces get the row's height
    for (slot, x) in surfaces.into_iter().zip(lefts) {
        let rect = Rect::from_min_size(pos2(x, top.y), Vec2::new(width, height));
        let surface = egui::epaint::RectShape::new(
            rect,
            RADIUS_MD,
            palette.bg_card,
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        ui.painter().set(slot, surface);
    }
    ui.allocate_rect(Rect::from_min_size(top, Vec2::new(total, height)), Sense::hover());
}

/// A card's title: the accent glyph, then the words wrapped in what the card leaves (`.card-h`), the glyph on their middle.
fn render_card_title(ui: &mut Ui, look: &Look<'_>, icon: Icon, title: &str) {
    let width = ui.available_width();
    // A word is never cut in two: one wider than the room runs over, as in the old window
    let longest = title
        .split_whitespace()
        .map(|word| {
            let font = sx_ui_kit::fonts::font(15.0, 600);
            ui.painter()
                .layout_no_wrap(word.to_owned(), font, Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let room = (width - TITLE_ICON - TITLE_ICON_GAP).max(longest);
    let mut job = egui::text::LayoutJob::simple(
        title.to_owned(),
        sx_ui_kit::fonts::font(15.0, 600),
        look.theme.palette().text,
        room,
    );
    // One section holds the whole title
    job.sections
        .iter_mut()
        .for_each(|s| s.format.line_height = Some(TITLE_LINE));
    let galley = ui.painter().layout_job(job);
    let height = galley.size().y.max(TITLE_LINE);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let glyph = Rect::from_center_size(
        pos2(rect.left() + TITLE_ICON / 2.0, rect.center().y),
        Vec2::splat(TITLE_ICON),
    );
    icon.image(TITLE_ICON)
        .tint(look.theme.accent.start)
        .paint_at(ui, glyph);
    let at = pos2(rect.left() + TITLE_ICON + TITLE_ICON_GAP, rect.top());
    ui.painter().galley(at, galley, look.theme.palette().text);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Heading, true, title));
}

/// One number under its label, as wide as the card.
fn render_number(ui: &mut Ui, look: &Look<'_>, id: &str, min: f64, max: f64, enabled: bool, value: &mut f64) {
    let label = look.i18n.tr(id);
    field(ui, look.theme, &label, None, |ui| {
        let spec = NumberFieldSpec {
            id,
            label: &label,
            min,
            max,
            step: 1.0,
            enabled,
            width: ui.available_width(),
            suffix: None,
        };
        number_field(ui, look.theme, &spec, value);
    });
}

/// One labelled switch.
fn render_flag(ui: &mut Ui, look: &Look<'_>, id: &str, value: &mut bool) {
    let label = look.i18n.tr(id);
    toggle(ui, look.theme, id, &label, value, ToggleKind::Checkbox, true);
}

/// One colour under its label.
fn render_color(ui: &mut Ui, look: &Look<'_>, id: &str, enabled: bool, value: &mut Color32) {
    let label = look.i18n.tr(id);
    field(ui, look.theme, &label, None, |ui| {
        let spec = ColorInputSpec {
            id,
            label: &label,
            enabled,
        };
        color_input(ui, look.theme, &spec, value);
    });
}

/// Initial and step values of scale and opacity.
fn render_options_size(ui: &mut Ui, look: &Look<'_>, d: &mut OptionsDraft) {
    // The numbers of the size card, then its switch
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
    // The placement names are translated by their stored key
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
    field(ui, look.theme, &name, None, |ui| {
        let spec = SelectSpec {
            id: "pin-opt-placement",
            label: &name,
            options: &options,
            placeholder: "",
            enabled: true,
            width: ui.available_width(),
        };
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
    // Three switches; the border numbers follow the border switch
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

/// The right column (the old footer stretched in its grid cell): the panel with its top line, Cancel and Save on its middle.
fn render_options_footer(ui: &mut Ui, look: &Look<'_>, column: Rect) -> Option<OptionsAction> {
    let palette = look.theme.palette();
    ui.painter().rect_filled(column, 0.0, palette.bg_panel);
    let line = Rect::from_min_size(column.min, Vec2::new(column.width(), 1.0));
    ui.painter().rect_filled(line, 0.0, palette.border);
    let row = Rect::from_center_size(
        column.center(),
        Vec2::new(column.width() - 2.0 * OPTIONS_PAD, H_MD),
    );
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    let mut child = ui.new_child(UiBuilder::new().max_rect(row).layout(layout));
    child.spacing_mut().item_spacing.x = SOURCE_GAP;
    let save = look.i18n.tr("pin-opt-save");
    let cancel = look.i18n.tr("pin-opt-cancel");
    let buttons = [
        ConfirmButton {
            id: "pin-opt-cancel",
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "pin-opt-save",
            label: &save,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    // The pressed button, left to right
    footer_buttons(&mut child, look.theme, &buttons, None, false)
        .map(|index| [OptionsAction::Cancel, OptionsAction::Save][index])
}
