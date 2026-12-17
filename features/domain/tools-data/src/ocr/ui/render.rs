//! Drawing of the OCR window and its services editor (S-TOOL-10). Every branch is one `render_*` call; what to show is
//! decided in `model` (convention §8).

use super::model::{OcrAction, OcrView};
use egui::{Align, Context, Layout, Rect, RichText, TextureHandle, Ui, vec2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_MD, H_SM, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, IconButtonSpec, NumberFieldSpec, OverlayCardSpec, Pane,
    SelectOption, SelectSpec, TextAreaSpec, TextFieldSpec, TextKind, TileTone, ToolPart, ToolSpec, button,
    button_wide, card_action, checker_cells, icon_button_sized, number_field, overlay_card, progress_bar,
    select, switch_row, text_area_filling, text_field, tool_frame, tool_row,
};

/// The left column (`.tool-side`) and the result column (`.tool-main`).
const SIDE: Pane = Pane {
    width: 320.0,
    pad: 16,
    gap: 12.0,
};
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 8.0,
};
/// The gap between the two picture buttons, and between the service box and its button (`.g8`, `.g6`).
const PICK_GAP: f32 = 8.0;
const SERVICE_GAP: f32 = 6.0;
/// The widths of the scale field (`.w-sm`) and the service box (`.w-md`).
const SCALE_WIDTH: f32 = 110.0;
const SERVICE_WIDTH: f32 = 170.0;
/// The height of the picture box (`.tool-ocr-picture`).
const PICTURE_HEIGHT: f32 = 120.0;
/// What the failure line takes under the result box, the least that box keeps, and the line's own extra space.
const ERROR_ROOM: f32 = 26.0;
const RESULT_MIN: f32 = 80.0;
const ERROR_TOP: f32 = 2.0;
/// The height of the failure line (`.err`, 12 px text).
const ERROR_LINE: f32 = 16.0;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// What to show.
    pub view: &'a OcrView,
    /// The uploaded picture.
    pub texture: Option<&'a TextureHandle>,
}

/// A button with its glyph: `height` high and `width` wide (0 hugs its words); a click reports `action`.
fn render_push(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<OcrAction>,
    (id, key, icon): (&str, &str, Option<Icon>),
    (action, enabled, height, width): (OcrAction, bool, f32, f32),
) {
    let label = draw.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height,
    };
    // A press reports the action
    if button_wide(ui, draw.theme, &spec, width).clicked() {
        out.push(action);
    }
}

/// A bordered switch row that reports the new value through `make`.
fn render_switch(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<OcrAction>,
    (id, key): (&str, &str),
    value: bool,
    make: fn(bool) -> OcrAction,
) {
    let label = draw.i18n.tr(key);
    let mut on = value;
    // A flip reports the new value
    if switch_row(ui, draw.theme, id, &label, &mut on, true).clicked() {
        out.push(make(on));
    }
}

/// The select box of the languages.
fn render_language(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let options: Vec<SelectOption<'_>> = draw
        .view
        .language_labels
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let label = draw.i18n.tr("ocr-language");
    let spec = SelectSpec {
        id: "s-ocr-language",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: draw.view.has_languages,
        width: ui.available_width(),
    };
    let mut selected = draw.view.language_selected;
    // A new choice is reported by its index
    if select(ui, draw.theme, &spec, &mut selected).changed() {
        out.extend(selected.map(OcrAction::Language));
    }
}

/// The scale factor field.
fn render_scale(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let label = draw.i18n.tr("ocr-scale");
    let spec = NumberFieldSpec {
        id: "s-ocr-scale",
        label: &label,
        min: 1.0,
        max: 4.0,
        step: 0.5,
        enabled: true,
        width: SCALE_WIDTH,
        suffix: None,
    };
    let mut value = draw.view.scale;
    // An edited value is reported
    if number_field(ui, draw.theme, &spec, &mut value).changed() {
        out.push(OcrAction::Scale(value));
    }
}

