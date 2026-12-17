//! The import wizard (S-NEW-03): pick an existing ShareX install, choose what to bring over, run, and read the report.
//!
//! Original: none (rebuild screen). Ported from: `$TS packages/ui-dom/src/settings/import-report/import-wizard.tsx`.

use crate::flows::ImportFlow;
use egui::{RichText, Ui};
use std::cell::RefCell;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, DialogWindowSpec, ListItem, ToggleKind, badge_accent, badge_outline, button,
    button_ex, dialog_window, list_box, toggle,
};

/// The six things an import can bring over, in the order of the wizard.
pub const ITEMS: [&str; 6] = [
    "settings",
    "workflows",
    "destinations",
    "customUploaders",
    "history",
    "imageEffects",
];

/// The three steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WizardStep {
    /// Which install.
    #[default]
    Source,
    /// Which items.
    Items,
    /// Running, then the result.
    Progress,
}

/// What the user picked; it lives as long as the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WizardForm {
    /// The step on show.
    pub step: WizardStep,
    /// The folder the user clicked; the first detected one is used until then.
    pub selected: Option<String>,
    /// Which of [`ITEMS`] are ticked.
    pub items: [bool; 6],
}

impl Default for WizardForm {
    fn default() -> Self {
        Self {
            step: WizardStep::Source,
            selected: None,
            items: [true; 6],
        }
    }
}

/// What the user asked the wizard to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WizardAction {
    /// Pick another folder.
    Browse,
    /// Go to the items.
    Next,
    /// Go back to the source.
    Back,
    /// Import the ticked items from the folder.
    Run {
        /// The install's settings folder.
        folder: String,
        /// The ticked items, in wizard order.
        items: Vec<String>,
    },
    /// Close the wizard.
    Cancel,
    /// Use a `.sxb` backup instead.
    ImportBackup,
}

impl WizardForm {
    /// Moves the form along with an action; the window calls this for every action the drawing reports.
    pub fn apply(&mut self, action: &WizardAction) {
        match action {
            WizardAction::Next => self.step = WizardStep::Items,
            WizardAction::Back => self.step = WizardStep::Source,
            WizardAction::Run { .. } => self.step = WizardStep::Progress,
            // The rest is handled by the host
            WizardAction::Browse | WizardAction::Cancel | WizardAction::ImportBackup => {}
        }
    }
}

/// What one frame reads.
pub struct WizardDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The flow state.
    pub flow: &'a ImportFlow,
}

/// Every folder the user can choose: the detected ones, then the ones inspected after a Browse.
pub fn folders(flow: &ImportFlow) -> Vec<String> {
    let mut all = flow.detected.clone();
    // A browsed folder joins after the detected ones
    for folder in flow.states.keys() {
        // A detected folder is listed once
        if !all.contains(folder) {
            all.push(folder.clone());
        }
    }
    all
}

/// The folder the wizard acts on: the clicked one, else the first detected.
pub fn selected_folder(flow: &ImportFlow, form: &WizardForm) -> Option<String> {
    form.selected.clone().or_else(|| flow.detected.first().cloned())
}

/// What is known about the chosen folder: `found`, `nothing-found`, `unreadable`, or nothing chosen yet.
fn state_of<'a>(flow: &'a ImportFlow, form: &WizardForm) -> Option<&'a str> {
    let folder = selected_folder(flow, form)?;
    flow.states.get(&folder).map(String::as_str)
}

/// The wizard is working: the run was asked for and neither a report nor an error came back.
pub fn running(flow: &ImportFlow, form: &WizardForm) -> bool {
    form.step == WizardStep::Progress && flow.report.is_none() && flow.error_key.is_none()
}

/// The ticked items as the names the import command takes.
fn ticked(form: &WizardForm) -> Vec<String> {
    ITEMS
        .iter()
        .zip(form.items)
        .filter(|(_, on)| *on)
        .map(|(item, _)| (*item).to_owned())
        .collect()
}

