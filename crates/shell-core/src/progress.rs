//! Progress: the latest value of every running task, readable by the draw phase (plan R5-06, screen S-SHELL-09).
//!
//! Original: `TaskInfo.Progress` polled by the task list timer. Ported from: `$TS` progress store. A worker owns a
//! [`Progress`] handle and calls `set` as often as it likes; only the latest value is kept (an atomic), so a fast
//! worker can never flood the frame loop. While any task runs the shell repaints every 100 ms (`sx_ui_kit::repaint::PROGRESS_PERIOD`); otherwise it does not.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The bit pattern of "no fraction known yet" (a NaN).
const INDETERMINATE: u32 = u32::MAX;

/// The shared cell of one task.
#[derive(Debug)]
struct Cell {
    id: u64,
    label: String,
    bits: AtomicU32,
    done: AtomicBool,
}

/// A worker's handle on its progress; clones share the same cell.
#[derive(Clone, Debug)]
pub struct Progress(Arc<Cell>);

impl Progress {
    /// Records the latest fraction, clamped to 0..=1; NaN means "unknown".
    pub fn set(&self, fraction: f32) {
        // NaN has no place on a bar
        let bits = if fraction.is_nan() {
            INDETERMINATE
        } else {
            fraction.clamp(0.0, 1.0).to_bits()
        };
        self.0.bits.store(bits, Ordering::Relaxed);
    }

    /// Marks the task finished; the shell removes it on its next frame.
    pub fn finish(&self) {
        self.0.done.store(true, Ordering::Relaxed);
    }
}

/// What the draw phase sees of one task.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressInfo {
    /// Its number.
    pub id: u64,
    /// The label text (already translated by the starter).
    pub label: String,
    /// The latest fraction, or `None` while unknown.
    pub fraction: Option<f32>,
}

/// All running tasks' progress.
#[derive(Debug, Default)]
pub struct ProgressTracker {
    next: AtomicU64,
    cells: Mutex<Vec<Progress>>,
}

impl ProgressTracker {
    /// Starts tracking a task and returns its handle.
    pub fn start(&self, label: &str) -> Progress {
        let progress = Progress(Arc::new(Cell {
            id: self.next.fetch_add(1, Ordering::Relaxed),
            label: label.to_owned(),
            bits: AtomicU32::new(INDETERMINATE),
            done: AtomicBool::new(false),
        }));
        self.cells
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(progress.clone());
        progress
    }

    /// Drops the finished tasks; true when any went.
    pub fn prune(&self) -> bool {
        let mut cells = self.cells.lock().unwrap_or_else(PoisonError::into_inner);
        let before = cells.len();
        cells.retain(|p| !p.0.done.load(Ordering::Relaxed));
        cells.len() != before
    }

    /// How many tasks run.
    pub fn active(&self) -> usize {
        self.cells
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|p| !p.0.done.load(Ordering::Relaxed))
            .count()
    }

    /// The running tasks with their latest values.
    pub fn snapshot(&self) -> Vec<ProgressInfo> {
        self.cells
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|p| !p.0.done.load(Ordering::Relaxed))
            .map(|p| {
                let bits = p.0.bits.load(Ordering::Relaxed);
                ProgressInfo {
                    id: p.0.id,
                    label: p.0.label.clone(),
                    // The "unknown" pattern shows as no fraction
                    fraction: (bits != INDETERMINATE).then(|| f32::from_bits(bits)),
                }
            })
            .collect()
    }
}
