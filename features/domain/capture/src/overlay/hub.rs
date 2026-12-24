//! The overlay hub: the [`RegionSelector`] the capture flow blocks on while the overlay windows (drawn by the app) answer.
//!
//! Original: `RegionCaptureForm.ShowDialog` returning on mouse-up. Ported from: `$TS` `overlays/overlay-manager.ts`
//! (`select`, `finish`, `pending`, `recover`, `prepare`; plan P3-11). The flow thread calls `select` and waits; the UI thread
//! polls [`OverlayHub::session`], draws one window per display and reports with [`OverlayHub::finish`]. The first answer wins,
//! a new request replaces the old one (which ends as cancelled), and a late or foreign answer is ignored.

use super::layout::{OverlaySpec, union_bounds};
use super::options::RegionCaptureOptions;
use super::state::{PhysRect, Pt, WindowHit};
use crate::ports::{RegionSelector, SelectMode, SelectRequest, Selection};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use sx_contracts::image::RgbaImage;
use sx_platform::windows::WindowInspector;

/// One display of a session: where it is and the frozen picture over it.
#[derive(Clone, Debug)]
pub struct DisplayView {
    /// Placement and scale.
    pub spec: OverlaySpec,
    /// The frozen frame of this display (shared, never copied).
    pub frame: RgbaImage,
}

/// Everything the overlay windows need for one request.
#[derive(Clone, Debug)]
pub struct Session {
    /// Request id; answers for another id are ignored.
    pub id: u64,
    /// One entry per display.
    pub displays: Vec<DisplayView>,
    /// Union of all displays (a selection may span them).
    pub virtual_bounds: PhysRect,
    /// What the user picks.
    pub mode: SelectMode,
    /// What the overlay obeys.
    pub options: RegionCaptureOptions,
    /// Window and control rectangles to snap to, front first.
    pub windows: Vec<WindowHit>,
    /// The annotation tools are offered.
    pub allow_annotation: bool,
    /// Drawn over the real screen.
    pub live: bool,
    /// The rectangle of the last region capture.
    pub last_region: Option<PhysRect>,
    /// The host can move the OS cursor, so the arrow keys warp it.
    pub cursor_warp: bool,
}

/// The request the flow waits on.
struct Active {
    session: Arc<Session>,
    answer: Sender<Option<Selection>>,
}

/// Moves the OS cursor to a physical virtual-screen point.
pub type Warp = Arc<dyn Fn(Pt) + Send + Sync>;

/// The shared meeting point of the flow and the overlay windows.
pub struct OverlayHub {
    inspector: Option<Arc<dyn WindowInspector>>,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    active: Mutex<Option<Active>>,
    // The windows of a grab that has started and has no pictures yet (F7-02)
    pending: Mutex<Option<Vec<OverlaySpec>>>,
    prepared: Mutex<Option<Vec<WindowHit>>>,
    warp: Mutex<Option<Warp>>,
    warped: Mutex<Vec<Pt>>,
    next_id: Mutex<u64>,
}

impl OverlayHub {
    /// A hub; `inspector` supplies the window rectangles (`None`: no snapping).
    pub fn new(inspector: Option<Arc<dyn WindowInspector>>) -> Self {
        Self {
            inspector,
            wake: Mutex::new(None),
            active: Mutex::new(None),
            pending: Mutex::new(None),
            prepared: Mutex::new(None),
            warp: Mutex::new(None),
            warped: Mutex::new(Vec::new()),
            next_id: Mutex::new(0),
        }
    }

