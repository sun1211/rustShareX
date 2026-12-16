//! Drawing of the colour picker window (S-COM-06), laid out as `$TS color-picker-window.tsx`. Every branch is one `render_*`
//! call (convention §8); what to show was decided in `color_model`.

use super::color_model::{BoxId, ColorAction, ColorView, get_box_value};
use super::widgets::{Look, render_small_button, render_styled};
use crate::color::field::{DrawStyle, field_pixel};
use crate::color::service::ColorCopyKind;
use egui::{
    Align, Color32, ColorImage, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};
use sx_color::Rgba;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ConfirmButton, MenuEntry, MenuItem, MenuKind, NumberFieldSpec, SegmentSpec,
    SelectOption, SelectSpec, Swatch, TextFieldSpec, TextKind, click_menu, field, footer_buttons, form_row,
    menu_button, number_field, segmented_bar, select, swatch_grid, text_field, text_field_mono,
};

/// The size of the colour field (`FIELD_STYLE`).
const FIELD_SIZE: Vec2 = Vec2::new(250.0, 220.0);
/// The size of the slider (`SLIDER_STYLE`).
const SLIDER_SIZE: Vec2 = Vec2::new(16.0, 220.0);
/// The pixels of the painted field, scaled up to its size (`FIELD_W`, `FIELD_H`).
const PICTURE_W: usize = 150;
/// The pixels of the painted field and slider down.
const PICTURE_H: usize = 130;
/// Padding of the page (`.p20`).
const PAGE_PAD: i8 = 20;
/// Room between the blocks of the page and between the field group and the boxes (`.g16`).
const PAGE_GAP: f32 = 16.0;
/// Room between the field and the slider (`.g12`).
const FIELD_GAP: f32 = 12.0;
/// Room between rows and columns of the boxes (`.grid { gap: 8px }`).
const BOX_GAP: f32 = 8.0;
/// The height of one labelled box: the 18 px label, 6 px and the 34 px control.
const CELL_H: f32 = 58.0;
/// The width of the mode box (`.w-md`).
const MODE_WIDTH: f32 = 170.0;
/// The size of a current or previous swatch (`.sx-cp-current`).
const SWATCH: Vec2 = Vec2::new(48.0, 24.0);
/// Swatches across the palette (`.sx-cp-palette`).
const PALETTE_COLUMNS: usize = 12;

