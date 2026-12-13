//! Draws the hotkey window: the toolbar, one row per workflow, the job menu and the reset confirmation.
//!
//! Original: `HotkeySettingsControl`. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/hotkey-settings.tsx`. Every
//! `if` and `match` arm below is one `render_*` call; the rules are in `hotkey_state` and `hotkey_rows`.
use super::hotkey_rows::{HotkeyRow, RowStatus};
use super::hotkey_state::{HotkeyAction, HotkeyState};
use super::job_picker::JobCategory;
use egui::Ui;
use sx_hotkeys_model::RecorderKeyEvent;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, make_id, set_selected};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, button, card, confirm_dialog};

/// What one frame of the window reads.
pub struct HotkeyDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The rows of the list.
    pub rows: &'a [HotkeyRow],
    /// The window's memory.
    pub state: &'a HotkeyState,
    /// The job categories of the menu.
    pub categories: &'a [JobCategory],
    /// Whether a job can run here (a job that cannot is listed but disabled).
    pub job_enabled: &'a dyn Fn(&str) -> bool,
    /// The hotkeys are switched on.
    pub hotkeys_enabled: bool,
}

/// Draws the whole window body and returns what the user did.
pub fn show_hotkeys(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Vec<HotkeyAction> {
    let mut actions = Vec::new();
    // Key presses come first: Esc also drops the focus, which must not end the recording before the key is read
    actions.extend(
        draw.state
            .recording
            .map(|_| render_recorder(ui))
            .into_iter()
            .flatten(),
    );
    // The banner shows only while the hotkeys are off
    actions.extend((!draw.hotkeys_enabled).then(|| render_banner(ui, draw)).flatten());
    actions.extend(render_toolbar(ui, draw));
    egui::ScrollArea::vertical().show(ui, |ui| {
        // One row per workflow, each followed by its job menu when open
        for row in draw.rows {
            actions.extend(render_row(ui, draw, row));
        }
    });
    // An empty list says how to start
    draw.rows.is_empty().then(|| render_empty(ui, draw));
    actions.extend(
        draw.state
            .confirm_reset
            .then(|| render_confirm(ui, draw))
            .flatten(),
    );
    actions
}

/// The message of an empty list.
fn render_empty(ui: &mut Ui, draw: &HotkeyDraw<'_>) {
    let message = ui.label(draw.i18n.tr("wf-hk-empty"));
    annotate(ui.ctx(), &message, &make_id(&["hotkeys", "empty"]));
}

/// A button the window draws; reports whether it was pressed.
fn pressed(ui: &mut Ui, draw: &HotkeyDraw<'_>, id: &[&str], key: &str, enabled: bool) -> bool {
    button(
        ui,
        draw.theme,
        &make_id(id),
        &draw.i18n.tr(key),
        ButtonVariant::Default,
        false,
        enabled,
    )
    .clicked()
}

/// The "hotkeys are off" banner with its button.
fn render_banner(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Option<HotkeyAction> {
    // The button is shown next to the text and reports a click
    let mut action = None;
    ui.horizontal(|ui| {
        ui.label(draw.i18n.tr("wf-hk-disabled"));
        let on = pressed(ui, draw, &["hotkeys", "enable"], "wf-hk-enable", true);
        action = on.then_some(HotkeyAction::EnableHotkeys);
    });
    action
}

/// The toolbar: Add always works; the others need a chosen row (Up and Down also a place to go).
fn render_toolbar(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Vec<HotkeyAction> {
    let chosen = draw.state.selected.filter(|i| *i < draw.rows.len());
    let has = chosen.is_some();
    let can_up = chosen.is_some_and(|i| i > 0);
    let can_down = chosen.is_some_and(|i| i + 1 < draw.rows.len());
    // Each button with its id, label key, state and action
    let buttons = [
        ("add", "wf-hk-add", true, HotkeyAction::Add),
        ("remove", "wf-hk-remove", has, HotkeyAction::Remove),
        ("edit", "wf-hk-edit", has, HotkeyAction::EditTask),
        ("duplicate", "wf-hk-duplicate", has, HotkeyAction::Duplicate),
        ("up", "wf-hk-up", can_up, HotkeyAction::MoveUp),
        ("down", "wf-hk-down", can_down, HotkeyAction::MoveDown),
        ("reset", "wf-hk-reset", true, HotkeyAction::AskReset),
    ];
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        // The ones pressed this frame report their action
        for (id, key, enabled, action) in buttons {
            let hit = pressed(ui, draw, &["hotkeys", id], key, enabled);
            actions.extend(hit.then_some(action));
        }
    });
    actions
}

/// One row: its chooser, job button, key button and markers; then its job menu when open.
fn render_row(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) -> Vec<HotkeyAction> {
    let mut actions = Vec::new();
    card(ui, draw.theme, |ui| {
        ui.horizontal(|ui| {
            actions.extend(render_chooser(ui, draw, row));
            actions.extend(render_job_button(ui, draw, row));
            actions.extend(render_key_button(ui, draw, row));
            render_markers(ui, draw, row);
        });
        // The menu of this row opens under it
        let open = draw.state.menu.as_ref().is_some_and(|m| m.row == row.index);
        actions.extend(open.then(|| render_job_menu(ui, draw)).into_iter().flatten());
    });
    actions
}

/// The button that chooses the row.
fn render_chooser(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) -> Option<HotkeyAction> {
    // The row number is the chooser's label
    let id = make_id(&["hotkeys", "row", &row.index.to_string()]);
    let label = format!("{}", row.index + 1);
    let active = draw.state.selected == Some(row.index);
    let hit = button(ui, draw.theme, &id, &label, ButtonVariant::Picker, active, true);
    // The chosen row is reported as selected
    set_selected(ui.ctx(), &hit, active);
    hit.clicked().then_some(HotkeyAction::Select(row.index))
}

/// The translated name of a job.
fn job_label(draw: &HotkeyDraw<'_>, job: &str) -> String {
    draw.i18n.tr_or(&format!("wf-job-{job}"), job)
}

/// The button showing the job; it opens the job menu.
fn render_job_button(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) -> Option<HotkeyAction> {
    let id = make_id(&["hotkeys", "job", &row.index.to_string()]);
    let hit = button(
        ui,
        draw.theme,
        &id,
        &job_label(draw, &row.job),
        ButtonVariant::Default,
        false,
        true,
    );
    hit.clicked().then_some(HotkeyAction::OpenJobMenu(row.index))
}

/// The button showing the hotkey; it records a new one.
fn render_key_button(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) -> Vec<HotkeyAction> {
    let recording = draw.state.recording == Some(row.index);
    // While recording the button asks for a key instead of showing the hotkey
    let label = if recording {
        draw.i18n.tr("wf-hk-press")
    } else {
        row.label.clone()
    };
    let id = make_id(&["hotkeys", "key", &row.index.to_string()]);
    let hit = button(
        ui,
        draw.theme,
        &id,
        &label,
        ButtonVariant::Default,
        recording,
        true,
    );
    let mut actions = Vec::new();
    // A press on a button that already records is not a new start
    actions.extend((hit.clicked() && !recording).then_some(HotkeyAction::StartRecording(row.index)));
    // The recording button keeps the key focus; losing it ends the recording
    hit.clicked().then(|| hit.request_focus());
    actions.extend((recording && hit.lost_focus()).then_some(HotkeyAction::Blur));
    actions
}

/// The status, custom and conflict marks of a row.
fn render_markers(ui: &mut Ui, draw: &HotkeyDraw<'_>, row: &HotkeyRow) {
    // The status text follows the row status
    let text = match row.status {
        RowStatus::Registered => "wf-hk-status-registered",
        RowStatus::Failed => "wf-hk-status-failed",
        RowStatus::NotConfigured => "wf-hk-status-not-configured",
    };
    let index = row.index.to_string();
    let status = ui.label(draw.i18n.tr(text));
    annotate(ui.ctx(), &status, &make_id(&["hotkeys", "status", &index]));
    // The marks that apply to this row; one that does not apply is not drawn
    row.custom
        .then(|| render_mark(ui, draw, "custom", &index, "wf-hk-custom"));
    row.conflict
        .then(|| render_mark(ui, draw, "conflict", &index, "wf-hk-conflict"));
}

/// One mark of a row, named so a test or a screen reader finds it.
fn render_mark(ui: &mut Ui, draw: &HotkeyDraw<'_>, kind: &str, index: &str, key: &str) {
    let mark = ui.weak(draw.i18n.tr(key));
    annotate(ui.ctx(), &mark, &make_id(&["hotkeys", kind, index]));
}

/// The category buttons and the jobs of the open category.
fn render_job_menu(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Vec<HotkeyAction> {
    let open = draw.state.menu.as_ref().and_then(|m| m.category);
    let mut actions = Vec::new();
    ui.horizontal_wrapped(|ui| {
        // One button per category; the open one looks pressed
        for category in draw.categories {
            let id = make_id(&["hotkeys", "category", category.id]);
            let label = draw.i18n.tr(&format!("wf-hk-cat-{}", category.id));
            let active = open == Some(category.id);
            let hit = button(ui, draw.theme, &id, &label, ButtonVariant::Picker, active, true);
            actions.extend(hit.clicked().then_some(HotkeyAction::OpenCategory(category.id)));
        }
    });
    // Only the open category lists its jobs
    for category in draw.categories.iter().filter(|c| open == Some(c.id)) {
        actions.extend(render_jobs(ui, draw, category));
    }
    actions
}

/// The jobs of one category; a job this platform cannot run is disabled.
fn render_jobs(ui: &mut Ui, draw: &HotkeyDraw<'_>, category: &JobCategory) -> Vec<HotkeyAction> {
    let mut actions = Vec::new();
    ui.horizontal_wrapped(|ui| {
        // One button per job
        for job in &category.jobs {
            let id = make_id(&["hotkeys", "pick", job]);
            let enabled = (draw.job_enabled)(job);
            let hit = button(
                ui,
                draw.theme,
                &id,
                &job_label(draw, job),
                ButtonVariant::Picker,
                false,
                enabled,
            );
            actions.extend(hit.clicked().then(|| HotkeyAction::PickJob(job.clone())));
        }
    });
    actions
}

/// The key presses of this frame as recorder events.
fn render_recorder(ui: &mut Ui) -> Vec<HotkeyAction> {
    // Every key-down event, with the modifiers held at that moment
    ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| {
                // Only a fresh key-down is a recorder event
                let egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    // Anything but a fresh key-down is not a recorder event
                } = event
                else {
                    return None; // not a key-down
                };
                Some(HotkeyAction::Key(RecorderKeyEvent {
                    code: super::keys::code_of(physical_key.unwrap_or(*key)),
                    ctrl: modifiers.ctrl,
                    shift: modifiers.shift,
                    alt: modifiers.alt,
                    meta: modifiers.mac_cmd,
                }))
            })
            .collect()
    })
}