/// The space between the pills and the step's body (`.v.g12`) and between the lines of the body (`section.v.g8`).
const BLOCK_GAP: f32 = 12.0;
const LINE_GAP: f32 = 8.0;
/// The space between the pills (`.h.g8`) and their height (`.badge`).
const PILL_GAP: f32 = 8.0;
const PILL_HEIGHT: f32 = 22.0;
/// The steps with the ids of their pills and the keys of their names, in order.
const STEPS: [(WizardStep, &str, &str); 3] = [
    (WizardStep::Source, "source", "set-import-step-source"),
    (WizardStep::Items, "items", "set-import-step-items"),
    (WizardStep::Progress, "progress", "set-import-step-progress"),
];

/// One step pill: the accent one is the step on show, the others are outlined.
fn render_pill(ui: &mut Ui, draw: &WizardDraw<'_>, (current, step): (WizardStep, &(WizardStep, &str, &str))) {
    let id = a11y::make_id(&["import", "step", step.1]);
    let text = draw.i18n.tr(step.2);
    // The current step is the accent badge
    let pill = match current == step.0 {
        true => badge_accent(ui, draw.theme, &id, &text),
        false => badge_outline(ui, draw.theme, &id, &text),
    };
    a11y::set_label(ui.ctx(), &pill, &text);
}

/// The three step pills, 8 px apart.
fn render_pills(ui: &mut Ui, draw: &WizardDraw<'_>, current: WizardStep) {
    // The row is as high as its pills, not as a control
    ui.spacing_mut().interact_size.y = PILL_HEIGHT;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = PILL_GAP;
        // One pill per step, in order
        for step in &STEPS {
            render_pill(ui, draw, (current, step));
        }
    });
}

/// The body: the pills, then the body of the step, 12 px apart.
fn render_body(ui: &mut Ui, draw: &WizardDraw<'_>, form: &mut WizardForm) -> Option<WizardAction> {
    ui.spacing_mut().item_spacing.y = BLOCK_GAP;
    render_pills(ui, draw, form.step);
    // The body of the step lays out its lines 8 px apart
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = LINE_GAP;
        render_step(ui, draw, form)
    })
    .inner
}

/// The body of the step on show; only the source step can ask for something.
fn render_step(ui: &mut Ui, draw: &WizardDraw<'_>, form: &mut WizardForm) -> Option<WizardAction> {
    // One body per step
    match form.step {
        WizardStep::Source => render_source(ui, draw, form),
        WizardStep::Items => render_items_only(ui, draw, form),
        WizardStep::Progress => render_progress_only(ui, draw, form),
    }
}

/// The items step; it asks for nothing.
fn render_items_only(ui: &mut Ui, draw: &WizardDraw<'_>, form: &mut WizardForm) -> Option<WizardAction> {
    render_items(ui, draw, form);
    None
}

/// The progress step; it asks for nothing.
fn render_progress_only(ui: &mut Ui, draw: &WizardDraw<'_>, form: &WizardForm) -> Option<WizardAction> {
    render_progress(ui, draw, form);
    None
}

/// Draws the wizard and returns what the user asked.
pub fn show_wizard(ui: &mut Ui, draw: &WizardDraw<'_>, form: &mut WizardForm) -> Option<WizardAction> {
    let id = a11y::make_id(&["import", "wizard"]);
    let title = draw.i18n.tr("set-import-title");
    // What the footer needs is read before the body may change the form
    let busy = running(draw.flow, form);
    let cell = RefCell::new(form);
    // The wizard stands on the card colour (the old one is a card), the footer band on its own
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, draw.theme.palette().bg_card);
    let spec = DialogWindowSpec {
        id: &id,
        title: &title,
        head: None,
        dismissable: false,
        footer: true,
    };
    // The wizard is the window's whole content: the body of the step and the footer band with its buttons
    let shown = dialog_window(
        ui,
        draw.theme,
        &spec,
        |ui, _| render_body(ui, draw, &mut cell.borrow_mut()),
        |ui, _| render_footer(ui, draw, &cell.borrow(), busy),
    );
    shown.body.or(shown.foot.flatten())
}

