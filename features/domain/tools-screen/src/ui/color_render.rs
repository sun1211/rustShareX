//! Drawing of the colour picker window (S-COM-06). Every branch is one `render_*` call (convention §8); what to show
//! was decided in `color_model`.

use super::color_model::{BoxId, ColorAction, ColorView};
use super::widgets::{Field, Look, render_button, render_field, render_primary, render_text};
use crate::color::field::{DrawStyle, field_pixel};
use crate::color::service::ColorCopyKind;
use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use sx_color::Rgba;
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::{
    MenuEntry, MenuItem, MenuKind, NumberFieldSpec, SelectOption, SelectSpec, Swatch, click_menu,
    number_field, select, swatch_row,
};

/// The side of the colour field in points.
pub const FIELD_SIDE: f32 = 256.0;
/// The width of the slider in points.
pub const SLIDER_WIDTH: f32 = 24.0;
/// Cells per side of the painted field (a coarse grid keeps the frame cheap).
const CELLS: usize = 32;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a ColorView,
}

/// The egui colour of a picker colour.
fn paint_color(c: Rgba) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

/// The fraction of `pos` inside `rect` along one axis, clamped to 0..=1 (the last pixel is 1).
fn fraction(pos: f32, min: f32, size: f32) -> f64 {
    f64::from(((pos - min) / (size - 1.0).max(1.0)).clamp(0.0, 1.0))
}

/// The cell grid of the field or slider, painted from the colour model.
fn paint_cells(ui: &Ui, rect: Rect, draw: &Draw<'_>, slider: bool) {
    // A slider is one column wide, the field is a square
    let (cols, rows) = if slider { (1, CELLS) } else { (CELLS, CELLS) };
    let cell = vec2(rect.width() / cols as f32, rect.height() / rows as f32);
    // One rectangle per cell, coloured by the pixel the mode draws there
    for row in 0..rows {
        for col in 0..cols {
            let x = (col as f64 + 0.5) / cols as f64;
            let y = (row as f64 + 0.5) / rows as f64;
            let color = field_pixel(draw.view.style, draw.view.color, x, y, slider);
            let origin = pos2(
                rect.left() + col as f32 * cell.x,
                rect.top() + row as f32 * cell.y,
            );
            ui.painter()
                .rect_filled(Rect::from_min_size(origin, cell), 0.0, paint_color(color));
        }
    }
}

/// A small ring marking the selected colour.
fn paint_marker(ui: &Ui, centre: Pos2) {
    ui.painter()
        .circle_stroke(centre, 6.0, Stroke::new(2.0, Color32::WHITE));
    ui.painter()
        .circle_stroke(centre, 7.5, Stroke::new(1.0, Color32::BLACK));
}

/// A zero-size marker node so tests can find where the colour sits.
fn render_marker(ui: &mut Ui, id: &str, centre: Pos2) {
    let rect = Rect::from_center_size(centre, Vec2::splat(12.0));
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    paint_marker(ui, centre);
    a11y::annotate(ui.ctx(), &response, id);
}

/// The 2D field: pressing or dragging edits the colour.
fn render_field_area(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(FIELD_SIDE), Sense::click_and_drag());
    paint_cells(ui, rect, draw, false);
    a11y::annotate(ui.ctx(), &response, "cp-field");
    // The pointer position while the button is held
    let held = response.is_pointer_button_down_on() || response.clicked();
    let pos = response.interact_pointer_pos().filter(|_| held);
    out.extend(pos.map(|p| {
        ColorAction::Field(
            fraction(p.x, rect.left(), rect.width()),
            fraction(p.y, rect.top(), rect.height()),
        )
    }));
    let (fx, fy) = draw.view.field_point;
    let centre = pos2(
        rect.left() + fx as f32 * rect.width(),
        rect.top() + fy as f32 * rect.height(),
    );
    render_marker(ui, "cp-field-marker", centre);
}

