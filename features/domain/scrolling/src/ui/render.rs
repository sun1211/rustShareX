//! Drawing of the scrolling capture window (S-CAP-03). Each branch of an `if`/`match` is one `render_*` call.

use super::model::{StatusLead, WindowView, amount_key, method_key, method_values};
use egui::{Color32, Response, RichText, TextureHandle, Ui};
use sx_kernel::i18n::I18n;
use sx_stitching::ScrollingOptions;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_SM, ICON_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, NumberFieldSpec, SelectOption, SelectSpec, StatusKind,
    ToggleKind, button, button_ex, empty_block, icon_button_sized, number_field, select, status_bar_with,
    toggle,
};

/// Everything a screen is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// What the user did in one frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScrollAction {
    /// Capture or Stop.
    StartStop,
    /// Upload the result.
    Upload,
    /// Copy the result.
    Copy,
    /// Open the help page.
    Help,
    /// OK in the options: save this draft.
    SaveOptions(ScrollingOptions),
}

/// The draft of the options overlay; `None` while it is closed.
#[derive(Clone, Debug, Default)]
pub struct WindowState {
    /// The options being edited.
    pub draft: Option<ScrollingOptions>,
}

/// The toolbar band (`.toolbar`: 6 px above and below, 10 px at the sides, the toolbar colour, a line along its bottom).
fn get_toolbar_frame(look: &Look<'_>) -> egui::Frame {
    egui::Frame::new()
        .fill(look.theme.palette().bg_toolbar)
        // 6 above and below the buttons, and below them the point of the bottom line (`.toolbar` with its border)
        .inner_margin(egui::Margin {
            left: 10,
            right: 10,
            top: 6,
            bottom: 7,
        })
}

/// One small toolbar button (28 px) with its glyph; `(id, label key, glyph)` and `(look, enabled)`.
fn render_toolbar_button(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key, icon): (&str, &str, Icon),
    (variant, enabled): (ButtonVariant, bool),
) -> Response {
    let label = look.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: Some(icon),
        hint: None,
        variant,
        active: false,
        enabled,
        height: H_SM,
    };
    button_ex(ui, look.theme, &spec)
}

/// The help: a ghost button with the glyph only; its words are the tooltip and the accessible name.
fn render_help_button(ui: &mut Ui, look: &Look<'_>) -> Response {
    let label = look.i18n.tr("scrolling-help");
    let spec = IconButtonSpec {
        id: "sc-help",
        icon: Icon::CircleHelp,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled: true,
    };
    icon_button_sized(ui, look.theme, &spec, H_SM)
}

/// Capture, Upload and Copy on the left; after the spacer Options and the help at the right end.
fn render_toolbar(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &WindowView,
    options: ScrollingOptions,
    state: &mut WindowState,
    actions: &mut Vec<ScrollAction>,
) {
    let band = get_toolbar_frame(look).show(ui, |ui| {
        // The band spans the window; its row is as high as its small buttons and they sit 4 px apart
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = H_SM;
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.horizontal(|ui| {
            let capture = render_toolbar_button(
                ui,
                look,
                ("sc-capture", view.capture_key, view.capture_icon),
                (view.capture_variant, view.capture_enabled),
            );
            let upload = render_toolbar_button(
                ui,
                look,
                ("sc-upload", "scrolling-upload", Icon::CloudUpload),
                (ButtonVariant::Default, view.result_enabled),
            );
            let copy = render_toolbar_button(
                ui,
                look,
                ("sc-copy", "scrolling-copy", Icon::Copy),
                (ButtonVariant::Default, view.result_enabled),
            );
            // The rest is laid out from the right edge, so the help is added first
            let (opts, help) = ui
                .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let help = render_help_button(ui, look);
                    let opts = render_toolbar_button(
                        ui,
                        look,
                        ("sc-options", "scrolling-options", Icon::SlidersHorizontal),
                        (ButtonVariant::Default, view.options_enabled),
                    );
                    (opts, help)
                })
                .inner;
            // Each click of the frame becomes one action
            for (clicked, action) in [
                (capture.clicked(), ScrollAction::StartStop),
                (upload.clicked(), ScrollAction::Upload),
                (copy.clicked(), ScrollAction::Copy),
                (help.clicked(), ScrollAction::Help),
            ] {
                actions.extend(clicked.then_some(action));
            }
            // Options open a draft of the stored options
            if opts.clicked() {
                state.draft = Some(options);
            }
        });
    });
    // The line along the bottom of the band
    let rect = band.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, look.theme.palette().border),
    );
}