/// The recognition card: language, its pack manager and help, the scale and the two switches.
fn render_recognition(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let language = draw.i18n.tr("ocr-language");
    tool_row(ui, draw.theme, &language, |ui| render_language(ui, draw, out));
    // The buttons are as wide as the card
    let width = ui.available_width();
    let manage = ("s-ocr-manage-languages", "ocr-manage-languages", None);
    let manage_how = (OcrAction::ManageLanguages, true, H_SM, width);
    render_push(ui, draw, out, manage, manage_how);
    let help = ("s-ocr-help", "ocr-help", Some(Icon::CircleHelp));
    render_push(ui, draw, out, help, (OcrAction::Help, true, H_SM, width));
    // Then the scale and the two switches
    let scale = draw.i18n.tr("ocr-scale");
    tool_row(ui, draw.theme, &scale, |ui| render_scale(ui, draw, out));
    let single = ("s-ocr-single", "ocr-single-line");
    let on = draw.view.single_line;
    render_switch(ui, draw, out, single, on, OcrAction::SingleLine);
    let copy = ("s-ocr-autocopy", "ocr-auto-copy");
    render_switch(ui, draw, out, copy, draw.view.auto_copy, OcrAction::AutoCopy);
}

/// The select box of the services.
fn render_service(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let options: Vec<SelectOption<'_>> = draw
        .view
        .link_names
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let label = draw.i18n.tr("ocr-service");
    let spec = SelectSpec {
        id: "s-ocr-service",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: SERVICE_WIDTH,
    };
    let mut selected = draw.view.link_selected;
    // A new choice is reported by its index
    if select(ui, draw.theme, &spec, &mut selected).changed() {
        out.extend(selected.map(OcrAction::Service));
    }
}

/// The edit-services icon button.
fn render_edit_services(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let label = draw.i18n.tr("ocr-edit-services");
    let spec = IconButtonSpec {
        id: "s-ocr-edit-services",
        icon: Icon::Settings,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
    };
    // A click opens the editor
    if icon_button_sized(ui, draw.theme, &spec, H_SM).clicked() {
        out.push(OcrAction::EditServices);
    }
}

/// The services card: the service and its editor, closing after, and opening it.
fn render_services(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SERVICE_GAP;
        render_service(ui, draw, out);
        render_edit_services(ui, draw, out);
    });
    let after = ("s-ocr-close-after", "ocr-close-after");
    render_switch(ui, draw, out, after, draw.view.close_after, OcrAction::CloseAfter);
    // Opening is the card's last, full-width button
    let open = ("s-ocr-open-service", "ocr-open-service", Some(Icon::ExternalLink));
    let how = (
        OcrAction::OpenService,
        draw.view.has_text,
        H_MD,
        ui.available_width(),
    );
    render_push(ui, draw, out, open, how);
}

/// One card of the left column, its glyph beside its title.
fn render_section(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, key, icon): (&str, &str, Icon),
    body: impl FnOnce(&mut Ui),
) {
    let title = draw.i18n.tr(key);
    let head = CardActionSpec {
        id,
        title: &title,
        icon: Some(icon),
    };
    card_action(ui, draw.theme, &head, |_| {}, body);
}

/// The left column, scrolling when the window is too low for it (`.tool-side { overflow: auto }`).
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let area = egui::ScrollArea::vertical().auto_shrink(false);
    area.show(ui, |ui| render_side_rows(ui, draw, out));
}

/// The rows of the left column: the two picture buttons and the cards.
fn render_side_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    // Picking is off while a recognition runs.
    // The row is as low as its small buttons
    let size = vec2(ui.available_width(), H_SM);
    let row = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(size, row, |ui| {
        ui.spacing_mut().item_spacing.x = PICK_GAP;
        let idle = !draw.view.busy;
        let region = ("s-ocr-region", "ocr-select-region", Some(Icon::Scan));
        render_push(ui, draw, out, region, (OcrAction::SelectRegion, idle, H_SM, 0.0));
        let image = ("s-ocr-image", "ocr-select-image", Some(Icon::Image));
        render_push(ui, draw, out, image, (OcrAction::SelectImage, idle, H_SM, 0.0));
    });
    let recognition = ("s-ocr-recognition", "ocr-recognition", Icon::ScanText);
    render_section(ui, draw, recognition, |ui| render_recognition(ui, draw, out));
    let services = ("s-ocr-services", "ocr-services", Icon::Globe);
    render_section(ui, draw, services, |ui| render_services(ui, draw, out));
}

/// The progress bar and its percentage while a recognition runs.
fn render_progress(ui: &mut Ui, draw: &Draw<'_>) {
    // The line only exists while a run is active
    if !draw.view.busy {
        return;
    }
    let width = ui.available_width();
    progress_bar(ui, draw.theme, "s-ocr-progress-bar", None, width);
    let text = draw.view.progress_text(draw.i18n);
    let ink = draw.theme.palette().text_secondary;
    render_line(
        ui,
        "s-ocr-progress",
        &text,
        RichText::new(&text).size(12.0).color(ink),
    );
}