/// The 1D slider.
fn render_slider(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let (rect, response) = ui.allocate_exact_size(vec2(SLIDER_WIDTH, FIELD_SIDE), Sense::click_and_drag());
    paint_cells(ui, rect, draw, true);
    a11y::annotate(ui.ctx(), &response, "cp-slider");
    // The pointer position while the button is held
    let held = response.is_pointer_button_down_on() || response.clicked();
    let pos = response.interact_pointer_pos().filter(|_| held);
    out.extend(pos.map(|p| ColorAction::Slider(fraction(p.y, rect.top(), rect.height()))));
    let centre = pos2(
        rect.center().x,
        rect.top() + draw.view.slider_y as f32 * rect.height(),
    );
    render_marker(ui, "cp-slider-marker", centre);
}

/// The mode box.
fn render_mode(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let names: Vec<String> = DrawStyle::ALL
        .iter()
        .map(|s| draw.look.i18n.tr(&format!("cp-mode-{}", s.id().to_lowercase())))
        .collect();
    let options: Vec<SelectOption<'_>> = names
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let label = draw.look.i18n.tr("cp-mode");
    let spec = SelectSpec {
        id: "cp-mode",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: 140.0,
    };
    let mut selected = DrawStyle::ALL.iter().position(|s| *s == draw.view.style);
    // A new mode is reported by its index
    if select(ui, draw.look.theme, &spec, &mut selected).changed() {
        out.extend(selected.map(ColorAction::Mode));
    }
}

/// One numeric box with its caption.
fn render_number(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>, spec: (&str, BoxId, i32, f64)) {
    let (id, which, value, max) = spec;
    let label = draw.look.i18n.tr(id);
    let field = NumberFieldSpec {
        id,
        label: &label,
        min: 0.0,
        max,
        step: 1.0,
        enabled: true,
        width: 80.0,
        suffix: None,
    };
    let mut shown = f64::from(value);
    // A committed edit is reported as a whole number
    if number_field(ui, draw.look.theme, &field, &mut shown).changed() {
        out.push(ColorAction::Box(which, shown.round() as i32));
    }
}

/// One row: a caption and its box.
fn render_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ColorAction>,
    caption: &str,
    spec: (&str, BoxId, i32, f64),
) {
    ui.horizontal(|ui| {
        ui.label(caption);
        render_number(ui, draw, out, spec);
    });
}

/// The RGB and alpha boxes.
fn render_rgb(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    // The red, green, blue and alpha rows share the model boxes
    let b = &draw.view.boxes;
    render_row(ui, draw, out, "R", ("cp-red", BoxId::Red, b.red, 255.0));
    render_row(ui, draw, out, "G", ("cp-green", BoxId::Green, b.green, 255.0));
    render_row(ui, draw, out, "B", ("cp-blue", BoxId::Blue, b.blue, 255.0));
    render_row(ui, draw, out, "A", ("cp-alpha", BoxId::Alpha, b.alpha, 255.0));
}

/// The HSB boxes.
fn render_hsb(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let b = &draw.view.boxes;
    render_row(ui, draw, out, "H", ("cp-hue", BoxId::Hue, b.hue, 360.0));
    render_row(
        ui,
        draw,
        out,
        "S",
        ("cp-saturation", BoxId::Saturation, b.saturation, 100.0),
    );
    render_row(
        ui,
        draw,
        out,
        "B",
        ("cp-brightness", BoxId::Brightness, b.brightness, 100.0),
    );
}

/// The CMYK boxes.
fn render_cmyk(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    // The cyan, magenta, yellow and key rows share the model boxes
    let b = &draw.view.boxes;
    render_row(ui, draw, out, "C", ("cp-cyan", BoxId::Cyan, b.cyan, 100.0));
    render_row(
        ui,
        draw,
        out,
        "M",
        ("cp-magenta", BoxId::Magenta, b.magenta, 100.0),
    );
    render_row(ui, draw, out, "Y", ("cp-yellow", BoxId::Yellow, b.yellow, 100.0));
    render_row(ui, draw, out, "K", ("cp-key", BoxId::Key, b.key, 100.0));
}