    /// Sets what repaints the UI when a request arrives or ends.
    pub fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut slot) = self.wake.lock() {
            *slot = Some(wake);
        }
    }

    /// Sets what moves the OS cursor (`WindowController.setCursorPosition`); without it the arrow keys move a virtual crosshair.
    pub fn set_warp(&self, warp: Warp) {
        if let Ok(mut slot) = self.warp.lock() {
            *slot = Some(warp);
        }
    }

    /// Moves the OS cursor to `point`; nothing happens without a host hook.
    pub fn warp_cursor(&self, point: Pt) {
        let warp = self.warp.lock().ok().and_then(|w| w.clone());
        // A host without the hook leaves the cursor alone
        if let Some(warp) = warp {
            warp(point);
            // The last 64 warps are kept so a test can read where the cursor was sent
            if let Ok(mut all) = self.warped.lock() {
                all.push(point);
                let excess = all.len().saturating_sub(64);
                all.drain(..excess);
            }
        }
    }

    /// The points the OS cursor was warped to, oldest first.
    pub fn warps(&self) -> Vec<Pt> {
        self.warped.lock().map(|w| w.clone()).unwrap_or_default()
    }

    /// The request the windows show now, if any.
    pub fn session(&self) -> Option<Arc<Session>> {
        self.active
            .lock()
            .ok()
            .and_then(|a| a.as_ref().map(|a| a.session.clone()))
    }

    /// Whether the overlay windows are wanted: a grab is in progress or a request is shown (plan v7 card K7-07). It clones
    /// nothing, so the frame can ask it every time.
    pub fn is_wanted(&self) -> bool {
        // Either one keeps the windows; a poisoned lock is no request
        self.active.lock().is_ok_and(|a| a.is_some()) || self.pending.lock().is_ok_and(|p| p.is_some())
    }

    /// The windows to create now, before their pictures exist (`RegionSelector::open`), if a grab is in progress.
    pub fn pending(&self) -> Option<Vec<OverlaySpec>> {
        self.pending.lock().ok().and_then(|p| p.clone())
    }

    /// Replaces what is pending (`None` clears it); true when this changed it.
    fn set_pending(&self, specs: Option<Vec<OverlaySpec>>) -> bool {
        // A poisoned lock means the UI died: nothing is pending
        let Ok(mut slot) = self.pending.lock() else {
            // No change
            return false;
        };
        let changed = *slot != specs;
        *slot = specs;
        changed
    }

    /// Answers request `id`: the first answer resolves the waiting flow, a foreign or late id is ignored.
    pub fn finish(&self, id: u64, selection: Option<Selection>) {
        let taken = {
            // A poisoned lock means a UI thread panicked: there is no request to answer
            let Ok(mut active) = self.active.lock() else {
                // Nothing to finish
                return;
            };
            // Only the request on screen can be answered
            if active.as_ref().is_none_or(|a| a.session.id != id) {
                return;
            }
            active.take()
        };
        // Only the request that is still active gets its answer; a late duplicate finds nothing
        if let Some(a) = taken {
            // The flow may have gone away; nothing to tell then
            let _ = a.answer.send(selection);
        }
        self.wake_ui();
    }

    /// Cancels the request on screen (an overlay page crashed and can never answer, `$TS` `recover`).
    pub fn cancel(&self) {
        let id = self.session().map(|s| s.id);
        // Cancel only when there is an active request
        if let Some(id) = id {
            self.finish(id, None);
        }
    }

    fn wake_ui(&self) {
        let wake = self.wake.lock().ok().and_then(|w| w.clone());
        // Ask the UI to repaint so the overlay windows open or close at once
        if let Some(wake) = wake {
            wake();
        }
    }

    /// The window rectangles for `options`, front first: children before their windows, minimised and empty ones dropped.
    fn fetch_windows(&self, options: &RegionCaptureOptions) -> Vec<WindowHit> {
        // Snapping is off or there is nothing to ask
        let Some(inspector) = self.inspector.as_ref().filter(|_| options.detect_windows) else {
            return Vec::new();
        };
        // Window detection is best effort: a failing inspector means no window rectangles
        let Ok(list) = inspector.list_windows(options.detect_controls) else {
            // Fall back to no rectangles instead of failing the capture
            return Vec::new();
        };
        let usable: Vec<_> = list
            .into_iter()
            .filter(|w| !w.is_minimized && w.bounds.width > 0.0 && w.bounds.height > 0.0)
            // Controls only snap when asked for
            .filter(|w| options.detect_controls || w.parent_id.is_none())
            .collect();
        // A control must win over the window it sits in
        let (children, tops): (Vec<_>, Vec<_>) = usable.into_iter().partition(|w| w.parent_id.is_some());
        children
            .into_iter()
            .chain(tops)
            .map(|w| WindowHit {
                id: w.id,
                bounds: w.bounds,
            })
            .collect()
    }

    fn next_id(&self) -> u64 {
        // A poisoned counter lock falls back to id 0; the hub then treats the request as stale
        let Ok(mut n) = self.next_id.lock() else { return 0 };
        *n += 1;
        *n
    }
}