/// A line of text that tests and screen readers find by `id`.
fn render_line(ui: &mut Ui, id: &str, text: &str, words: RichText) {
    let label = ui.label(words);
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The picture to recognize, on the checker board, never enlarged.
fn render_picture(ui: &mut Ui, draw: &Draw<'_>) {
    // Without a picture the result box starts right under the heading
    if !draw.view.has_picture {
        return;
    }
    let size = vec2(ui.available_width(), PICTURE_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let name = draw.i18n.tr("ocr-picture");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &name));
    a11y::annotate(ui.ctx(), &response, "s-ocr-picture");
    a11y::set_label(ui.ctx(), &response, &name);
    let palette = draw.theme.palette();
    // Two colours in turn, as under every preview, starting inside the border
    for (cell, second) in checker_cells(rect.shrink(1.0)) {
        let fill = [palette.checker_a, palette.checker_b][usize::from(second)];
        ui.painter().rect_filled(cell, 0.0, fill);
    }
    let line = egui::Stroke::new(1.0, palette.border);
    ui.painter()
        .rect_stroke(rect, RADIUS_SM, line, egui::StrokeKind::Inside);
    render_texture(ui, draw, rect);
}

/// The loaded picture in the middle of `rect`, shrunk when it does not fit.
fn render_texture(ui: &Ui, draw: &Draw<'_>, rect: Rect) {
    // Nothing is painted until the texture is there
    let Some(texture) = draw.texture else {
        return;
    };
    let full = texture.size_vec2();
    let scale = (rect.width() / full.x).min(rect.height() / full.y).min(1.0);
    let target = Rect::from_center_size(rect.center(), full * scale);
    let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter()
        .image(texture.id(), target, whole, egui::Color32::WHITE);
}

/// The failure line: a warning glyph and the reason.
fn render_error(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a failure has the line
    let Some(text) = draw.view.error.as_deref() else {
        return;
    };
    ui.add_space(ERROR_TOP);
    // One 16 px line, not the height of a control
    let size = vec2(ui.available_width(), ERROR_LINE);
    let row = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(size, row, |ui| {
        ui.spacing_mut().item_spacing.x = SERVICE_GAP;
        let ink = draw.theme.palette().error;
        ui.add(Icon::TriangleAlert.image(14.0).tint(ink));
        render_line(ui, "s-ocr-error", text, RichText::new(text).size(12.0).color(ink));
    });
}

/// The result box, taking what the failure line leaves.
fn render_result(ui: &mut Ui, draw: &Draw<'_>, text: &mut String) {
    let label = draw.i18n.tr("ocr-result");
    let spec = TextAreaSpec {
        id: "s-ocr-text",
        label: &label,
        hint: "",
        rows: 10,
        read_only: false,
        mono: false,
        enabled: true,
        width: ui.available_width(),
    };
    // Room for the failure line only when there is one
    let room = f32::from(u8::from(draw.view.error.is_some())) * ERROR_ROOM;
    let height = (ui.available_height() - room).max(RESULT_MIN);
    text_area_filling(ui, draw.theme, &spec, height, text);
}

/// The result heading with Copy all at the right.
fn render_result_head(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let size = vec2(ui.available_width(), H_SM);
    let row = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(size, row, |ui| {
        let title = draw.i18n.tr("ocr-result");
        let words = RichText::new(&title)
            .font(fonts::font(15.0, 600))
            .color(draw.theme.palette().text);
        render_line(ui, "s-ocr-result", &title, words);
        // Copy all sits at the right end
        let right = Layout::right_to_left(Align::Center);
        ui.with_layout(right, |ui| {
            let copy = ("s-ocr-copy", "ocr-copy-all", Some(Icon::Copy));
            let how = (OcrAction::CopyAll, draw.view.has_text, H_SM, 0.0);
            render_push(ui, draw, out, copy, how);
        });
    });
}

/// The result column: header, progress, picture, text and failure.
fn render_main(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>, text: &mut String) {
    // Top to bottom, as the old column
    render_result_head(ui, draw, out);
    render_progress(ui, draw);
    render_picture(ui, draw);
    render_result(ui, draw, text);
    render_error(ui, draw);
}

/// The window has a left column and a middle; the other parts are unused.
fn render_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>, text: &mut String, part: ToolPart) {
    // One column per part
    match part {
        ToolPart::Left => render_side(ui, draw, out),
        ToolPart::Centre => render_main(ui, draw, out, text),
        ToolPart::Toolbar | ToolPart::Footer | ToolPart::Right => {}
    }
}