/// One box of the grid under the colour name.
#[derive(Clone, Copy)]
enum Cell {
    /// The hex text.
    Hex,
    /// A numeric box: its id, what it edits and its largest value.
    Number(&'static str, BoxId, f64),
}

/// The boxes in the old order, four to a row.
const BOXES: [Cell; 13] = [
    Cell::Hex,
    Cell::Number("cp-decimal", BoxId::Decimal, 16_777_215.0),
    Cell::Number("cp-alpha", BoxId::Alpha, 255.0),
    Cell::Number("cp-red", BoxId::Red, 255.0),
    Cell::Number("cp-green", BoxId::Green, 255.0),
    Cell::Number("cp-blue", BoxId::Blue, 255.0),
    Cell::Number("cp-hue", BoxId::Hue, 360.0),
    Cell::Number("cp-saturation", BoxId::Saturation, 100.0),
    Cell::Number("cp-brightness", BoxId::Brightness, 100.0),
    Cell::Number("cp-cyan", BoxId::Cyan, 100.0),
    Cell::Number("cp-magenta", BoxId::Magenta, 100.0),
    Cell::Number("cp-yellow", BoxId::Yellow, 100.0),
    Cell::Number("cp-key", BoxId::Key, 100.0),
];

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

/// The pixels of the field, or of the slider (one column), as the old canvas draws them.
fn get_picture(view: &ColorView, slider: bool) -> ColorImage {
    // The slider is one column, stretched across its width when painted
    let width = if slider { 1 } else { PICTURE_W };
    let mut pixels = Vec::with_capacity(width * PICTURE_H);
    // Every pixel is the colour that a click there would pick
    for y in 0..PICTURE_H {
        for x in 0..width {
            let fx = x as f64 / (PICTURE_W - 1) as f64;
            let fy = y as f64 / (PICTURE_H - 1) as f64;
            pixels.push(paint_color(field_pixel(view.style, view.color, fx, fy, slider)));
        }
    }
    ColorImage::new([width, PICTURE_H], pixels)
}

/// The field or slider picture as a texture, painted again only when the mode or the colour changed.
fn get_texture(ui: &Ui, view: &ColorView, id: &str, slider: bool) -> TextureHandle {
    // The picture depends on nothing but the mode and the colour
    let key = (view.style, [view.color.r, view.color.g, view.color.b]);
    let slot = egui::Id::unique(id);
    let held = ui.data(|d| d.get_temp::<((DrawStyle, [u8; 3]), TextureHandle)>(slot));
    held.filter(|(painted, _)| *painted == key)
        .map(|(_, texture)| texture)
        .unwrap_or_else(|| {
            let texture = ui
                .ctx()
                .load_texture(id, get_picture(view, slider), TextureOptions::LINEAR);
            ui.data_mut(|d| d.insert_temp(slot, (key, texture.clone())));
            texture
        })
}

/// The picture with the design's rounded corners and border.
fn paint_picture(ui: &Ui, rect: Rect, texture: &TextureHandle, border: Color32) {
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter().add(
        egui::epaint::RectShape::filled(rect, sx_ui_kit::theme::generated::RADIUS_MD, Color32::WHITE)
            .with_texture(texture.id(), whole),
    );
    ui.painter().rect_stroke(
        rect,
        sx_ui_kit::theme::generated::RADIUS_MD,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
}

/// The ring of the field marker (`.sx-cp-marker`: 14 px, white with a dark edge). egui lays a circle's stroke outside its
/// radius, so the radii here are the inner edges: white from 5 to 7, the dark edge from 7 to 8.
fn paint_field_marker(ui: &Ui, centre: Pos2) {
    ui.painter()
        .circle_stroke(centre, 7.0, Stroke::new(1.0, Color32::from_black_alpha(0x66)));
    ui.painter()
        .circle_stroke(centre, 5.0, Stroke::new(2.0, Color32::WHITE));
}

/// The bar of the slider marker (`.sx-cp-slider-marker`: 6 px high, 2 px past each side).
fn paint_slider_marker(ui: &Ui, centre: Pos2) {
    let bar = Rect::from_center_size(centre, vec2(SLIDER_SIZE.x + 4.0, 6.0));
    ui.painter().rect(
        bar,
        3.0,
        Color32::WHITE,
        Stroke::new(1.0, Color32::from_black_alpha(0x77)),
        StrokeKind::Outside,
    );
}

/// A small marker node so tests can find where the colour sits.
fn render_marker(ui: &mut Ui, id: &str, centre: Pos2, paint: fn(&Ui, Pos2)) {
    let rect = Rect::from_center_size(centre, Vec2::splat(12.0));
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    paint(ui, centre);
    a11y::annotate(ui.ctx(), &response, id);
}

/// The 2D field: pressing or dragging edits the colour.
fn render_field_area(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let (rect, response) = ui.allocate_exact_size(FIELD_SIZE, Sense::click_and_drag());
    let texture = get_texture(ui, draw.view, "cp-field-picture", false);
    paint_picture(ui, rect, &texture, draw.look.theme.palette().border_strong);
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
    render_marker(ui, "cp-field-marker", centre, paint_field_marker);
}

/// The 1D slider.
fn render_slider(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let (rect, response) = ui.allocate_exact_size(SLIDER_SIZE, Sense::click_and_drag());
    let texture = get_texture(ui, draw.view, "cp-slider-picture", true);
    paint_picture(ui, rect, &texture, draw.look.theme.palette().border_strong);
    a11y::annotate(ui.ctx(), &response, "cp-slider");
    // The pointer position while the button is held
    let held = response.is_pointer_button_down_on() || response.clicked();
    let pos = response.interact_pointer_pos().filter(|_| held);
    out.extend(pos.map(|p| ColorAction::Slider(fraction(p.y, rect.top(), rect.height()))));
    let centre = pos2(
        rect.center().x,
        rect.top() + draw.view.slider_y as f32 * rect.height(),
    );
    render_marker(ui, "cp-slider-marker", centre, paint_slider_marker);
}

/// The mode box with its caption in the left column.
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
        width: MODE_WIDTH,
    };
    let mut selected = DrawStyle::ALL.iter().position(|s| *s == draw.view.style);
    form_row(ui, draw.look.theme, &label, |ui| {
        // A new mode is reported by its index
        if select(ui, draw.look.theme, &spec, &mut selected).changed() {
            out.extend(selected.map(ColorAction::Mode));
        }
    });
}

/// The nearest known colour's name, in a box that cannot be edited.
fn render_name(ui: &mut Ui, draw: &Draw<'_>) {
    // The box is disabled: it only shows the name
    let label = draw.look.i18n.tr("cp-name");
    form_row(ui, draw.look.theme, &label, |ui| {
        let spec = TextFieldSpec {
            id: "cp-name",
            label: &label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: false,
            width: ui.available_width(),
        };
        let mut shown = draw.view.boxes.name.clone();
        text_field(ui, draw.look.theme, &spec, &mut shown);
    });
}