/// The reset confirmation; Cancel keeps the list.
fn render_confirm(ui: &mut Ui, draw: &HotkeyDraw<'_>) -> Option<HotkeyAction> {
    let confirm = draw.i18n.tr("wf-hk-reset-confirm");
    let cancel = draw.i18n.tr("wf-hk-cancel");
    // `hotkey-settings.tsx:54`: 440 wide, a warning tile, a small muted message, Cancel then the **danger** Reset, Escape answers Cancel
    let buttons = [
        ConfirmButton {
            id: &make_id(&["hotkeys", "reset", "cancel"]),
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: &make_id(&["hotkeys", "reset", "confirm"]),
            label: &confirm,
            variant: ButtonVariant::Danger,
            icon: None,
        },
    ];
    let spec = ConfirmSpec {
        id: &make_id(&["hotkeys", "reset", "dialog"]),
        title: &draw.i18n.tr("wf-hk-reset-title"),
        message: &draw.i18n.tr("wf-hk-reset-message"),
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 440.0,
        size: 12.0,
        muted: true,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    // Button 1 confirms; Cancel, Escape and the scrim keep the list
    confirm_dialog(ui.ctx(), draw.theme, &spec).map(|i| {
        // Button 1 is the confirm button
        if i == 1 {
            HotkeyAction::ConfirmReset
        } else {
            HotkeyAction::CancelReset
        }
    })
}