/// The link name field of the editor.
fn render_editor_name(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let label = draw.i18n.tr("ocr-name");
    let spec = TextFieldSpec {
        id: "s-ocre-name",
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: draw.view.has_link,
        width: ui.available_width(),
    };
    let mut value = draw.view.link_name.clone();
    // An edit is reported with the new name
    if text_field(ui, draw.theme, &spec, &mut value).changed() {
        out.push(OcrAction::EditorName(value));
    }
}

/// The link URL field of the editor.
fn render_editor_url(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let label = draw.i18n.tr("ocr-url");
    let hint = draw.i18n.tr("ocr-url-hint");
    let spec = TextFieldSpec {
        id: "s-ocre-url",
        label: &label,
        hint: &hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: draw.view.has_link,
        width: ui.available_width(),
    };
    let mut value = draw.view.link_url.clone();
    // An edit is reported with the new URL
    if text_field(ui, draw.theme, &spec, &mut value).changed() {
        out.push(OcrAction::EditorUrl(value));
    }
}

/// The service picker of the editor.
fn render_editor_select(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let options: Vec<SelectOption<'_>> = draw
        .view
        .link_names
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let label = draw.i18n.tr("ocr-service");
    let spec = SelectSpec {
        id: "s-ocre-select",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: ui.available_width(),
    };
    let mut selected = draw.view.link_selected;
    // A new choice is reported by its index
    if select(ui, draw.theme, &spec, &mut selected).changed() {
        out.extend(selected.map(OcrAction::EditorSelect));
    }
}

/// The body of the editor dialog: the new/remove/reset row, then the fields of the link.
fn render_editor_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    // The three small buttons sit 6 px apart (`.h.g6`)
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let new = ("s-ocre-new", "ocr-new", Some(Icon::Plus));
        render_push(ui, draw, out, new, (OcrAction::EditorNew, true, H_SM, 0.0));
        let remove = ("s-ocre-remove", "ocr-remove", Some(Icon::Trash2));
        let how = (OcrAction::EditorRemove, draw.view.has_link, H_SM, 0.0);
        render_push(ui, draw, out, remove, how);
        let reset = ("s-ocre-reset", "ocr-reset", Some(Icon::RotateCcw));
        render_push(ui, draw, out, reset, (OcrAction::EditorReset, true, H_SM, 0.0));
    });
    render_editor_select(ui, draw, out);
    render_editor_name(ui, draw, out);
    render_editor_url(ui, draw, out);
}

/// The footer: the primary Close.
fn render_editor_footer(ui: &mut Ui, draw: &Draw<'_>) -> bool {
    let label = draw.i18n.tr("ocr-close");
    button(
        ui,
        draw.theme,
        "s-ocre-close",
        &label,
        ButtonVariant::Default,
        true,
        true,
    )
    .clicked()
}

/// The Edit services overlay (`ocr-window.tsx:185`): 560 wide, a `globe` tile with the title and a ghost close `x`, the editor,
/// and a footer with the primary Close; Escape, a press outside and either Close button close the editor.
fn render_editor(ctx: &Context, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    let title = draw.i18n.tr("ocr-edit-services");
    let close = draw.i18n.tr("ocr-close");
    let spec = OverlayCardSpec {
        id: "s-ocr-editor",
        title: &title,
        width: 560.0,
        icon: Icon::Globe,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: Some("s-ocre-head-close"),
        close_label: &close,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let outcome = overlay_card(
        ctx,
        draw.theme,
        &spec,
        |ui, _| render_editor_body(ui, draw, out),
        |ui, _| render_editor_footer(ui, draw),
    );
    // The footer's Close, the head's close, Escape or a press outside all close the editor
    if outcome.foot || outcome.close || outcome.cancelled {
        out.push(OcrAction::EditorClose);
    }
}

/// The OCR window: two columns and, when asked, the editor overlay. Returns what the user asked for.
pub fn show_ocr(ui: &mut Ui, draw: &Draw<'_>, text: &mut String) -> Vec<OcrAction> {
    let mut out = Vec::new();
    // Nothing is drawn until the options arrive
    if !draw.view.ready {
        return out;
    }
    let spec = ToolSpec {
        id: "s-ocr",
        toolbar: false,
        left: Some(SIDE),
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, draw.theme, &spec, |ui, part| {
        render_part(ui, draw, &mut out, text, part);
    });
    // The services editor is a window over the main one while editing
    if draw.view.editing {
        render_editor(ui.ctx(), draw, &mut out);
    }
    out
}