/// The hex box, which keeps half-typed text.
fn render_hex(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>, width: f32) {
    let label = draw.look.i18n.tr("cp-hex");
    let spec = TextFieldSpec {
        id: "cp-hex",
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width,
    };
    let mut text = draw.view.hex.clone();
    // An edit is reported with the new text
    if text_field_mono(ui, draw.look.theme, &spec, &mut text).changed() {
        out.push(ColorAction::Hex(text));
    }
}

/// One numeric box.
fn render_number(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ColorAction>,
    (id, which, max): (&str, BoxId, f64),
    width: f32,
) {
    let label = draw.look.i18n.tr(id);
    let spec = NumberFieldSpec {
        id,
        label: &label,
        min: 0.0,
        max,
        step: 1.0,
        enabled: true,
        width,
        suffix: None,
    };
    let mut shown = f64::from(get_box_value(&draw.view.boxes, which));
    // A committed edit is reported as a whole number
    if number_field(ui, draw.look.theme, &spec, &mut shown).changed() {
        out.push(ColorAction::Box(which, shown.round() as i32));
    }
}

/// The control of one box of the grid.
fn render_control(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>, cell: Cell, width: f32) {
    // A text box for the hex value, a number box for everything else
    match cell {
        Cell::Hex => render_hex(ui, draw, out, width),
        Cell::Number(id, which, max) => render_number(ui, draw, out, (id, which, max), width),
    }
}

/// The caption key of one box.
fn get_cell_key(cell: Cell) -> &'static str {
    // The number boxes are named after their ids
    match cell {
        Cell::Hex => "cp-hex",
        Cell::Number(id, _, _) => id,
    }
}

/// The boxes, four to a row, each under its caption.
fn render_grid(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let columns = 4.0;
    let width = (ui.available_width() - (columns - 1.0) * BOX_GAP) / columns;
    // One row per four boxes
    for row in BOXES.chunks(4) {
        ui.horizontal_top(|ui| {
            // Each box in a column of its own
            for cell in row {
                let label = draw.look.i18n.tr(get_cell_key(*cell));
                let size = vec2(width, CELL_H);
                ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width);
                    field(ui, draw.look.theme, &label, None, |ui| {
                        render_control(ui, draw, out, *cell, width);
                    });
                });
            }
        });
    }
}

/// The right column: mode, name and the boxes.
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.spacing_mut().item_spacing = Vec2::splat(BOX_GAP);
    render_mode(ui, draw, out);
    render_name(ui, draw);
    render_grid(ui, draw, out);
}

/// The field, the slider and the boxes side by side.
fn render_upper(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = FIELD_GAP;
        render_field_area(ui, draw, out);
        render_slider(ui, draw, out);
        // The boxes stand 16 from the slider, 4 more than the field does
        ui.add_space(PAGE_GAP - FIELD_GAP);
        ui.vertical(|ui| render_side(ui, draw, out));
    });
}

/// A caption of the swatch row.
fn render_caption(ui: &mut Ui, draw: &Draw<'_>, id: &str, key: &str) {
    let text = draw.look.i18n.tr(key);
    let rich = RichText::new(&text)
        .font(sx_ui_kit::fonts::font(13.0, 500))
        .color(draw.look.theme.palette().text);
    render_styled(ui, id, &text, rich);
}

/// One colour swatch with the design's border.
fn render_block(ui: &mut Ui, draw: &Draw<'_>, id: &str, color: Rgba) -> egui::Response {
    // A fixed-size clickable swatch filled with the colour
    let (rect, response) = ui.allocate_exact_size(SWATCH, Sense::click());
    ui.painter().rect(
        rect,
        5.0,
        paint_color(color),
        Stroke::new(1.0, draw.look.theme.palette().border_strong),
        StrokeKind::Inside,
    );
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, id);
    response
}

/// The current colour.
fn render_current(ui: &mut Ui, draw: &Draw<'_>) {
    render_caption(ui, draw, "cp-current-caption", "cp-current");
    render_block(ui, draw, "cp-current", draw.view.color);
}

/// The previous colour; a click swaps it back.
fn render_previous(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    // Only a colour that was replaced can be swapped back
    let Some(previous) = draw.view.previous else {
        return;
    };
    render_caption(ui, draw, "cp-previous-caption", "cp-previous");
    // A click swaps it with the current colour
    if render_block(ui, draw, "cp-previous", previous).clicked() {
        out.push(ColorAction::SwapPrevious);
    }
}

