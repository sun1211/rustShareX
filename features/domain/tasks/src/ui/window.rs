//! The pipeline dialogs as the shell's window contents: each reads the task that waits for its answer and reports it
//! through `tasks.answer`.
//!
//! Original: the modal forms the capture job shows. Ported from: `$TS` pipeline dialog host in
//! `apps/desktop/src/renderer`. The window opens while a task awaits the matching question and closes when it is
//! answered.

use super::events::{answer_intent, is_decision};
use super::logic::{QuickPreset, exists_view_of};
use super::model::{AfterCaptureView, FileExistsView, UploadConfirmView};
use super::render::{Draw, show_after_capture, show_file_exists, show_quick_task, show_upload_confirm};
use super::state::{AfterCaptureState, ConfirmState, FileExistsState};
use crate::model::{AwaitKind, TaskRecord};
use crate::queue::awaiting;
use crate::state::TasksState;
use serde_json::Value;
use sx_kernel::ReadView;
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};

/// The dialog of the task on screen, with its edits.
enum Open {
    Quick(Vec<QuickPreset>),
    After(AfterCaptureView, AfterCaptureState),
    Exists(FileExistsView, FileExistsState),
    Confirm(UploadConfirmView, ConfirmState),
}

/// The window content registered for one of the pipeline dialog kinds.
pub struct PipelineWindow {
    kind: ViewportKind,
    shown: Option<(u64, Open)>,
    answered: Option<u64>,
}

/// The windows of this module and the question each one shows (before upload and the effects choice have no
/// question in the queue yet).
const QUESTIONS: [(ViewportKind, AwaitKind); 4] = [
    (ViewportKind::QuickTaskMenu, AwaitKind::QuickTask),
    (ViewportKind::AfterCapture, AwaitKind::AfterCapture),
    (ViewportKind::FileExists, AwaitKind::FileExists),
    (ViewportKind::UploadConfirm, AwaitKind::Confirm),
];

/// The question a window of `kind` shows.
fn question_of(kind: ViewportKind) -> Option<AwaitKind> {
    // The table entry of the kind, when it has one
    QUESTIONS.iter().find(|(k, _)| *k == kind).map(|(_, q)| *q)
}

/// The first task waiting for the question of `kind`.
fn waiting(view: &ReadView, kind: ViewportKind) -> Option<TaskRecord> {
    let wanted = question_of(kind)?;
    let state = view.get::<TasksState>()?;
    state
        .queue
        .records
        .iter()
        .find(|r| awaiting(r) == Some(wanted))
        .cloned()
}

/// The `dialog` object of a task's payload.
fn dialog_of(record: &TaskRecord) -> Value {
    record.payload.get("dialog").cloned().unwrap_or(Value::Null)
}

/// Builds the dialog of `record` for a window of `kind`.
fn open_of(kind: ViewportKind, record: &TaskRecord) -> Option<Open> {
    let dialog = dialog_of(record);
    // One dialog per question; a kind without one builds nothing
    match question_of(kind)? {
        AwaitKind::QuickTask => Some(Open::Quick(
            serde_json::from_value(dialog.get("presets").cloned().unwrap_or(Value::Null)).unwrap_or_default(),
        )),
        AwaitKind::AfterCapture => Some(after_open(&dialog, record)),
        AwaitKind::FileExists => {
            let view = exists_view_of(record.question.as_deref().unwrap_or(&record.file_name));
            let state = FileExistsState::new(&view);
            Some(Open::Exists(view, state))
        }
        AwaitKind::Confirm => confirm_open(&dialog),
        // The editor and the save path have no dialog here
        AwaitKind::Editor | AwaitKind::SavePath => None,
    }
}

/// The after-capture dialog; a payload without data falls back to the task's file name and no tasks.
fn after_open(dialog: &Value, record: &TaskRecord) -> Open {
    let view = serde_json::from_value(dialog.clone()).unwrap_or_else(|_| AfterCaptureView {
        image: None,
        file_name: record.file_name.clone(),
        after_capture: "None".to_owned(),
        after_upload: "None".to_owned(),
        destinations: Vec::new(),
        current_destination: None,
    });
    let state = AfterCaptureState::new(&view);
    Open::After(view, state)
}

/// The confirmation dialog, when the payload says which.
fn confirm_open(dialog: &Value) -> Option<Open> {
    let view: UploadConfirmView = serde_json::from_value(dialog.clone()).ok()?;
    Some(Open::Confirm(view, ConfirmState::default()))
}

impl PipelineWindow {
    /// The content for the window of `kind`.
    pub fn new(kind: ViewportKind) -> Self {
        Self {
            kind,
            shown: None,
            answered: None,
        }
    }

    /// Keeps the dialog of `record` as the one shown, starting fresh edits for a different task.
    fn sync(&mut self, record: &TaskRecord) {
        let task = record.id.0;
        let fresh = self.shown.as_ref().is_none_or(|(id, _)| *id != task);
        // A new task starts a new dialog
        if fresh {
            self.shown = open_of(self.kind, record).map(|open| (task, open));
        }
    }
}

impl PipelineWindow {
    /// The answered task after this frame: `id` once an answer left, otherwise what it was.
    fn answered_after(&self, id: u64, answered: bool) -> Option<u64> {
        // An answer was sent this frame
        answered.then_some(id).or(self.answered)
    }
}

impl WindowContent for PipelineWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // Nothing waits: nothing to draw
        let Some(record) = waiting(cx.view, self.kind) else {
            return;
        };
        // A question already answered stays quiet until the store moves on
        if self.answered == Some(record.id.0) {
            return;
        }
        self.sync(&record);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let path = record.question.clone().unwrap_or_default();
        let answer = self
            .shown
            .as_mut()
            .and_then(|(_, open)| show_open(ui, &draw, open));
        // One answer, one request; a copy of the preview is a request, not an answer: the window stays open
        let decided = answer.as_ref().is_some_and(is_decision);
        let intent = answer.and_then(|a| answer_intent(record.id.0, &path, &a));
        self.answered = self.answered_after(record.id.0, decided);
        intent.into_iter().for_each(|i| cx.intents.push(i));
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(waiting(view, self.kind).is_some_and(|r| self.answered != Some(r.id.0)))
    }
}

/// Draws the dialog in `open`.
fn show_open(ui: &mut egui::Ui, draw: &Draw<'_>, open: &mut Open) -> Option<super::events::Answer> {
    match open {
        Open::Quick(presets) => show_quick_task(ui, draw, presets),
        Open::After(view, state) => show_after_capture(ui, draw, view, state),
        Open::Exists(view, state) => show_file_exists(ui, draw, view, state),
        Open::Confirm(view, state) => show_upload_confirm(ui, draw, view, state),
    }
}
