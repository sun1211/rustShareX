//! Per-document undo: snapshots of the slices a command touched, coalescing and caps (architect §9.3 step 9).
//!
//! Original: ShareX `ImageHistory` (50 steps, canvas snapshots only for the newest few). Ported from:
//! `$TS packages/core/src/editor/history` (coalescing of drags and typing).

use crate::store::{Entry, ReadView};
use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::ids::DocumentId;

/// Limits and coalescing of a document's history.
#[derive(Clone, Debug)]
pub struct UndoConfig {
    /// Most steps kept; the oldest are dropped first.
    pub max_steps: usize,
    /// Most steps that touched a heavy slice (a canvas snapshot) kept.
    pub max_heavy: usize,
    /// Commands with the same coalesce key closer together than this merge into one step.
    pub coalesce: Duration,
    heavy: HashSet<TypeId>,
}

impl Default for UndoConfig {
    /// The editor's limits: 50 steps, 5 canvas snapshots.
    fn default() -> Self {
        Self {
            max_steps: 50,
            max_heavy: 5,
            coalesce: Duration::from_millis(500),
            heavy: HashSet::new(),
        }
    }
}

impl UndoConfig {
    /// A config keeping at most `max_steps` steps and `max_heavy` heavy ones.
    #[must_use]
    pub fn limits(max_steps: usize, max_heavy: usize) -> Self {
        Self {
            max_steps,
            max_heavy,
            ..Self::default()
        }
    }

    /// Marks per-document slice `T` as heavy: a step that touched it counts against `max_heavy`.
    #[must_use]
    pub fn heavy<T: 'static>(mut self) -> Self {
        self.heavy.insert(TypeId::of::<T>());
        self
    }
}

/// How deep a document's stacks are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UndoState {
    /// Steps that can be undone.
    pub undo: usize,
    /// Steps that can be redone.
    pub redo: usize,
}

type Touched = Vec<(TypeId, Option<Entry>)>;

#[derive(Clone)]
pub(crate) struct Step {
    before: Touched,
    after: Touched,
    key: Option<&'static str>,
    at: Duration,
    heavy: bool,
}

#[derive(Default)]
struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

/// The histories of all open documents.
pub struct UndoManager {
    config: UndoConfig,
    docs: HashMap<DocumentId, History>,
}

fn same(a: &Option<Entry>, b: &Option<Entry>) -> bool {
    match (a, b) {
        // Slices are replaced on write, so pointer equality means "untouched".
        (Some(x), Some(y)) => Arc::ptr_eq(&x.value, &y.value),
        (None, None) => true,
        _ => false,
    }
}

impl UndoManager {
    /// A manager with `config`.
    pub fn new(config: UndoConfig) -> Self {
        Self {
            config,
            docs: HashMap::new(),
        }
    }

    /// The depth of `doc`'s stacks.
    pub fn state(&self, doc: DocumentId) -> UndoState {
        self.docs
            .get(&doc)
            .map_or_else(UndoState::default, |h| UndoState {
                undo: h.undo.len(),
                redo: h.redo.len(),
            })
    }

    /// Forgets the history of documents that no longer exist.
    pub fn prune(&mut self, view: &ReadView) {
        self.docs.retain(|id, _| view.doc(*id).is_some());
    }

