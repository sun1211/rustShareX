//! The pages of the task settings window: the default task settings, or one workflow with the override pattern.
//!
//! Original: `TaskSettingsWindow` (the tabs). Ported from: `$TS task-pages.ts` (`buildTaskPages`, `OVERRIDE_FLAGS`,
//! `gated`, `section`). The page tables themselves are generated into `defs.rs`.

use super::defs::defs;
use sx_settings_model::build::{card, check};
use sx_settings_model::{Condition, Control, Lit, Page};

/// What the window edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The default task settings of the application: no Task page, no override cards.
    Default,
    /// One workflow: the Task page first, and every overridable section behind its override card.
    Workflow,
}

/// A section a workflow can override: its name, the override card id and the `UseDefault*` flag.
const OVERRIDES: [(&str, &str, &str); 7] = [
    ("general", "t-override-general", "UseDefaultGeneralSettings"),
    ("image", "t-override-image", "UseDefaultImageSettings"),
    ("capture", "t-override-capture", "UseDefaultCaptureSettings"),
    ("upload", "t-override-upload", "UseDefaultUploadSettings"),
    ("tools", "t-override-tools", "UseDefaultToolsSettings"),
    ("actions", "t-override-actions", "UseDefaultActions"),
    ("advanced", "t-override-advanced", "UseDefaultAdvancedSettings"),
];

/// The buttons `$TS` ships disabled until their card is built (`task-pages.ts:102` and `:119`, `pending: "P5-15"`): the
/// control id and the card. `defs.rs` is a one-off export of `task-pages.ts` without the `pending` flag.
const PENDING: [(&str, &str); 2] = [("t-destinations", "P5-15"), ("t-generalDestinations", "P5-15")];

/// The first path segment of each section and the flag that governs it.
const SECTION_KEYS: [(&str, &str); 7] = [
    ("GeneralSettings", "UseDefaultGeneralSettings"),
    ("ImageSettings", "UseDefaultImageSettings"),
    ("CaptureSettings", "UseDefaultCaptureSettings"),
    ("UploadSettings", "UseDefaultUploadSettings"),
    ("ToolsSettings", "UseDefaultToolsSettings"),
    ("ExternalPrograms", "UseDefaultActions"),
    ("AdvancedSettings", "UseDefaultAdvancedSettings"),
];

/// The `UseDefault*` flag that governs a path, or `None` when the path is not inside an overridable section.
pub fn flag_of_path(path: &str) -> Option<&'static str> {
    let document = sx_settings_model::document_path(path);
    let head = document.split('.').next().unwrap_or("");
    // The section object the path starts in
    SECTION_KEYS
        .iter()
        .find(|(key, _)| *key == head)
        .map(|(_, flag)| *flag)
}

/// The section's controls are editable only while the flag says "not using the defaults".
fn gate(control: Control, flag: &'static str) -> Control {
    let own = Condition::Is(flag, Lit::Bool(false));
    // A control with a rule of its own needs both
    let rule = match control.enabled_when.clone() {
        Some(existing) => Condition::All(vec![own, existing]),
        None => own,
    };
    control.enabled(rule)
}

/// The control, marked pending when `$TS` ships it so.
fn mark_pending(control: Control) -> Control {
    // A listed button waits for its card; every other control is as defined
    match PENDING.iter().find(|(id, _)| *id == control.id) {
        Some((_, card)) => control.pending(card),
        None => control,
    }
}

/// The pages of one mode, in navigation order.
pub fn pages(mode: Mode) -> Vec<Page> {
    let mut out = Vec::new();
    // The definitions list the Task page first, then the shared pages
    for (index, mut def) in defs().into_iter().enumerate() {
        // Every page, whatever the mode, shows the pending buttons disabled
        for card in &mut def.page.cards {
            card.controls = card.controls.drain(..).map(mark_pending).collect();
        }
        // The Task page belongs to workflows only
        if index == 0 {
            // Skipped for the default settings
            if mode == Mode::Workflow {
                out.push(def.page);
            }
            continue;
        }
        let mut page = def.page;
        // Only a workflow overrides: default settings keep the page as defined
        let section = def.owner.filter(|_| mode == Mode::Workflow);
        // A page of an overridable section gets gated controls and, for the parent page, the override card
        if let Some(owner) = section {
            let (_, card_id, flag) = OVERRIDES
                .iter()
                .find(|(name, _, _)| *name == owner)
                .copied()
                .unwrap_or(OVERRIDES[0]);
            // Grey every control until the section is overridden
            for card in &mut page.cards {
                card.controls = card.controls.drain(..).map(|c| gate(c, flag)).collect();
            }
            // The parent page opens with "Override <section> settings" (the flag shown inverted)
            if def.head {
                page.cards
                    .insert(0, card(card_id, vec![check(card_id, flag).inverted()]));
            }
        }
        out.push(page);
    }
    out
}

/// Every control of the pages, in navigation order.
pub fn controls(pages: &[Page]) -> impl Iterator<Item = &Control> {
    pages
        .iter()
        .flat_map(|p| p.cards.iter().flat_map(|c| c.controls.iter()))
}

/// The control bound to a path (the first one when several share it).
pub fn find_control<'a>(pages: &'a [Page], path: &str) -> Option<&'a Control> {
    let wanted = sx_settings_model::document_path(path);
    controls(pages).find(|c| c.path == Some(wanted.as_str()))
}

/// The control with an id (the id without its `t-` prefix, as the `$TS` ids are written).
pub fn find_by_id<'a>(pages: &'a [Page], id: &str) -> Option<&'a Control> {
    let wanted = format!("t-{id}");
    controls(pages).find(|c| c.id == wanted)
}

/// The configuration paths the pages write (controls with a path, without the override flags' duplicates).
pub fn writable_paths(pages: &[Page]) -> Vec<&'static str> {
    let mut paths: Vec<&'static str> = controls(pages).filter_map(|c| c.path).collect();
    paths.sort_unstable();
    paths.dedup();
    paths
}