/// The Copy button and its menu.
fn render_copy(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    // The menu hangs off a button labelled in the current language
    let label = draw.look.i18n.tr("cp-copy");
    let spec = ButtonSpec {
        id: "cp-copy",
        label: &label,
        icon: Some(Icon::Copy),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    };
    let button = menu_button(ui, draw.look.theme, &spec);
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

/// The eyedropper and clipboard buttons, at the right end of the swatch row.
fn render_tools(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        // Laid from the right, so the clipboard button comes first
        render_small_button(
            ui,
            &draw.look,
            out,
            ("cp-pick-clipboard", "cp-pick-clipboard"),
            (Icon::ClipboardPaste, false),
            (ColorAction::PickClipboard, true),
        );
        render_small_button(
            ui,
            &draw.look,
            out,
            ("cp-pick-screen", "cp-pick-screen"),
            (Icon::Pipette, false),
            (ColorAction::PickScreen, !draw.view.picking),
        );
    });
}

/// The swatches, the Copy menu and the two tools.
fn render_swatch_row(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let size = vec2(ui.available_width(), H_SM);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().interact_size.y = H_SM;
        ui.spacing_mut().item_spacing.x = BOX_GAP;
        render_current(ui, draw);
        render_previous(ui, draw, out);
        // The Copy button stands 16 from the swatches
        ui.add_space(PAGE_GAP - BOX_GAP);
        render_copy(ui, draw, out);
        render_tools(ui, draw, out);
    });
}

/// The recent / standard tabs.
fn render_palettes(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let labels = [draw.look.i18n.tr("cp-recent"), draw.look.i18n.tr("cp-standard")];
    let specs: Vec<SegmentSpec<'_>> = ["cp-recent", "cp-standard"]
        .iter()
        .zip(&labels)
        .map(|(id, label)| SegmentSpec {
            id,
            label,
            icon: None,
            enabled: true,
        })
        .collect();
    let mut selected = usize::from(!draw.view.recent_selected);
    // A click on the other tab changes the palette
    if segmented_bar(
        ui,
        draw.look.theme,
        "cp-palettes",
        &labels[0],
        &specs,
        &mut selected,
    ) {
        out.push(ColorAction::Palette(selected == 0));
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
        swatch_grid(ui, draw.look.theme, &swatches, PALETTE_COLUMNS)
    });
    out.extend(response.inner.map(ColorAction::Swatch));
}

/// The three blocks of the page, one under another.
fn render_page(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    ui.spacing_mut().item_spacing.y = PAGE_GAP;
    render_upper(ui, draw, out);
    render_swatch_row(ui, draw, out);
    // The tabs and their swatches sit closer together than the blocks
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = BOX_GAP;
        render_palettes(ui, draw, out);
        render_palette(ui, draw, out);
    });
}

/// Cancel and OK of the dialog mode.
fn render_answers(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let cancel = draw.look.i18n.tr("cp-cancel");
    let ok = draw.look.i18n.tr("cp-ok");
    let buttons = [
        ConfirmButton {
            id: "cp-cancel",
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "cp-ok",
            label: &ok,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    let size = vec2(ui.available_width(), H_MD);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        let pressed = footer_buttons(ui, draw.look.theme, &buttons, None, false);
        // The first button is Cancel, the second OK
        let answers = [ColorAction::Cancel, ColorAction::Ok];
        out.extend(pressed.and_then(|i| answers.get(i).cloned()));
    });
}

/// The footer bar with the answers of the dialog mode.
fn render_footer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    let bar = egui::Frame::new()
        .fill(draw.look.theme.palette().bg_panel)
        .inner_margin(egui::Margin::symmetric(16, 12));
    egui::Panel::bottom("cp-footer")
        .frame(bar)
        .show(ui, |ui| render_answers(ui, draw, out));
}

/// The page, scrolling when the window is too small for it.
fn render_scroll(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ColorAction>) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(PAGE_PAD))
                .show(ui, |ui| render_page(ui, draw, out));
        });
}

/// Draws the whole window and returns what the user asked for.
pub fn show_color(ui: &mut Ui, draw: &Draw<'_>) -> Vec<ColorAction> {
    // Actions collect here while the widgets draw
    let mut out = Vec::new();
    // The dialog mode adds its footer first, so the page takes what is left
    if draw.view.dialog {
        render_footer(ui, draw, &mut out);
    }
    render_scroll(ui, draw, &mut out);
    out
}