/// The hex box (keeps half-typed text) and the decimal box.
fn render_hex(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let label = draw.look.i18n.tr("cp-hex");
    let field = Field {
        id: "cp-hex",
        label: &label,
        hint: "",
        kind: sx_ui_kit::widgets::TextKind::Single,
        enabled: true,
        width: 100.0,
    };
    render_field(ui, &draw.look, out, &field, &draw.view.hex, ColorAction::Hex);
}

/// The decimal box.
fn render_decimal(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let spec = (
        "cp-decimal",
        BoxId::Decimal,
        draw.view.boxes.decimal,
        16_777_215.0,
    );
    render_number(ui, draw, out, spec);
}

/// The nearest known colour's name.
fn render_name(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(ui, &draw.look, "cp-name", &draw.view.boxes.name);
}

/// One colour swatch; clicking reports `action` when it is clickable.
fn render_block(ui: &mut Ui, id: &str, color: Rgba) -> egui::Response {
    // A fixed-size clickable swatch filled with the colour
    let (rect, response) = ui.allocate_exact_size(vec2(48.0, 32.0), Sense::click());
    ui.painter().rect_filled(rect, 3.0, paint_color(color));
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(1.0, Color32::GRAY), StrokeKind::Inside);
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, id);
    response
}

/// The current colour.
fn render_current(ui: &mut Ui, draw: &Draw<'_>) {
    render_block(ui, "cp-current", draw.view.color);
}

/// The previous colour; a click swaps it back.
fn render_previous(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    // Only a colour that was replaced can be swapped back
    let Some(previous) = draw.view.previous else {
        return;
    };
    // A click swaps it with the current colour
    if render_block(ui, "cp-previous", previous).clicked() {
        out.push(ColorAction::SwapPrevious);
    }
}

/// The Copy menu.
fn render_copy(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    // The menu hangs off a button labelled in the current language
    let label = draw.look.i18n.tr("cp-copy");
    let button = sx_ui_kit::widgets::button(
        ui,
        draw.look.theme,
        "cp-copy",
        &label,
        sx_ui_kit::widgets::ButtonVariant::Default,
        false,
        true,
    );
    let labels: Vec<String> = ColorCopyKind::ALL
        .iter()
        .map(|k| draw.look.i18n.tr(&format!("cp-copy-{}", k.id())))
        .collect();
    let ids: Vec<String> = ColorCopyKind::ALL
        .iter()
        .map(|k| format!("cp-copy-menu-{}", k.id()))
        .collect();
    let entries: Vec<MenuEntry<'_>> = labels
        .iter()
        .zip(&ids)
        .map(|(label, id)| {
            MenuEntry::Item(MenuItem {
                id,
                label,
                icon: None,
                shortcut: None,
                kind: MenuKind::Normal,
                enabled: true,
            })
        })
        .collect();
    let picked = click_menu(&button, draw.look.theme, "cp-copy-menu", &entries);
    out.extend(
        picked
            .and_then(|i| ColorCopyKind::ALL.get(i))
            .map(|k| ColorAction::Copy(*k)),
    );
}

/// The eyedropper button.
fn render_pick_screen(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let id = ("cp-pick-screen", "cp-pick-screen");
    render_button(
        ui,
        &draw.look,
        out,
        id,
        ColorAction::PickScreen,
        !draw.view.picking,
    );
}

/// The clipboard button.
fn render_pick_clipboard(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let id = ("cp-pick-clipboard", "cp-pick-clipboard");
    render_button(ui, &draw.look, out, id, ColorAction::PickClipboard, true);
}

