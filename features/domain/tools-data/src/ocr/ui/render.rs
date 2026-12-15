//! Drawing of the OCR window and its services editor (S-TOOL-10). Every branch is one `render_*` call; what to show is
//! decided in `model` (convention §8).

use super::model::{OcrAction, OcrView};
use egui::{Context, RichText, TextureHandle, Ui, Vec2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_SM;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, NumberFieldSpec, OverlayCardSpec, SelectOption, SelectSpec,
    TextAreaSpec, TextFieldSpec, TextKind, TileTone, ToggleKind, button, button_ex, card, icon_button,
    number_field, overlay_card, progress_bar, select, text_area, text_field, toggle,
};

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

/// A text node with a stable id that tests and the accessibility tree can read.
fn render_text(ui: &mut Ui, draw: &Draw<'_>, id: &str, text: &str) {
    let color = draw.theme.palette().text;
    let label = ui.label(RichText::new(text).color(color));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A push button that reports `action` when clicked.
fn render_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<OcrAction>,
    (id, key): (&str, &str),
    action: OcrAction,
    enabled: bool,
) {
    let label = draw.i18n.tr(key);
    // A click reports the action
    if button(ui, draw.theme, id, &label, ButtonVariant::Default, false, enabled).clicked() {
        out.push(action);
    }
}

/// A switch row that reports the new value through `make`.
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
    if toggle(ui, draw.theme, id, &label, &mut on, ToggleKind::Switch, true).changed() {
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
        width: 220.0,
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
        width: 80.0,
        suffix: None,
    };
    let mut value = draw.view.scale;
    // An edited value is reported
    if number_field(ui, draw.theme, &spec, &mut value).changed() {
        out.push(OcrAction::Scale(value));
    }
}

/// The recognition card of the left column.
fn render_recognition(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    // The language group: heading, label and the picker
    render_text(ui, draw, "s-ocr-recognition", &draw.i18n.tr("ocr-recognition"));
    render_text(ui, draw, "s-ocr-language-label", &draw.i18n.tr("ocr-language"));
    render_language(ui, draw, out);
    let manage = ("s-ocr-manage-languages", "ocr-manage-languages");
    render_button(ui, draw, out, manage, OcrAction::ManageLanguages, true);
    render_button(ui, draw, out, ("s-ocr-help", "ocr-help"), OcrAction::Help, true);
    render_scale(ui, draw, out);
    let single = ("s-ocr-single", "ocr-single-line");
    render_switch(
        ui,
        draw,
        out,
        single,
        draw.view.single_line,
        OcrAction::SingleLine,
    );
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
        width: 180.0,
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
    if icon_button(ui, draw.theme, &spec).clicked() {
        out.push(OcrAction::EditServices);
    }
}

/// The services card of the left column.
fn render_services(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    // The services group: heading and the link picker with its buttons
    render_text(ui, draw, "s-ocr-services", &draw.i18n.tr("ocr-services"));
    ui.horizontal(|ui| {
        render_service(ui, draw, out);
        render_edit_services(ui, draw, out);
    });
    let after = ("s-ocr-close-after", "ocr-close-after");
    render_switch(ui, draw, out, after, draw.view.close_after, OcrAction::CloseAfter);
    let open = ("s-ocr-open-service", "ocr-open-service");
    render_button(ui, draw, out, open, OcrAction::OpenService, draw.view.has_text);
}

/// The left column: the two pickers and the cards.
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>) {
    // The side column: picture selection buttons first
    ui.horizontal(|ui| {
        let region = ("s-ocr-region", "ocr-select-region");
        render_button(ui, draw, out, region, OcrAction::SelectRegion, !draw.view.busy);
        let image = ("s-ocr-image", "ocr-select-image");
        render_button(ui, draw, out, image, OcrAction::SelectImage, !draw.view.busy);
    });
    card(ui, draw.theme, |ui| render_recognition(ui, draw, out));
    card(ui, draw.theme, |ui| render_services(ui, draw, out));
}

/// The progress bar and its percentage while a recognition runs.
fn render_progress(ui: &mut Ui, draw: &Draw<'_>) {
    progress_bar(ui, draw.theme, "s-ocr-progress-bar", None, 300.0);
    render_text(ui, draw, "s-ocr-progress", &draw.view.progress_text(draw.i18n));
}

/// The picture to recognize.
fn render_picture(ui: &mut Ui, draw: &Draw<'_>) {
    // The preview shows the picture when there is one, else an empty frame of the same size
    let label = draw.i18n.tr("ocr-picture");
    let size = Vec2::new(300.0, 140.0);
    // A loaded texture is drawn; without one the space is reserved
    let response = match draw.texture {
        Some(texture) => ui.add(
            egui::Image::new(texture)
                .max_size(size)
                .sense(egui::Sense::hover()),
        ),
        None => ui.allocate_response(size, egui::Sense::hover()),
    };
    a11y::annotate(ui.ctx(), &response, "s-ocr-picture");
    a11y::set_label(ui.ctx(), &response, &label);
}

/// The failure line.
fn render_error(ui: &mut Ui, draw: &Draw<'_>) {
    let text = draw.view.error.as_deref().unwrap_or_default();
    let label = ui.label(RichText::new(text).color(draw.theme.palette().error));
    a11y::annotate(ui.ctx(), &label, "s-ocr-error");
    a11y::set_label(ui.ctx(), &label, text);
}

/// The result box.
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
        width: 400.0,
    };
    text_area(ui, draw.theme, &spec, text);
}

/// The right column: result heading, progress, picture, text and error.
fn render_main(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OcrAction>, text: &mut String) {
    // The result column: header with copy, progress, preview, text and error
    ui.horizontal(|ui| {
        render_text(ui, draw, "s-ocr-result", &draw.i18n.tr("ocr-result"));
        render_button(
            ui,
            draw,
            out,
            ("s-ocr-copy", "ocr-copy-all"),
            OcrAction::CopyAll,
            draw.view.has_text,
        );
    });
    // Progress shows only while a run is active
    if draw.view.busy {
        render_progress(ui, draw);
    }
    // The preview shows only with a picture
    if draw.view.has_picture {
        render_picture(ui, draw);
    }
    render_result(ui, draw, text);
    // The error line shows only after a failure
    if draw.view.error.is_some() {
        render_error(ui, draw);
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
        render_small_button(
            ui,
            draw,
            out,
            ("s-ocre-new", "ocr-new", Icon::Plus),
            (OcrAction::EditorNew, true),
        );
        render_small_button(
            ui,
            draw,
            out,
            ("s-ocre-remove", "ocr-remove", Icon::Trash2),
            (OcrAction::EditorRemove, draw.view.has_link),
        );
        render_small_button(
            ui,
            draw,
            out,
            ("s-ocre-reset", "ocr-reset", Icon::RotateCcw),
            (OcrAction::EditorReset, true),
        );
    });
    render_editor_select(ui, draw, out);
    render_editor_name(ui, draw, out);
    render_editor_url(ui, draw, out);
}

/// A small button with its icon (`<Button size="sm">`); reports the action when pressed.
fn render_small_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<OcrAction>,
    (id, key, icon): (&str, &str, Icon),
    (action, enabled): (OcrAction, bool),
) {
    let label = draw.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_SM,
    };
    // A press reports the action
    if button_ex(ui, draw.theme, &spec).clicked() {
        out.push(action);
    }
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
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            render_side(ui, draw, &mut out);
        });
        ui.vertical(|ui| render_main(ui, draw, &mut out, text));
    });
    // The services editor is a window over the main one while editing
    if draw.view.editing {
        render_editor(ui.ctx(), draw, &mut out);
    }
    out
}
