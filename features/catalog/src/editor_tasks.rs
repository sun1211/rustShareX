//! The annotate round trip between the capture tasks and the editor (R6-04, F-ED-01, F-CAP-14).
//!
//! A task whose annotate step waits (`AwaitingUser(Editor)`) gets an editor session holding its picture; when the
//! session ends the picture goes back to the pipeline and a `tasks.answer` request tells the task to go on or stop.
//! Ported from: `$TS apps/desktop/src/main/editor-sessions.ts` (the task side).
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use sx_feature_editor::EditorHub;
use sx_feature_editor::hub::{SessionOutcome, SessionRequest};
use sx_feature_tasks::pipeline::Pipeline;
use sx_feature_tasks::{AwaitKind, TaskState, TasksState};
use sx_kernel::ReadView;

/// Connects the task queue to the editor hub.
pub struct EditorTasks {
    hub: EditorHub,
    pipeline: Arc<Pipeline>,
    // Tasks that already got a session, so polling again opens nothing twice
    opened: Mutex<HashSet<u64>>,
}

impl EditorTasks {
    /// A bridge between `pipeline`'s tasks and `hub`.
    pub fn new(hub: EditorHub, pipeline: Arc<Pipeline>) -> Self {
        Self {
            hub,
            pipeline,
            opened: Mutex::new(HashSet::new()),
        }
    }

    /// Opens a session for every task that waits for the editor and has none yet; returns how many it opened.
    pub fn open_waiting(&self, view: &ReadView) -> usize {
        // Without task state there is nothing waiting
        let Some(state) = view.get::<TasksState>() else {
            return 0;
        };
        let mut opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
        let mut count = 0;
        // Look at every task of the queue
        for record in &state.queue.records {
            // Only the editor question is ours
            if record.state != TaskState::AwaitingUser(AwaitKind::Editor) {
                continue;
            }
            // A task with a session already is skipped; `insert` is false then
            if !opened.insert(record.id.0) {
                continue;
            }
            // A task whose pixels are gone cannot be edited; the answer path ends it
            let image = self.pipeline.task_image(record.id).map(|i| (*i).clone());
            // A beautify step opens the same editor with the Background panel already showing
            let beautify = record
                .steps
                .as_ref()
                .and_then(|steps| steps.get(record.cursor))
                .is_some_and(|step| step.kind == "beautify");
            self.hub.open(SessionRequest {
                task: Some(record.id.0),
                image,
                path: None,
                beautify,
            });
            count += 1;
        }
        count
    }

    /// Takes the finished sessions: stores the edited pictures and returns the `tasks.answer` params to dispatch.
    pub fn answers(&self) -> Vec<Value> {
        let mut out = Vec::new();
        // Each finished session answers its task
        for answer in self.hub.drain_results() {
            // The task may ask for the editor again (retry), so forget it
            self.opened
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&answer.task);
            // The outcome decides the answer
            let decision = match answer.outcome {
                SessionOutcome::Finished(picture) => {
                    // The picture replaces the capture when the annotate step accepts
                    self.pipeline
                        .put_edited(sx_contracts::ids::TaskId(answer.task), picture);
                    "accept"
                }
                // Cancel or closing the window stops the task
                SessionOutcome::Cancelled => "cancel",
            };
            out.push(json!({ "task": answer.task, "decision": decision }));
        }
        out
    }
}