/// The two palette toggles; the shown one is drawn with the accent.
fn render_palettes(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.horizontal(|ui| {
        // Both toggles sit side by side, the recent one first
        let recent = ("cp-recent", "cp-recent");
        let standard = ("cp-standard", "cp-standard");
        render_toggle(ui, draw, out, recent, true);
        render_toggle(ui, draw, out, standard, false);
    });
}

/// One palette toggle button.
fn render_toggle(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>, id: (&str, &str), recent: bool) {
    let label = draw.look.i18n.tr(id.1);
    let active = draw.view.recent_selected == recent;
    let button = sx_ui_kit::widgets::button(
        ui,
        draw.look.theme,
        id.0,
        &label,
        sx_ui_kit::widgets::ButtonVariant::Default,
        active,
        true,
    );
    // A click selects that palette
    if button.clicked() {
        out.push(ColorAction::Palette(recent));
    }
}

/// The palette swatches (`cp-palette` holds `cp-swatch-N`).
fn render_palette(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let labels: Vec<String> = draw
        .view
        .swatches
        .iter()
        .map(|c| format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b))
        .collect();
    // Stable ids let tests and screen readers find each swatch
    let ids: Vec<String> = (0..labels.len()).map(|i| format!("cp-swatch-{i}")).collect();
    let swatches: Vec<Swatch<'_>> = draw
        .view
        .swatches
        .iter()
        .enumerate()
        .map(|(i, c)| Swatch {
            id: &ids[i],
            label: &labels[i],
            color: paint_color(*c),
            selected: false,
        })
        .collect();
    // The group role wraps the swatches for assistive tech
    let response = ui.scope(|ui| {
        a11y::describe_ui(ui, egui::accesskit::Role::Group, "cp-palette", "cp-palette");
        swatch_row(ui, draw.look.theme, &swatches)
    });
    out.extend(response.inner.map(ColorAction::Swatch));
}

/// OK and Cancel of the dialog mode.
fn render_dialog_buttons(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.horizontal(|ui| {
        render_primary(ui, &draw.look, out, ("cp-ok", "cp-ok"), ColorAction::Ok, true);
        render_button(
            ui,
            &draw.look,
            out,
            ("cp-cancel", "cp-cancel"),
            ColorAction::Cancel,
            true,
        );
    });
}

/// The three colour models side by side, which keeps the window short.
fn render_models(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| render_rgb(ui, draw, out));
        ui.vertical(|ui| render_hsb(ui, draw, out));
        ui.vertical(|ui| render_cmyk(ui, draw, out));
    });
}

/// The right column: swatches, boxes and tools.
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.vertical(|ui| {
        // Mode selector first, then current and previous colours, then the text boxes
        render_mode(ui, draw, out);
        ui.horizontal(|ui| {
            render_current(ui, draw);
            render_previous(ui, draw, out);
        });
        render_name(ui, draw);
        render_hex(ui, draw, out);
        render_decimal(ui, draw, out);
        render_models(ui, draw, out);
    });
}

/// The tool buttons under the field.
fn render_tools(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.horizontal(|ui| {
        render_copy(ui, draw, out);
        render_pick_screen(ui, draw, out);
        render_pick_clipboard(ui, draw, out);
    });
}

/// Draws the whole window and returns what the user asked for.
pub fn show_color(ui: &mut Ui, draw: &Draw<'_>) -> Vec<ColorAction> {
    // Actions collect here while the widgets draw
    let mut out = Vec::new();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                render_field_area(ui, draw, &mut out);
                render_slider(ui, draw, &mut out);
            });
            render_tools(ui, draw, &mut out);
        });
        render_side(ui, draw, &mut out);
    });
    render_palettes(ui, draw, &mut out);
    render_palette(ui, draw, &mut out);
    // The dialog mode adds OK and Cancel
    if draw.view.dialog {
        render_dialog_buttons(ui, draw, &mut out);
    }
    out
}
