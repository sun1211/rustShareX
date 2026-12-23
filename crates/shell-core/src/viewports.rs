//! The viewport registry: which OS windows the shell shows and how long their native window lives (architect §7.10,
//! §9.15, plan R5-06).
//!
//! Original: none (WinForms forms). Ported from: `$TS` window manager (`registry.ts`, `lazy-window.ts`,
//! `idle-release.ts`). A window is *open* because the shell state says so; opening creates the native window lazily;
//! a closed window keeps its native window for [`IDLE_RELEASE`] and is then released (issue 005: a hidden window
//! must give its memory back). Overlays are parked instead: created once, hidden, never released (RS1, ADR 0004).

use crate::kinds::{ViewportClass, ViewportKind};
use std::collections::HashMap;
use std::time::Duration;

/// How long a closed window keeps its native window before the shell releases it.
pub const IDLE_RELEASE: Duration = Duration::from_secs(60);

/// How long a closed window of `kind` keeps its native window: a toast keeps none (it is destroyed with its
/// toast, plan v7 card U7-05), every other window the idle delay.
fn release_delay(kind: ViewportKind) -> Duration {
    // A toast window has nothing to come back to: the next toast makes a new one
    if kind.class() == ViewportClass::Toast {
        return Duration::ZERO;
    }
    IDLE_RELEASE
}

/// Where a window was last placed, in UI units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// The life of one window kind.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    /// A native window exists (shown or hidden).
    created: bool,
    /// When the window was last closed, while it is closed and still created.
    hidden_since: Option<Duration>,
}

/// The windows, in the order they were opened.
#[derive(Clone, Debug)]
pub struct Viewports {
    open: Vec<ViewportKind>,
    slots: HashMap<ViewportKind, Slot>,
    bounds: HashMap<ViewportKind, Bounds>,
    /// How many toast windows were opened since the start (the e2e counter `toast_requested` reads it).
    toast_opens: u64,
}

impl Default for Viewports {
    fn default() -> Self {
        // The main window is open and created from the start
        let mut viewports = Self {
            open: Vec::new(),
            slots: HashMap::new(),
            bounds: HashMap::new(),
            toast_opens: 0,
        };
        viewports.show(ViewportKind::Main);
        viewports
    }
}

impl Viewports {
    /// The open windows, oldest first.
    pub fn open(&self) -> &[ViewportKind] {
        &self.open
    }

    /// Whether `kind` is open.
    pub fn is_open(&self, kind: ViewportKind) -> bool {
        self.open.contains(&kind)
    }

    /// Whether a native window exists for `kind` (open, or closed but not yet released).
    pub fn is_created(&self, kind: ViewportKind) -> bool {
        self.slots.get(&kind).is_some_and(|s| s.created)
    }

