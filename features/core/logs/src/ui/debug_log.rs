//! Draws the debug log: the toolbar, the text, the footer and the upload confirmation.
//!
//! Original: `DebugForm`. Ported from: `$TS packages/ui-dom/src/app-windows/debug-log.tsx`. Every `if` and `match` arm
//! below is one `render_*` call or a `get_*` helper.

use egui::{Ui, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::describe_ui;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, ConfirmSpec, TextAreaSpec, TileTone, button, confirm_dialog, text_area,
};

/// What the user did in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugLogAction {
    /// "Loaded components": append the build line.
    Components,
    /// "Copy all".
    Copy,
    /// "Open log file…".
    OpenLogFile,
    /// "Upload log…": ask first.
    AskUpload,
    /// "Open the application folder".
    OpenAppFolder,
    /// The confirmation's Upload.
    ConfirmUpload,
    /// The confirmation's Cancel or Escape.
    CancelUpload,
}

/// What one frame of the window reads.
pub struct DebugLogDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The whole log, one line per line.
    pub text: &'a str,
    /// The upload confirmation is open.
    pub confirming: bool,
}

/// One toolbar button; reports a press as its action.
fn render_tool(
    ui: &mut Ui,
    draw: &DebugLogDraw<'_>,
    id: &str,
    key: &str,
    action: DebugLogAction,
) -> Option<DebugLogAction> {
    let pressed = button(
        ui,
        draw.theme,
        id,
        &draw.i18n.tr(key),
        ButtonVariant::Toolbar,
        false,
        true,
    )
    .clicked();
    pressed.then_some(action)
}

/// The toolbar: components, copy, open file, upload.
fn render_toolbar(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Vec<DebugLogAction> {
    ui.horizontal(|ui| {
        let tools = [
            render_tool(
                ui,
                draw,
                "s-debuglog-versions",
                "debuglog-versions",
                DebugLogAction::Components,
            ),
            render_tool(ui, draw, "s-debuglog-copy", "debuglog-copy", DebugLogAction::Copy),
            render_tool(
                ui,
                draw,
                "s-debuglog-open",
                "debuglog-open",
                DebugLogAction::OpenLogFile,
            ),
            render_tool(
                ui,
                draw,
                "s-debuglog-upload",
                "debuglog-upload",
                DebugLogAction::AskUpload,
            ),
        ];
        tools.into_iter().flatten().collect()
    })
    .inner
}

/// The read-only log text, scrolled to its newest line.
fn render_text(ui: &mut Ui, draw: &DebugLogDraw<'_>) {
    let label = draw.i18n.tr("debuglog-title");
    let spec = TextAreaSpec {
        id: "s-debuglog-text",
        label: &label,
        hint: "",
        rows: 18,
        read_only: true,
        mono: true,
        enabled: true,
        width: ui.available_width(),
    };
    let mut text = draw.text.to_owned();
    // The newest line stays in view as lines arrive
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .show(ui, |ui| text_area(ui, draw.theme, &spec, &mut text));
}

/// The footer: the startup path and its link.
fn render_footer(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Option<DebugLogAction> {
    ui.horizontal(|ui| {
        ui.label(draw.i18n.tr("debuglog-startup-path"));
        render_tool(
            ui,
            draw,
            "s-debuglog-startup",
            "debuglog-open-app",
            DebugLogAction::OpenAppFolder,
        )
    })
    .inner
}

/// The index of a confirmation button in the dialog.
const CANCEL: usize = 0;

/// The action of a confirmation button.
fn get_confirm_action(index: usize) -> DebugLogAction {
    // Cancel is the first button; anything else is Upload
    match index {
        CANCEL => DebugLogAction::CancelUpload,
        _ => DebugLogAction::ConfirmUpload,
    }
}

/// The "Upload debug log?" dialog with the private-information warning (`app-windows/debug-log.tsx` `renderUploadConfirm`):
/// 440 wide, a warning tile, Cancel then the primary Upload with the cloud icon, Escape answers Cancel.
fn render_confirm(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Option<DebugLogAction> {
    // The texts first, then the two answers (Cancel is the Esc answer, Upload the primary one)
    let title = draw.i18n.tr("debuglog-upload-prompt");
    let message = draw.i18n.tr("debuglog-upload-warning");
    let cancel = draw.i18n.tr("debuglog-cancel");
    let upload = draw.i18n.tr("debuglog-upload-confirm");
    let buttons = [
        ConfirmButton {
            id: "s-debuglog-upload-cancel",
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "s-debuglog-upload-confirm",
            label: &upload,
            variant: ButtonVariant::Primary,
            icon: Some(Icon::CloudUpload),
        },
    ];
    let spec = ConfirmSpec {
        id: "s-debuglog-upload-dialog",
        title: &title,
        message: &message,
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 440.0,
        size: 13.0,
        muted: false,
        buttons: &buttons,
        cancel: Some(CANCEL),
        focus: None,
    };
    confirm_dialog(ui.ctx(), draw.theme, &spec).map(get_confirm_action)
}

/// The confirmation while it is open, nothing otherwise.
fn render_confirmation(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Option<DebugLogAction> {
    // Closed until Upload log… is pressed
    match draw.confirming {
        true => render_confirm(ui, draw),
        false => None,
    }
}

/// Draws the window and returns what the user did.
pub fn show_debug_log(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Vec<DebugLogAction> {
    // The window is a named group; toolbar, text, footer and the confirmation follow in that order
    describe_ui(
        ui,
        accesskit::Role::Group,
        &draw.i18n.tr("debuglog-title"),
        "s-shell-07",
    );
    let mut actions = render_toolbar(ui, draw);
    render_text(ui, draw);
    actions.extend(render_footer(ui, draw));
    actions.extend(render_confirmation(ui, draw));
    actions
}