/// Step 1: the folders, the note for the chosen one, Browse and the `.sxb` option.
fn render_source(ui: &mut Ui, draw: &WizardDraw<'_>, form: &mut WizardForm) -> Option<WizardAction> {
    let all = folders(draw.flow);
    ui.label(draw.i18n.tr("set-import-source-hint"));
    // Nothing to choose from yet: say how to find one
    if all.is_empty() {
        ui.label(draw.i18n.tr("set-import-none"));
    }
    let items: Vec<ListItem<'_>> = all
        .iter()
        .enumerate()
        .map(|(i, folder)| ListItem {
            id: Box::leak(a11y::make_id(&["import", "folder", &i.to_string()]).into_boxed_str()),
            label: folder,
        })
        .collect();
    let current = selected_folder(draw.flow, form).and_then(|f| all.iter().position(|x| *x == f));
    // A click on a row chooses its folder
    if let Some(index) = list_box(
        ui,
        draw.theme,
        &a11y::make_id(&["import", "folders"]),
        &draw.i18n.tr("set-import-folders"),
        &items,
        current,
    ) {
        form.selected = all.get(index).cloned();
    }
    render_state_note(ui, draw, form);
    render_source_buttons(ui, draw)
}

/// What is known about the chosen folder, when it is a problem.
fn render_state_note(ui: &mut Ui, draw: &WizardDraw<'_>, form: &WizardForm) {
    // Only the two problems have a note
    match state_of(draw.flow, form) {
        Some("nothing-found") => {
            ui.label(draw.i18n.tr("set-import-nothing-found"));
        }
        Some("unreadable") => {
            ui.label(draw.i18n.tr("set-import-unreadable"));
        }
        _ => {}
    }
}

/// Browse and the `.sxb` option.
fn render_source_buttons(ui: &mut Ui, draw: &WizardDraw<'_>) -> Option<WizardAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        // Browse first, then the backup option
        for (name, key, result) in [
            ("browse", "set-import-browse", WizardAction::Browse),
            ("sxb", "set-import-sxb", WizardAction::ImportBackup),
        ] {
            let id = a11y::make_id(&["import", name]);
            let pressed = button(
                ui,
                draw.theme,
                &id,
                &draw.i18n.tr(key),
                ButtonVariant::Default,
                false,
                true,
            );
            action = action.take().or(pressed.clicked().then_some(result));
        }
    });
    action
}

/// Step 2: the six items and the keychain note.
fn render_items(ui: &mut Ui, draw: &WizardDraw<'_>, form: &mut WizardForm) {
    ui.label(draw.i18n.tr("set-import-items-hint"));
    // One check box per item
    for (item, on) in ITEMS.iter().zip(form.items.iter_mut()) {
        toggle(
            ui,
            draw.theme,
            &a11y::make_id(&["import", "item", item]),
            &draw.i18n.tr(&format!("set-import-item-{item}")),
            on,
            ToggleKind::Checkbox,
            true,
        );
    }
    // The note under the items: 12 px on a 16 px line in the tertiary colour (`.hint`)
    let note = RichText::new(draw.i18n.tr("set-import-keychain-note"))
        .size(12.0)
        .line_height(Some(16.0))
        .color(draw.theme.palette().text_tertiary);
    ui.label(note);
}

/// Step 3: one row per item, and the failure when there is one.
fn render_progress(ui: &mut Ui, draw: &WizardDraw<'_>, form: &WizardForm) {
    // A ticked item is waiting for the run, an unticked one is skipped
    for (item, on) in ITEMS.iter().zip(form.items) {
        render_item_state(ui, draw, item, on);
    }
    // The reason of a failed import
    if let Some(key) = &draw.flow.error_key {
        render_failure(ui, draw, key);
    }
}

