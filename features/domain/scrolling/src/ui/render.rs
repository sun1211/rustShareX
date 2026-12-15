//! Drawing of the scrolling capture window (S-CAP-03). Each branch of an `if`/`match` is one `render_*` call.

use super::model::{WindowView, amount_key, method_key, method_values};
use egui::{RichText, TextureHandle, Ui};
use sx_kernel::i18n::I18n;
use sx_stitching::ScrollingOptions;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, NumberFieldSpec, SelectOption, SelectSpec, ToggleKind, button, number_field, select,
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

/// Capture, Upload, Copy, Options and Help.
fn render_toolbar(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &WindowView,
    options: ScrollingOptions,
    state: &mut WindowState,
    actions: &mut Vec<ScrollAction>,
) {
    ui.horizontal(|ui| {
        let t = |key: &str| look.i18n.tr(key);
        let theme = look.theme;
        let capture = button(
            ui,
            theme,
            "sc-capture",
            &t(view.capture_key),
            ButtonVariant::Default,
            true,
            view.capture_enabled,
        );
        let upload = button(
            ui,
            theme,
            "sc-upload",
            &t("scrolling-upload"),
            ButtonVariant::Default,
            false,
            view.result_enabled,
        );
        let copy = button(
            ui,
            theme,
            "sc-copy",
            &t("scrolling-copy"),
            ButtonVariant::Default,
            false,
            view.result_enabled,
        );
        let opts = button(
            ui,
            theme,
            "sc-options",
            &t("scrolling-options"),
            ButtonVariant::Default,
            false,
            view.options_enabled,
        );
        let help = button(
            ui,
            theme,
            "sc-help",
            &t("scrolling-help"),
            ButtonVariant::Toolbar,
            false,
            true,
        );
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
}

/// The empty hint, or the stitched picture.
fn render_preview(ui: &mut Ui, look: &Look<'_>, view: &WindowView, texture: Option<&TextureHandle>) {
    // A missing value ends the step here
    let Some(texture) = texture.filter(|_| view.has_preview) else {
        let hint = ui.label(look.i18n.tr("scrolling-empty"));
        sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "sc-empty");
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

/// The size of a finished capture.
fn render_size(ui: &mut Ui, size: &str) {
    let label = ui.label(RichText::new(size).monospace());
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "sc-size");
}

/// The status text, a spinner while working, and the size of a result.
fn render_status(ui: &mut Ui, look: &Look<'_>, view: &WindowView) {
    ui.horizontal(|ui| {
        // Working shows a spinner; every other status only its text
        if view.busy {
            ui.spinner();
        }
        let text = ui.label(look.i18n.tr(view.status_key));
        sx_ui_kit::a11y::annotate(ui.ctx(), &text, "sc-status");
        // A finished capture reports its size
        if let Some(size) = &view.size {
            render_size(ui, size);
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

/// The whole window: tool bar, body, status bar.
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
    render_toolbar(ui, look, view, options, state, &mut actions);
    ui.separator();
    render_body(ui, look, view, texture, state, &mut actions);
    ui.separator();
    render_status(ui, look, view);
    actions
}