/// The empty hint, or the stitched picture.
fn render_preview(ui: &mut Ui, look: &Look<'_>, view: &WindowView, texture: Option<&TextureHandle>) {
    // A missing value ends the step here
    let Some(texture) = texture.filter(|_| view.has_preview) else {
        render_empty(ui, look, view);
        // Nothing more to do on this path
        return;
    };
    egui::ScrollArea::vertical().show(ui, |ui| {
        let size = texture.size_vec2();
        let scale = (ui.available_width() / size.x).min(1.0);
        let image = ui.add(egui::Image::new(texture).fit_to_exact_size(size * scale));
        sx_ui_kit::a11y::annotate(ui.ctx(), &image, "sc-preview");
    });
}

/// The empty state: the scan frame glyph, the title and, while a capture works, "Capturing..." under it (`EmptyBlock`).
fn render_empty(ui: &mut Ui, look: &Look<'_>, view: &WindowView) {
    let title = look.i18n.tr("scrolling-empty");
    let hint = view.empty_hint.map(|key| look.i18n.tr(key)).unwrap_or_default();
    empty_block(ui, look.theme, "sc-empty", Icon::ScanLine, &title, &hint);
}

/// The size of a finished capture.
fn render_size(ui: &mut Ui, size: &str) {
    let label = ui.label(RichText::new(size).monospace());
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "sc-size");
}

/// The colour of a status glyph: its tone, or the secondary text colour of the neutral one.
fn get_status_colour(theme: &Theme, tone: Option<StatusKind>) -> Color32 {
    let p = theme.palette();
    // One colour per tone
    match tone {
        None => p.text_secondary,
        Some(StatusKind::Success) => p.success,
        Some(StatusKind::Warning) => p.warning,
        Some(StatusKind::Error) => p.error,
        Some(StatusKind::Info) => p.info,
    }
}

/// The spinner of a capture that works.
fn render_spinner(ui: &mut Ui) {
    ui.spinner();
}

/// The glyph of a status, 14 px, in its tone.
fn render_status_glyph(ui: &mut Ui, look: &Look<'_>, icon: Icon, tone: Option<StatusKind>) {
    ui.add(icon.image(ICON_SM).tint(get_status_colour(look.theme, tone)));
}

/// The spinner of a capture that works, or the glyph of the status in its tone.
fn render_status_lead(ui: &mut Ui, look: &Look<'_>, lead: StatusLead) {
    // One arm per kind of lead
    match lead {
        StatusLead::Spinner => render_spinner(ui),
        StatusLead::Glyph(icon, tone) => render_status_glyph(ui, look, icon, tone),
    }
}

/// The status bar: the lead, the status text, and at the right end the size of a finished capture.
fn render_status(ui: &mut Ui, look: &Look<'_>, view: &WindowView) {
    let words = look.i18n.tr(view.status_key);
    status_bar_with(ui, look.theme, ("sc-status", &words), |row| {
        render_status_lead(row, look, view.lead);
        row.label(
            RichText::new(&words)
                .size(12.0)
                .color(look.theme.palette().text_secondary),
        );
        // A finished capture reports its size at the right end
        if let Some(size) = &view.size {
            row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                render_size(ui, size);
            });
        }
    });
}

/// A number field in a labelled row; true when the value changed.
fn render_number(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str, value: &mut u64, range: (f64, f64)) {
    // The steps of render number, in order
    let label = look.i18n.tr(key);
    let spec = NumberFieldSpec {
        id,
        label: &label,
        min: range.0,
        max: range.1,
        step: 100.0,
        enabled: true,
        width: 120.0,
        suffix: None,
    };
    let mut number = *value as f64;
    ui.label(&label);
    number_field(ui, look.theme, &spec, &mut number);
    *value = number.round().max(0.0) as u64;
}

/// The scroll method select.
fn render_method(ui: &mut Ui, look: &Look<'_>, draft: &mut ScrollingOptions) {
    let methods = method_values();
    let labels: Vec<String> = methods.iter().map(|m| look.i18n.tr(method_key(*m))).collect();
    let entries: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let title = look.i18n.tr("scrolling-method");
    let spec = SelectSpec {
        id: "sc-method",
        label: &title,
        options: &entries,
        placeholder: "",
        enabled: true,
        width: 220.0,
    };
    let mut selected = methods.iter().position(|m| *m == draft.scroll_method);
    ui.label(&title);
    select(ui, look.theme, &spec, &mut selected);
    // A changed selection replaces the method
    if let Some(method) = selected.and_then(|i| methods.get(i)) {
        draft.scroll_method = *method;
    }
}

