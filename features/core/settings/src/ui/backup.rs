//! The backup dialogs (S-NEW-02): export, import, reset and the personal folder. The form is plain state; what the
//! dialog shows is decided in [`parts`], the drawing calls one `render_*` per part.
//!
//! Original: `SettingManager.Export/Import` and the personal-folder box. Ported from: `$TS packages/ui-dom/src/settings/
//! application/backup-dialogs.tsx`.

use crate::flows::{BackupFlow, BackupOp};
use egui::Ui;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, TextFieldSpec, TextKind, ToggleKind, button, text_field, toggle, window_frame,
};

/// What the user typed and ticked; it lives as long as the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupForm {
    /// Export: include the settings files.
    pub settings: bool,
    /// Export: include the history.
    pub history: bool,
    /// The password of the secrets bundle.
    pub password: String,
    /// Import: restore the history too.
    pub restore_history: bool,
}

impl Default for BackupForm {
    fn default() -> Self {
        Self {
            settings: true,
            history: false,
            password: String::new(),
            restore_history: false,
        }
    }
}

/// What the user asked the dialog to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupAction {
    /// Close the dialog.
    Close,
    /// Pick the file or folder the action works on.
    Choose,
    /// Run the action.
    Run,
    /// Restart the app.
    RestartNow,
}

/// What one frame reads.
pub struct BackupDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The flow state.
    pub flow: &'a BackupFlow,
}

/// Which parts of the dialog show and whether the action may run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    /// The settings and history choices of an export.
    pub choices: bool,
    /// The password box.
    pub password: bool,
    /// The file or folder picker.
    pub choose: bool,
    /// The restore-history choice of an import.
    pub restore: bool,
    /// The question of a reset.
    pub question: bool,
    /// The action button.
    pub run: bool,
    /// The action button is enabled.
    pub run_enabled: bool,
    /// The "Done." note.
    pub done: bool,
    /// The restart offer.
    pub restart: bool,
}

/// The parts of the dialog for the state of the flow and the form.
pub fn parts(flow: &BackupFlow, form: &BackupForm) -> Parts {
    let open = !flow.done;
    let mut shown = Parts {
        done: flow.done,
        restart: flow.done && flow.restart,
        ..Parts::default()
    };
    // Each operation shows its own questions while it has not finished
    match flow.op {
        BackupOp::Export => {
            shown.choices = open;
            shown.password = open;
            shown.run = open;
            shown.run_enabled = form.settings || form.history;
        }
        BackupOp::Import => {
            shown.choose = open;
            shown.password = open && flow.needs_password;
            shown.restore = open && flow.has_history;
            shown.run = open;
            // The archive is chosen and its password, when it needs one, is typed
            shown.run_enabled = flow.chosen.is_some() && (!flow.needs_password || !form.password.is_empty());
        }
        BackupOp::Reset => {
            shown.question = open;
            shown.run = open;
            shown.run_enabled = true;
        }
        BackupOp::PersonalFolder => {
            shown.choose = open;
        }
    }
    shown
}

/// The key of the dialog's title.
fn title_key(op: BackupOp) -> &'static str {
    match op {
        BackupOp::Export => "set-backup-title-export",
        BackupOp::Import => "set-backup-title-import",
        BackupOp::Reset => "set-backup-title-reset",
        BackupOp::PersonalFolder => "set-backup-title-folder",
    }
}

/// The key of the picker button.
fn choose_key(op: BackupOp) -> &'static str {
    match op {
        BackupOp::PersonalFolder => "set-backup-choose-folder",
        BackupOp::Export | BackupOp::Import | BackupOp::Reset => "set-backup-choose-file",
    }
}

/// The key of the action button.
fn run_key(op: BackupOp) -> &'static str {
    match op {
        BackupOp::Export => "set-backup-export",
        BackupOp::Import => "set-backup-import",
        BackupOp::Reset => "set-backup-reset",
        BackupOp::PersonalFolder => "set-backup-choose-folder",
    }
}

