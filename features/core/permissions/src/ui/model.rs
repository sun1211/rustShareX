//! What the checklist and the onboarding window decide before drawing: row order, texts, tones, the refresh spin.
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/checklist/checklist.tsx` (`rowText`, `statusText`,
//! `useChecklist`) and `onboarding.tsx` (`onboardingRows`, the restart offer).

use crate::rules::{ALL_PERMISSIONS, ChecklistItem, ChecklistKind, ChecklistStatus, PermissionName};

/// The shortest time the refresh icon spins: a read that ends at once is still seen to run.
pub const MIN_SPIN_MS: u64 = 600;
/// The longest the spin waits for an answer; a read that never answers (it failed) ends the spin here.
pub const MAX_SPIN_MS: u64 = 5_000;

/// The colour family of a status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Granted.
    Success,
    /// Needs attention.
    Warning,
    /// Not granted.
    Error,
    /// Not needed.
    Neutral,
}

/// One drawn row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The row name in ids and texts: `screen-recording`, `ffmpeg`, `hotkeys`.
    pub slug: String,
    /// What it is about.
    pub kind: ChecklistKind,
    /// Its status.
    pub status: ChecklistStatus,
    /// The permission whose pane the row opens (permission rows only).
    pub pane: Option<PermissionName>,
    /// The row has an "Open System Settings" button.
    pub has_button: bool,
    /// The extra line under the reason (FFmpeg: path and version).
    pub detail: Option<String>,
}

/// The row order of the design: the five permissions, FFmpeg, then the hotkeys.
fn order_of(slug: &str) -> usize {
    ALL_PERMISSIONS
        .iter()
        .position(|p| p.slug() == slug)
        // FFmpeg and the hotkeys follow the permissions; an unknown row goes last
        .unwrap_or(match slug {
            "ffmpeg" => ALL_PERMISSIONS.len(),
            "hotkeys" => ALL_PERMISSIONS.len() + 1,
            _ => ALL_PERMISSIONS.len() + 2,
        })
}

/// The permission a store id names (`permission:camera`).
fn permission_of(id: &str) -> Option<PermissionName> {
    let slug = id.strip_prefix("permission:")?;
    ALL_PERMISSIONS.iter().copied().find(|p| p.slug() == slug)
}

/// Whether the row shows the button: only the three permissions with a page of their own that need a decision.
fn has_button(name: PermissionName) -> bool {
    matches!(
        name,
        PermissionName::ScreenRecording | PermissionName::Accessibility | PermissionName::InputMonitoring
    )
}

/// One drawn row from a store row.
fn row_of(item: &ChecklistItem) -> Row {
    let pane = permission_of(&item.id);
    Row {
        slug: item.id.strip_prefix("permission:").unwrap_or(&item.id).to_owned(),
        kind: item.kind,
        status: item.status,
        pane,
        has_button: pane.is_some_and(has_button) && item.status != ChecklistStatus::NotNeeded,
        detail: item.detail.clone().filter(|d| !d.is_empty()),
    }
}

/// The rows of the checklist page in the design's order, whatever order the store lists them in.
pub fn checklist_rows(items: &[ChecklistItem]) -> Vec<Row> {
    let mut rows: Vec<Row> = items.iter().map(row_of).collect();
    // A stable sort keeps the store's order for rows the design does not know
    rows.sort_by_key(|r| order_of(&r.slug));
    rows
}

/// The rows of the onboarding window: the permissions only.
pub fn onboarding_rows(items: &[ChecklistItem]) -> Vec<Row> {
    checklist_rows(items)
        .into_iter()
        .filter(|r| r.kind == ChecklistKind::Permission)
        .collect()
}

/// The translation key of a status text.
pub fn status_key(status: ChecklistStatus) -> &'static str {
    // One text per status
    match status {
        ChecklistStatus::Granted => "perm-status-granted",
        ChecklistStatus::Warning => "perm-status-warning",
        ChecklistStatus::Missing => "perm-status-missing",
        ChecklistStatus::NotNeeded => "perm-status-not-needed",
    }
}

/// The colour family of a status.
pub fn tone_of(status: ChecklistStatus) -> Tone {
    // One tone per status
    match status {
        ChecklistStatus::Granted => Tone::Success,
        ChecklistStatus::Warning => Tone::Warning,
        ChecklistStatus::Missing => Tone::Error,
        ChecklistStatus::NotNeeded => Tone::Neutral,
    }
}

/// The refresh spin: one read at a time, and the icon turns for a moment at least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spin {
    /// When the running read started and the store revision it started from.
    running: Option<(u64, u64)>,
}

impl Spin {
    /// The Refresh button was pressed: true when a read must start, false while one already runs.
    pub fn press(&mut self, now_ms: u64, revision: u64) -> bool {
        // A press during the spin does nothing; one after it starts again
        if self.spinning(now_ms, revision) {
            return false;
        }
        self.running = Some((now_ms, revision));
        true
    }

    /// Whether the icon still turns at `now_ms`; the spin ends once the minimum passed and the answer (a new
    /// revision) arrived, or the answer is overdue.
    pub fn spinning(&mut self, now_ms: u64, revision: u64) -> bool {
        // Not running: nothing turns
        let Some((started, from)) = self.running else {
            // The icon stands still
            return false;
        };
        let elapsed = now_ms.saturating_sub(started);
        let answered = revision != from;
        // The answer is in and the icon turned long enough, or no answer came in time
        let done = (answered && elapsed >= MIN_SPIN_MS) || elapsed >= MAX_SPIN_MS;
        // A finished spin forgets its read
        if done {
            self.running = None;
        }
        !done
    }
}

/// Whether the window just came back to the front (the user may have changed System Settings).
pub fn gained_focus(was_focused: bool, is_focused: bool) -> bool {
    !was_focused && is_focused
}

/// Watches the Screen Recording row: macOS applies the permission only after a restart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenWatch {
    /// Screen Recording was missing when first seen.
    was_missing: Option<bool>,
    /// A grant was seen after it; the restart offer stays.
    granted_since: bool,
}

impl ScreenWatch {
    /// Notes the rows of this frame and says whether the restart offer shows.
    pub fn observe(&mut self, items: &[ChecklistItem]) -> bool {
        let status = items
            .iter()
            .find(|i| permission_of(&i.id) == Some(PermissionName::ScreenRecording))
            .map(|i| i.status);
        // The first reading decides what "granted while open" means
        if self.was_missing.is_none() {
            self.was_missing = status.map(|s| s == ChecklistStatus::Missing);
        }
        // Missing at first and granted now: the OS wants a restart
        if self.was_missing == Some(true) && status == Some(ChecklistStatus::Granted) {
            self.granted_since = true;
        }
        self.granted_since
    }
}