impl RegionSelector for OverlayHub {
    fn prepare(&self) {
        // The list is fetched now, while the screen is grabbed, so `select` does not wait for it
        let options = RegionCaptureOptions::default();
        let hits = self.fetch_windows(&options);
        // Keep the early window fetch for the next `select`
        if let Ok(mut slot) = self.prepared.lock() {
            *slot = Some(hits);
        }
    }

    fn open(&self, displays: &[OverlaySpec]) {
        // No display, no window to ask for
        if displays.is_empty() {
            return;
        }
        // The UI creates the windows while the grab runs
        self.set_pending(Some(displays.to_vec()));
        self.wake_ui();
    }

    fn close(&self) {
        // Only a pending request needs the UI told: the windows go away at its next pass
        if self.set_pending(None) {
            self.wake_ui();
        }
    }

    fn select(&self, request: &SelectRequest<'_>) -> Option<Selection> {
        // The pictures are here (or there are none): the windows asked for early are now the session's, or not needed
        let had_pending = self.set_pending(None);
        // Nothing frozen: nothing to select from, and the windows asked for early go away
        if request.frames.is_empty() {
            // The UI is told only when it has windows to drop
            if had_pending {
                self.wake_ui();
            }
            // Cancelled
            return None;
        }
        let displays: Vec<DisplayView> = request
            .frames
            .iter()
            .enumerate()
            .map(|(i, f)| DisplayView {
                spec: OverlaySpec::numbered(i, f.bounds, f.scale_factor),
                frame: f.image.clone(),
            })
            .collect();
        let bounds: Vec<PhysRect> = displays.iter().map(|d| d.spec.bounds).collect();
        // A prepared list is used once; without one it is fetched now
        let prepared = self.prepared.lock().ok().and_then(|mut p| p.take());
        // Window rectangles are only needed when window detection is on
        let windows = if request.options.detect_windows {
            // A list prepared before the options were known holds controls: without control detection it is fetched anew
            prepared
                .filter(|p| !p.is_empty() && request.options.detect_controls)
                .unwrap_or_else(|| self.fetch_windows(request.options))
        } else {
            Vec::new()
        };
        let session = Arc::new(Session {
            id: self.next_id(),
            virtual_bounds: union_bounds(&bounds),
            displays,
            mode: request.mode,
            options: request.options.clone(),
            windows,
            allow_annotation: request.allow_annotation && !request.live,
            live: request.live,
            last_region: request.last_region,
            cursor_warp: self.warp.lock().is_ok_and(|w| w.is_some()),
        });
        let (tx, rx) = channel();
        let replaced = {
            // A poisoned lock means the UI died: resolve the request as cancelled
            let Ok(mut active) = self.active.lock() else {
                // Cancelled
                return None;
            };
            active.replace(Active { session, answer: tx })
        };
        // A second request replaces the first, which ends as cancelled
        if let Some(old) = replaced {
            let _ = old.answer.send(None);
        }
        self.wake_ui();
        // A dropped sender (the hub replaced this request) is a cancel
        rx.recv().unwrap_or(None)
    }
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