/// Draws the dialog body and returns what the user asked.
pub fn show_backup(ui: &mut Ui, draw: &BackupDraw<'_>, form: &mut BackupForm) -> Option<BackupAction> {
    let shown = parts(draw.flow, form);
    let id = a11y::make_id(&["backup", "dialog"]);
    let title = draw.i18n.tr(title_key(draw.flow.op));
    let mut action = None;
    // The dialog is the window's whole content
    window_frame(ui, &id, &title, true, |ui| {
        ui.heading(&title);
        // Each part draws itself when the state shows it
        if shown.question {
            render_question(ui, draw);
        }
        // Show only the parts this step of the dialog needs
        if shown.choices {
            render_choices(ui, draw, form);
        }
        // The file choice part
        if shown.choose {
            action = action.or(render_choose(ui, draw));
        }
        // The password part
        if shown.password {
            render_password(ui, draw, form);
        }
        // The restore options part
        if shown.restore {
            render_restore(ui, draw, form);
        }
        render_message(ui, draw, shown);
        action = action.or(render_buttons(ui, draw, shown));
    });
    action
}

/// The question of a reset.
fn render_question(ui: &mut Ui, draw: &BackupDraw<'_>) {
    ui.label(draw.i18n.tr("set-backup-reset-question"));
}

/// The settings and history choices.
fn render_choices(ui: &mut Ui, draw: &BackupDraw<'_>, form: &mut BackupForm) {
    // Both choices are plain check boxes
    for (key, on) in [("settings", &mut form.settings), ("history", &mut form.history)] {
        toggle(
            ui,
            draw.theme,
            &a11y::make_id(&["backup", key]),
            &draw.i18n.tr(&format!("set-backup-include-{key}")),
            on,
            ToggleKind::Checkbox,
            true,
        );
    }
}

/// The picker button.
fn render_choose(ui: &mut Ui, draw: &BackupDraw<'_>) -> Option<BackupAction> {
    let pressed = button(
        ui,
        draw.theme,
        &a11y::make_id(&["backup", "choose"]),
        &draw.i18n.tr(choose_key(draw.flow.op)),
        ButtonVariant::Default,
        false,
        true,
    );
    pressed.clicked().then_some(BackupAction::Choose)
}

/// The password box.
fn render_password(ui: &mut Ui, draw: &BackupDraw<'_>, form: &mut BackupForm) {
    let label = draw.i18n.tr("set-backup-password");
    let spec = TextFieldSpec {
        id: &a11y::make_id(&["backup", "password"]),
        label: &label,
        hint: &label,
        kind: TextKind::Password,
        invalid: false,
        enabled: true,
        width: 320.0,
    };
    text_field(ui, draw.theme, &spec, &mut form.password);
}

/// The restore-history choice.
fn render_restore(ui: &mut Ui, draw: &BackupDraw<'_>, form: &mut BackupForm) {
    toggle(
        ui,
        draw.theme,
        &a11y::make_id(&["backup", "restore", "history"]),
        &draw.i18n.tr("set-backup-restore-history"),
        &mut form.restore_history,
        ToggleKind::Checkbox,
        true,
    );
}

/// The reason of a refusal, or "Done." with the restart note.
fn render_message(ui: &mut Ui, draw: &BackupDraw<'_>, shown: Parts) {
    // The reason of the last refusal
    if let Some(key) = &draw.flow.message_key {
        ui.colored_label(draw.theme.palette().error, draw.i18n.tr(key));
    }
    // A finished action says so
    if shown.done {
        ui.label(draw.i18n.tr("set-backup-done"));
    }
    // A change that needs a restart says so
    if shown.restart {
        ui.label(draw.i18n.tr("set-backup-restart-note"));
    }
}

/// The action, restart and close buttons.
fn render_buttons(ui: &mut Ui, draw: &BackupDraw<'_>, shown: Parts) -> Option<BackupAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        // The action runs the dialog's operation
        action = action.or(shown
            .run
            .then(|| {
                render_button(
                    ui,
                    draw,
                    "run",
                    run_key(draw.flow.op),
                    shown.run_enabled,
                    BackupAction::Run,
                )
            })
            .flatten());
        // The restart offer follows a finished action
        action = action.or(shown
            .restart
            .then(|| {
                render_button(
                    ui,
                    draw,
                    "restart",
                    "set-restart-now",
                    true,
                    BackupAction::RestartNow,
                )
            })
            .flatten());
        action = action.or(render_button(
            ui,
            draw,
            "close",
            "set-backup-close",
            true,
            BackupAction::Close,
        ));
    });
    action
}

/// One button of the row.
fn render_button(
    ui: &mut Ui,
    draw: &BackupDraw<'_>,
    name: &str,
    key: &str,
    enabled: bool,
    action: BackupAction,
) -> Option<BackupAction> {
    let pressed = button(
        ui,
        draw.theme,
        &a11y::make_id(&["backup", name]),
        &draw.i18n.tr(key),
        ButtonVariant::Default,
        false,
        enabled,
    );
    pressed.clicked().then_some(action)
}