/// The text key of an item's state: waiting for the run, or skipped.
fn state_key(on: bool) -> &'static str {
    // A ticked item waits for the run
    if on {
        "set-import-pending"
    } else {
        "set-import-skipped"
    }
}

/// One item with its state.
fn render_item_state(ui: &mut Ui, draw: &WizardDraw<'_>, item: &str, on: bool) {
    let name = draw.i18n.tr(&format!("set-import-item-{item}"));
    let state = draw.i18n.tr(state_key(on));
    ui.label(format!("{name}: {state}"));
}

/// The reason a run failed.
fn render_failure(ui: &mut Ui, draw: &WizardDraw<'_>, key: &str) {
    let reason = draw.i18n.tr(key);
    ui.colored_label(
        draw.theme.palette().error,
        format!("{} {reason}", draw.i18n.tr("set-import-failed")),
    );
}

/// Back is locked on the first step and while running.
fn can_go_back(form: &WizardForm, busy: bool) -> bool {
    // Only a later step that is not running can go back
    form.step != WizardStep::Source && !busy
}

/// The footer buttons, right to left: Cancel at the edge, the forward button of the step, then Back.
fn render_footer(ui: &mut Ui, draw: &WizardDraw<'_>, form: &WizardForm, busy: bool) -> Option<WizardAction> {
    let folder = selected_folder(draw.flow, form);
    // Cancel is locked while running
    let cancel = render_nav_button(
        ui,
        draw,
        "cancel",
        "set-import-cancel",
        (!busy, false),
        WizardAction::Cancel,
    );
    // The forward button of the step (none on the last step)
    let forward = render_forward(ui, draw, form, folder);
    // Back is locked on the first step and while running
    let back = render_nav_button(
        ui,
        draw,
        "back",
        "set-import-back",
        (can_go_back(form, busy), false),
        WizardAction::Back,
    );
    back.or(forward).or(cancel)
}

/// Next on the source step, Import on the items step, nothing while the run goes on.
fn render_forward(
    ui: &mut Ui,
    draw: &WizardDraw<'_>,
    form: &WizardForm,
    folder: Option<String>,
) -> Option<WizardAction> {
    // Pick the button of the current step
    match form.step {
        WizardStep::Source => render_next(ui, draw, form),
        WizardStep::Items => render_run(ui, draw, form, folder),
        WizardStep::Progress => None,
    }
}

/// Next on the source step; enabled once a folder was found.
fn render_next(ui: &mut Ui, draw: &WizardDraw<'_>, form: &WizardForm) -> Option<WizardAction> {
    let ready = state_of(draw.flow, form) == Some("found");
    render_nav_button(
        ui,
        draw,
        "next",
        "set-import-next",
        (ready, true),
        WizardAction::Next,
    )
}

/// Import on the items step; enabled when an item is ticked.
fn render_run(
    ui: &mut Ui,
    draw: &WizardDraw<'_>,
    form: &WizardForm,
    folder: Option<String>,
) -> Option<WizardAction> {
    let run = WizardAction::Run {
        folder: folder.unwrap_or_default(),
        items: ticked(form),
    };
    render_nav_button(
        ui,
        draw,
        "run",
        "set-import-run",
        (form.items.contains(&true), true),
        run,
    )
}

/// One footer button, the accent one when `primary`; `enabled` says whether it can be pressed.
fn render_nav_button(
    ui: &mut Ui,
    draw: &WizardDraw<'_>,
    name: &str,
    key: &str,
    (enabled, primary): (bool, bool),
    action: WizardAction,
) -> Option<WizardAction> {
    let id = a11y::make_id(&["import", name]);
    let label = draw.i18n.tr(key);
    // The forward button is the accent one
    let variant = match primary {
        true => ButtonVariant::Primary,
        false => ButtonVariant::Default,
    };
    let spec = ButtonSpec {
        id: &id,
        label: &label,
        icon: None,
        hint: None,
        variant,
        active: false,
        enabled,
        height: H_MD,
    };
    button_ex(ui, draw.theme, &spec).clicked().then_some(action)
}