    /// Records what an undoable command changed in `doc` by comparing the two views. Returns false when it
    /// changed nothing (no step, redo untouched).
    pub fn record(
        &mut self,
        doc: DocumentId,
        before: &ReadView,
        after: &ReadView,
        key: Option<&'static str>,
        now: Duration,
    ) -> bool {
        // A document created by this very command has no "before"; nothing to undo to.
        let (Some(old), Some(new)) = (before.doc_entries(doc), after.doc_entries(doc)) else {
            return false;
        };
        let mut types: Vec<TypeId> = old.keys().chain(new.keys()).copied().collect();
        types.sort();
        types.dedup();
        let mut step = Step {
            before: Vec::new(),
            after: Vec::new(),
            key,
            at: now,
            heavy: false,
        };
        // Keep only the slices whose value was replaced, added or removed.
        for ty in types {
            let (b, a) = (old.get(&ty).cloned(), new.get(&ty).cloned());
            // Only a changed document has history to extend.
            if !same(&b, &a) {
                step.heavy |= self.config.heavy.contains(&ty);
                step.before.push((ty, b));
                step.after.push((ty, a));
            }
        }
        // No change, no step: the redo stack stays valid.
        if step.before.is_empty() {
            return false;
        }
        let history = self.docs.entry(doc).or_default();
        // Any new change makes the redo branch unreachable.
        history.redo.clear();
        // Merge when the keys match and the commands are close in time.
        let merge = match history.undo.last() {
            Some(top) => {
                key.is_some() && top.key == key && now.saturating_sub(top.at) <= self.config.coalesce
            }
            None => false,
        };
        // Coalesce: the merged step undoes to the first "before" and redoes to the latest "after".
        if merge && let Some(top) = history.undo.last_mut() {
            // Keep the earliest before value of each slice.
            for (ty, b) in step.before {
                // A slice first touched by the later command keeps its own before value.
                if !top.before.iter().any(|(t, _)| *t == ty) {
                    top.before.push((ty, b));
                }
            }
            // Take the latest after value of each slice.
            for (ty, a) in step.after {
                // Update a slice already in the step, or add it.
                match top.after.iter_mut().find(|(t, _)| *t == ty) {
                    Some(slot) => slot.1 = a,
                    None => top.after.push((ty, a)),
                }
            }
            top.heavy |= step.heavy;
            top.at = now;
            // Merged: no new step.
            return true;
        }
        history.undo.push(step);
        Self::enforce_caps(history, &self.config);
        true
    }

    fn enforce_caps(history: &mut History, config: &UndoConfig) {
        // Too many steps: drop the oldest.
        if history.undo.len() > config.max_steps {
            let excess = history.undo.len() - config.max_steps;
            history.undo.drain(..excess);
        }
        let heavy = history.undo.iter().filter(|s| s.heavy).count();
        // Too many canvas snapshots: undo cannot skip a step, so drop everything up to the last excess one.
        if heavy > config.max_heavy {
            let mut to_drop = heavy - config.max_heavy;
            let mut cut = 0;
            // Walk oldest first.
            for (i, step) in history.undo.iter().enumerate() {
                // Count heavy steps from the oldest until the excess is covered.
                if step.heavy {
                    to_drop -= 1;
                    // Stop after dropping the last excess heavy step.
                    if to_drop == 0 {
                        cut = i + 1;
                        break;
                    }
                }
            }
            history.undo.drain(..cut);
        }
    }

    /// Pops the step to undo; the caller restores `before`, then calls [`UndoManager::push_redo`].
    pub(crate) fn take_undo(&mut self, doc: DocumentId) -> Option<Step> {
        self.docs.get_mut(&doc)?.undo.pop()
    }

    /// Pops the step to redo; the caller restores `after`, then calls [`UndoManager::push_undo`].
    pub(crate) fn take_redo(&mut self, doc: DocumentId) -> Option<Step> {
        self.docs.get_mut(&doc)?.redo.pop()
    }

    /// Keeps an undone step so it can be redone.
    pub(crate) fn push_redo(&mut self, doc: DocumentId, step: Step) {
        self.docs.entry(doc).or_default().redo.push(step);
    }

    /// Keeps a redone step so it can be undone again (no cap check: it was inside the caps before).
    pub(crate) fn push_undo(&mut self, doc: DocumentId, step: Step) {
        self.docs.entry(doc).or_default().undo.push(step);
    }
}

impl Step {
    /// The entries to put back when undoing.
    pub(crate) fn undo_entries(&self) -> &Touched {
        &self.before
    }

    /// The entries to put back when redoing.
    pub(crate) fn redo_entries(&self) -> &Touched {
        &self.after
    }
}