    /// The windows the draw phase must draw: only the open ones, so a hidden window never repaints.
    pub fn visible(&self) -> impl Iterator<Item = ViewportKind> + '_ {
        self.open.iter().copied()
    }

    /// Opens `kind`, creating its native window on first use. False when it was already open.
    pub fn show(&mut self, kind: ViewportKind) -> bool {
        // Opening an open window changes nothing
        if self.is_open(kind) {
            return false;
        }
        self.open.push(kind);
        // A toast window that opens is a toast that was requested
        if kind.class() == ViewportClass::Toast {
            self.toast_opens += 1;
        }
        // Lazy creation: the native window exists from the first time the window opens
        self.slots.insert(
            kind,
            Slot {
                created: true,
                hidden_since: None,
            },
        );
        true
    }

    /// Closes `kind` at time `now`; the native window stays until [`Viewports::release_idle`]. False when it was
    /// not open.
    pub fn close(&mut self, kind: ViewportKind, now: Duration) -> bool {
        // Closing a closed window changes nothing
        let Some(position) = self.open.iter().position(|k| *k == kind) else {
            return false;
        };
        self.open.remove(position);
        // The idle clock starts when the window is hidden
        if let Some(slot) = self.slots.get_mut(&kind) {
            slot.hidden_since = Some(now);
        }
        true
    }

    /// Creates the native window of `kind` hidden (an overlay parked at start-up).
    pub fn park(&mut self, kind: ViewportKind) {
        // A parked window is created but not open; it has no idle clock, and overlays are never released
        self.slots.entry(kind).or_default().created = true;
    }

    /// Releases the native window of every closed window that has been hidden for [`IDLE_RELEASE`] and returns
    /// their kinds. Overlays are never released.
    pub fn release_idle(&mut self, now: Duration) -> Vec<ViewportKind> {
        let mut released = Vec::new();
        // Walk every slot once; only hidden, created, non-overlay windows past the delay qualify
        for (kind, slot) in &mut self.slots {
            let idle_for = slot.hidden_since.map(|since| now.saturating_sub(since));
            let due = idle_for.is_some_and(|d| d >= release_delay(*kind));
            // Overlays are never released; others only after the idle time
            if slot.created && kind.class() != ViewportClass::Overlay && due {
                slot.created = false;
                slot.hidden_since = None;
                released.push(*kind);
            }
        }
        // The map has no order; the answer does
        released.sort();
        released
    }

    /// How many toast windows were opened since the start.
    #[must_use]
    pub fn toast_opens(&self) -> u64 {
        self.toast_opens
    }

    /// The UI stack goes Down: no native window survives. Every window that had one (open, or closed and not yet released) is
    /// forgotten, and its kind is returned so its content can let go of its pictures. The remembered bounds stay.
    pub fn release_all(&mut self) -> Vec<ViewportKind> {
        // The windows that had a native window, whether they were shown or only hidden
        let mut released: Vec<ViewportKind> = self
            .slots
            .iter()
            .filter(|(_, slot)| slot.created)
            .map(|(kind, _)| *kind)
            .collect();
        // The map has no order; the answer does
        released.sort();
        self.open.clear();
        self.slots.clear();
        released
    }

    /// How long from `now` until the first closed window is due for release (zero for one that is already due); `None` when no
    /// closed window waits. The shell asks for a frame at that time, because an idle app draws none.
    #[must_use]
    pub fn next_release(&self, now: Duration) -> Option<Duration> {
        // The earliest due time among the windows `release_idle` would release
        self.slots
            .iter()
            .filter(|(kind, slot)| slot.created && kind.class() != ViewportClass::Overlay)
            .filter_map(|(kind, slot)| slot.hidden_since.map(|since| (since, release_delay(*kind))))
            .map(|(since, delay)| (since + delay).saturating_sub(now))
            .min()
    }

    /// Remembers where `kind` was placed.
    pub fn remember_bounds(&mut self, kind: ViewportKind, bounds: Bounds) {
        self.bounds.insert(kind, bounds);
    }

    /// Where `kind` was last placed.
    pub fn bounds(&self, kind: ViewportKind) -> Option<Bounds> {
        self.bounds.get(&kind).copied()
    }

    /// The remembered bounds keyed by window id, for the settings feature to persist.
    pub fn export_bounds(&self) -> Vec<(&'static str, Bounds)> {
        let mut rows: Vec<_> = self.bounds.iter().map(|(k, b)| (k.id(), *b)).collect();
        // Stable order for the settings file
        rows.sort_by_key(|(id, _)| *id);
        rows
    }

    /// Restores persisted bounds; ids that are no window kind are ignored.
    pub fn import_bounds<'a>(&mut self, rows: impl IntoIterator<Item = (&'a str, Bounds)>) {
        // A stale id from an older version is dropped rather than failing start-up
        for (id, bounds) in rows {
            // Unknown ids (from a newer version) are skipped
            if let Some(kind) = ViewportKind::from_id(id) {
                self.bounds.insert(kind, bounds);
            }
        }
    }
}
