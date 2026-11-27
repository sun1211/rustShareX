//! Undo / redo (Original: `EditorHistory` + `EditorMemento`).
//!
//! A memento is the state BEFORE an operation. At most 50 mementos are kept and at most 5 of them may carry an image;
//! the oldest are dropped first so undo never skips an operation whose state was discarded.

/// Most mementos kept (EditorHistory.cs:45).
pub const MAX_MEMENTOS: usize = 50;
/// Most mementos that may carry an image (EditorHistory.cs:50).
pub const MAX_CANVAS_MEMENTOS: usize = 5;

/// One saved state.
#[derive(Debug, Clone, PartialEq)]
pub struct Memento<T> {
    /// The saved editor state.
    pub state: T,
    /// True for canvas (image) mementos.
    pub has_image: bool,
}

/// What the history needs from the editor to take and apply mementos.
pub trait HistoryHost<T> {
    /// Current annotations, optionally leaving one out (the one being added).
    fn snapshot_annotations(&self, exclude: Option<&str>) -> Memento<T>;
    /// Current annotations and base image.
    fn snapshot_canvas(&self) -> Memento<T>;
    /// Applies a memento to the editor.
    fn restore(&mut self, memento: &Memento<T>);
}

/// Undo and redo stacks.
#[derive(Debug, Clone)]
pub struct EditorHistory<T> {
    /// Mementos waiting for undo, oldest first.
    undo_stack: Vec<Memento<T>>,
    /// Mementos waiting for redo.
    redo_stack: Vec<Memento<T>>,
}

impl<T> Default for EditorHistory<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> EditorHistory<T> {
    /// Empty history.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// True when undo has something to restore.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// True when redo has something to restore.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Number of mementos waiting for undo.
    #[must_use]
    pub fn undo_count(&self) -> usize {
        self.undo_stack.len()
    }

    /// Number of mementos waiting for redo.
    #[must_use]
    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    /// Original: AddMemento: push, trim to the limits and forget the redo stack.
    fn add(&mut self, memento: Memento<T>) {
        self.undo_stack.push(memento);
        self.trim();
        self.redo_stack.clear();
    }

    /// Original: TrimUndoHistory: keep the newest run that fits both limits.
    fn trim(&mut self) {
        let mut keep = 0_usize;
        let mut canvas_count = 0_usize;
        // Walk from the newest memento while both limits hold
        for memento in self.undo_stack.iter().rev() {
            // The count limit ends the run
            if keep >= MAX_MEMENTOS {
                break;
            }
            // An image memento counts against the canvas limit
            if memento.has_image {
                canvas_count += 1;
                // The sixth image memento (from the newest) ends the run
                if canvas_count > MAX_CANVAS_MEMENTOS {
                    break;
                }
            }
            keep += 1;
        }
        // Drop everything older than the kept run
        let drop = self.undo_stack.len().saturating_sub(keep);
        self.undo_stack.drain(..drop);
    }

    /// Original: CreateCanvasMemento: before a destructive image operation.
    pub fn create_canvas_memento(&mut self, host: &impl HistoryHost<T>) {
        self.add(host.snapshot_canvas());
    }

    /// Original: CreateAnnotationsMemento: before an annotation change.
    pub fn create_annotations_memento(&mut self, host: &impl HistoryHost<T>, exclude: Option<&str>) {
        self.add(host.snapshot_annotations(exclude));
    }

    /// Restores the newest undo memento; the current state moves to the redo stack.
    pub fn undo(&mut self, host: &mut impl HistoryHost<T>) {
        Self::restore_from(&mut self.undo_stack, &mut self.redo_stack, host);
    }

    /// Restores the newest redo memento; the current state moves to the undo stack.
    pub fn redo(&mut self, host: &mut impl HistoryHost<T>) {
        Self::restore_from(&mut self.redo_stack, &mut self.undo_stack, host);
    }

    /// Original: RestoreMemento: the current state goes to the other stack in the kind of the popped memento.
    fn restore_from(
        source: &mut Vec<Memento<T>>,
        destination: &mut Vec<Memento<T>>,
        host: &mut impl HistoryHost<T>,
    ) {
        // Nothing to restore
        let Some(memento) = source.pop() else {
            return;
        };
        // Image mementos pair with a canvas snapshot, the others with an annotation snapshot
        destination.push(if memento.has_image {
            host.snapshot_canvas()
        } else {
            host.snapshot_annotations(None)
        });
        host.restore(&memento);
    }

    /// Forgets undo and redo.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