/// The scroll amount; its label follows the method.
fn render_amount(ui: &mut Ui, look: &Look<'_>, draft: &mut ScrollingOptions) {
    // The steps of render amount, in order
    let label = look.i18n.tr(amount_key(draft.scroll_method));
    let spec = NumberFieldSpec {
        id: "sc-amount",
        label: &label,
        min: 1.0,
        max: 100.0,
        step: 1.0,
        enabled: true,
        width: 120.0,
        suffix: None,
    };
    let mut amount = f64::from(draft.scroll_amount);
    let response = ui.label(&label);
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "sc-amount-label");
    number_field(ui, look.theme, &spec, &mut amount);
    draft.scroll_amount = amount.round().clamp(1.0, 100.0) as u32;
}

/// A checkbox over one option.
fn render_check(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str, value: &mut bool) {
    let label = look.i18n.tr(key);
    toggle(ui, look.theme, id, &label, value, ToggleKind::Checkbox, true);
}

/// The options overlay: the draft's fields and Cancel / OK.
fn render_options_dialog(ui: &mut Ui, look: &Look<'_>, draft: &mut ScrollingOptions) -> Option<bool> {
    // The steps of render options dialog, in order
    // Continues render options dialog
    let mut answer = None;
    ui.vertical(|ui| {
        let title = ui.heading(look.i18n.tr("scrolling-options-title"));
        sx_ui_kit::a11y::annotate(ui.ctx(), &title, "sc-options-dialog");
        render_number(
            ui,
            look,
            "sc-start-delay",
            "scrolling-start-delay",
            &mut draft.start_delay,
            (100.0, 5000.0),
        );
        render_number(
            ui,
            look,
            "sc-scroll-delay",
            "scrolling-scroll-delay",
            &mut draft.scroll_delay,
            (100.0, 5000.0),
        );
        render_method(ui, look, draft);
        render_amount(ui, look, draft);
        render_check(
            ui,
            look,
            "sc-auto-top",
            "scrolling-auto-top",
            &mut draft.auto_scroll_top,
        );
        render_check(
            ui,
            look,
            "sc-ignore-bottom",
            "scrolling-ignore-bottom",
            &mut draft.auto_ignore_bottom_edge,
        );
        render_check(
            ui,
            look,
            "sc-show-region",
            "scrolling-show-region",
            &mut draft.show_region,
        );
        render_check(
            ui,
            look,
            "sc-auto-upload",
            "scrolling-auto-upload",
            &mut draft.auto_upload,
        );
        ui.horizontal(|ui| {
            let cancel = button(
                ui,
                look.theme,
                "sc-options-cancel",
                &look.i18n.tr("scrolling-cancel"),
                ButtonVariant::Default,
                false,
                true,
            );
            let ok = button(
                ui,
                look.theme,
                "sc-options-ok",
                &look.i18n.tr("scrolling-ok"),
                ButtonVariant::Default,
                true,
                true,
            );
            answer = answer
                .or(cancel.clicked().then_some(false))
                .or(ok.clicked().then_some(true));
        });
    });
    answer
}

/// The window's content: the options overlay while a draft exists, else the picture.
fn render_body(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &WindowView,
    texture: Option<&TextureHandle>,
    state: &mut WindowState,
    actions: &mut Vec<ScrollAction>,
) {
    // A missing value ends the step here
    let Some(mut draft) = state.draft else {
        render_preview(ui, look, view, texture);
        // Nothing more to do on this path
        return;
    };
    let answer = render_options_dialog(ui, look, &mut draft);
    state.draft = Some(draft);
    // OK saves the draft; Cancel and OK both close the overlay
    if answer == Some(true) {
        actions.push(ScrollAction::SaveOptions(draft));
    }
    // A finished dialog drops the draft
    if answer.is_some() {
        state.draft = None;
    }
}

/// The whole window: the status bar at the bottom edge, the tool bar at the top, the body between them.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &WindowView,
    options: ScrollingOptions,
    texture: Option<&TextureHandle>,
    state: &mut WindowState,
) -> Vec<ScrollAction> {
    // The steps of render window, in order
    let mut actions = Vec::new();
    // The bar is placed first so the body takes what is left
    egui::Panel::bottom("sc-status-bar")
        .frame(egui::Frame::NONE)
        .show_separator_line(false)
        .show(ui, |ui| render_status(ui, look, view));
    // The body starts right under the band, without the usual room between two widgets
    let gap = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    render_toolbar(ui, look, view, options, state, &mut actions);
    ui.spacing_mut().item_spacing.y = gap;
    render_body(ui, look, view, texture, state, &mut actions);
    actions
}
