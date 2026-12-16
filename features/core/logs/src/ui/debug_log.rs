//! Draws the debug log: the toolbar, the text, the footer and the upload confirmation.
//!
//! Original: `DebugForm`. Ported from: `$TS packages/ui-dom/src/app-windows/debug-log.tsx`. Every `if` and `match` arm
//! below is one `render_*` call or a `get_*` helper.

use egui::{Frame, Margin, RichText, Stroke, Ui, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::describe_ui;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_SM;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, button_ex, confirm_dialog, mono_log_box,
    status_bar_with, text_link,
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

/// The padding of the toolbar band: 10 px at the sides, 6 px above and below (`.toolbar`), and the 1 px line along its bottom edge
/// (`border-bottom`), which takes a row of its own under the padding.
const TOOLBAR_PAD: Margin = Margin {
    left: 10,
    right: 10,
    top: 6,
    bottom: 7,
};
/// The space between the toolbar's buttons.
const TOOL_GAP: f32 = 4.0;
/// The padding around the log well (`.p12`).
const WELL_PAD: i8 = 12;
/// The height of the footer (`.statusbar`).
const FOOTER_HEIGHT: f32 = 32.0;
/// The size of the footer's texts (`.small`).
const FOOTER_SIZE: f32 = 12.0;

/// One toolbar button: bordered, 28 px high, with its glyph; reports a press as its action.
fn render_tool(
    ui: &mut Ui,
    draw: &DebugLogDraw<'_>,
    (id, key, icon): (&str, &str, Icon),
    action: DebugLogAction,
) -> Option<DebugLogAction> {
    let label = draw.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    };
    let pressed = button_ex(ui, draw.theme, &spec).clicked();
    pressed.then_some(action)
}

/// The toolbar: components, copy, open file, upload.
fn render_toolbar_row(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Vec<DebugLogAction> {
    // The row is as high as its small buttons and they sit 4 px apart
    ui.spacing_mut().interact_size.y = H_SM;
    ui.spacing_mut().item_spacing.x = TOOL_GAP;
    ui.horizontal(|ui| {
        let tools = [
            render_tool(
                ui,
                draw,
                ("s-debuglog-versions", "debuglog-versions", Icon::Boxes),
                DebugLogAction::Components,
            ),
            render_tool(
                ui,
                draw,
                ("s-debuglog-copy", "debuglog-copy", Icon::Copy),
                DebugLogAction::Copy,
            ),
            render_tool(
                ui,
                draw,
                ("s-debuglog-open", "debuglog-open", Icon::FileText),
                DebugLogAction::OpenLogFile,
            ),
            render_tool(
                ui,
                draw,
                ("s-debuglog-upload", "debuglog-upload", Icon::CloudUpload),
                DebugLogAction::AskUpload,
            ),
        ];
        tools.into_iter().flatten().collect()
    })
    .inner
}

/// The toolbar band on the top edge: the toolbar colour, the buttons, a line along its bottom.
fn render_toolbar(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Vec<DebugLogAction> {
    let band = egui::Panel::top("s-debuglog-toolbar")
        .frame(
            Frame::new()
                .fill(draw.theme.palette().bg_toolbar)
                .inner_margin(TOOLBAR_PAD),
        )
        .show_separator_line(false)
        .show(ui, |ui| render_toolbar_row(ui, draw));
    // The line along the bottom of the band
    let rect = band.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, draw.theme.palette().border),
    );
    band.inner
}

/// The log well: the read-only log text in an inset box that fills the room between the toolbar and the footer, the newest line in view.
fn render_text(ui: &mut Ui, draw: &DebugLogDraw<'_>) {
    let label = draw.i18n.tr("debuglog-title");
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin::same(WELL_PAD)))
        .show(ui, |ui| {
            let size = (ui.available_width(), ui.available_height());
            mono_log_box(ui, draw.theme, ("s-debuglog-text", &label), size, draw.text);
        });
}

/// The footer: the startup path and its link.
fn render_footer(ui: &mut Ui, draw: &DebugLogDraw<'_>) -> Option<DebugLogAction> {
    let p = draw.theme.palette();
    let label = draw.i18n.tr("debuglog-startup-path");
    // The link's press is carried out of the bar's closure
    let mut action = None;
    egui::Panel::bottom("s-debuglog-footer")
        .exact_size(FOOTER_HEIGHT)
        .frame(Frame::NONE)
        .show_separator_line(false)
        .show(ui, |ui| {
            status_bar_with(ui, draw.theme, ("s-debuglog-status", &label), |row| {
                row.label(RichText::new(&label).size(FOOTER_SIZE).color(p.text_secondary));
                let link = text_link(
                    row,
                    draw.theme,
                    "s-debuglog-startup",
                    &draw.i18n.tr("debuglog-open-app"),
                    FOOTER_SIZE,
                );
                action = link.clicked().then_some(DebugLogAction::OpenAppFolder);
            });
        });
    action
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
    // The panels at the edges come first, the well takes what is left
    let mut actions = render_toolbar(ui, draw);
    actions.extend(render_footer(ui, draw));
    render_text(ui, draw);
    actions.extend(render_confirmation(ui, draw));
    actions
}
