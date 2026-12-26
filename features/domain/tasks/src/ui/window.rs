//! The pipeline dialogs as the shell's window contents: each reads the task that waits for its answer and reports it
//! through `tasks.answer`.
//!
//! Original: the modal forms the capture job shows. Ported from: `$TS` pipeline dialog host in
//! `apps/desktop/src/renderer`. The window opens while a task awaits the matching question and closes when it is
//! answered.

use super::events::{Answer, answer_intent, dont_show_intent, is_decision, skip_upload_intent};
use super::logic::{QuickPreset, exists_view_of};
use super::model::{
    AfterCaptureView, BeforeUploadView, EffectsView, FileExistsView, UploadConfirmKind, UploadConfirmView,
};
use super::render::{
    Draw, show_after_capture, show_before_upload, show_effects_choice, show_file_exists, show_quick_task,
    show_upload_confirm,
};
use super::state::{AfterCaptureState, BeforeUploadState, ConfirmState, EffectsState, FileExistsState};
use super::upload_shell::send_title;
use crate::model::{AwaitKind, TaskRecord};
use crate::queue::awaiting;
use crate::state::TasksState;
use serde_json::Value;
use sx_kernel::ReadView;
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx, is_close_requested};

/// The dialog of the task on screen, with its edits.
enum Open {
    Quick(Vec<QuickPreset>),
    After(AfterCaptureView, AfterCaptureState),
    Before(BeforeUploadView, BeforeUploadState),
    Effects(EffectsView, EffectsState),
    Exists(FileExistsView, FileExistsState),
    Confirm(UploadConfirmView, ConfirmState),
}

/// The window content registered for one of the pipeline dialog kinds.
pub struct PipelineWindow {
    kind: ViewportKind,
    shown: Option<(u64, Open)>,
    answered: Option<u64>,
}

/// The windows of this module and the question each one shows.
const QUESTIONS: [(ViewportKind, AwaitKind); 6] = [
    (ViewportKind::QuickTaskMenu, AwaitKind::QuickTask),
    (ViewportKind::AfterCapture, AwaitKind::AfterCapture),
    (ViewportKind::BeforeUpload, AwaitKind::BeforeUpload),
    (ViewportKind::ImageEffectsChoice, AwaitKind::EffectsChoice),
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
        AwaitKind::BeforeUpload => Some(before_open(&dialog, record)),
        AwaitKind::EffectsChoice => Some(effects_open(&dialog)),
        AwaitKind::FileExists => {
            let view = exists_view_of(record.question.as_deref().unwrap_or(&record.file_name));
            let state = FileExistsState::new(&view);
            Some(Open::Exists(view, state))
        }
        AwaitKind::Confirm => confirm_open(&dialog),
        // The editor has its own window and the save path the system's dialog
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

/// The before-upload dialog; a payload without data falls back to the task's file name and no destinations.
fn before_open(dialog: &Value, record: &TaskRecord) -> Open {
    let view = serde_json::from_value(dialog.clone()).unwrap_or_else(|_| BeforeUploadView {
        file_name: record.file_name.clone(),
        destinations: Vec::new(),
        current: None,
        image: None,
    });
    let state = BeforeUploadState::new(&view);
    Open::Before(view, state)
}

/// The effects dialog; a payload without presets lists none (the window says so) and starts on the first.
fn effects_open(dialog: &Value) -> Open {
    let view = serde_json::from_value(dialog.clone()).unwrap_or(EffectsView {
        presets: Vec::new(),
        selected: 0,
    });
    let state = EffectsState::new(&view);
    Open::Effects(view, state)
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
    /// The request `answer` stands for; the before-upload window's Cancel skips the upload instead of stopping the task, and
    /// the effects window's Cancel keeps the preset it opened on (`$TS` `chooseImageEffects`: closing keeps the selection).
    fn intent_of(&self, task: u64, path: &str, answer: &Answer) -> Option<sx_shell::intents::Intent> {
        match (&self.shown, answer) {
            (Some((_, Open::Before(..))), Answer::Cancel) => Some(skip_upload_intent(task)),
            (Some((_, Open::Effects(view, _))), Answer::Cancel) => {
                answer_intent(task, path, &Answer::Effects(view.selected))
            }
            _ => answer_intent(task, path, answer),
        }
    }

    /// The request that saves "Don't show this message again" for `answer` of the confirmation on screen.
    fn dont_show_of(&self, answer: Option<&Answer>) -> Option<sx_shell::intents::Intent> {
        // Only a confirmation has the box
        let (_, Open::Confirm(view, _)) = self.shown.as_ref()? else {
            return None;
        };
        dont_show_intent(view.kind, answer?)
    }

    /// The answered task after this frame: `id` once an answer left, otherwise what it was.
    fn answered_after(&self, id: u64, answered: bool) -> Option<u64> {
        // An answer was sent this frame
        answered.then_some(id).or(self.answered)
    }
}

impl WindowContent for PipelineWindow {
    /// The after-capture window's preview picture is forgotten (the cache and egui drop its bytes and texture); the other
    /// questions of this module show no picture.
    fn on_release(&mut self, ctx: &egui::Context) {
        // Only the after-capture window owns a picture in the cache
        if self.kind == ViewportKind::AfterCapture {
            sx_ui_kit::thumb::forget_owner(ctx, "after-capture");
        }
    }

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
        // The title bar names the window the dialog is in (the other dialogs keep the kind's own title)
        if let Some(key) = self.shown.as_ref().and_then(|(_, open)| title_key_of(open)) {
            send_title(ui.ctx(), cx.i18n.tr(key));
        }
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let path = record.question.clone().unwrap_or_default();
        let answer = self
            .shown
            .as_mut()
            .and_then(|(_, open)| show_open(ui, &draw, open))
            // The OS close button is Cancel
            .or_else(|| is_close_requested(ui).then_some(Answer::Cancel));
        // One answer, one request; a copy of the preview is a request, not an answer: the window stays open
        let decided = answer.as_ref().is_some_and(is_decision);
        // A ticked "Don't show this message again" saves its setting beside the answer
        let saved = self.dont_show_of(answer.as_ref());
        let intent = answer.and_then(|a| self.intent_of(record.id.0, &path, &a));
        self.answered = self.answered_after(record.id.0, decided);
        saved.into_iter().chain(intent).for_each(|i| cx.intents.push(i));
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(waiting(view, self.kind).is_some_and(|r| self.answered != Some(r.id.0)))
    }
}

/// The key of the title of the window that shows `open`, `None` for the dialogs that keep the kind's own title.
fn title_key_of(open: &Open) -> Option<&'static str> {
    match open {
        Open::Before(..) => Some("pipe.before.title"),
        Open::Effects(..) => Some("pipe.effects.title"),
        // The two confirmations have a title each (S-PIPE-05, S-PIPE-06)
        Open::Confirm(view, _) => Some(match view.kind {
            UploadConfirmKind::LargeFile => "pipe.confirm.large.title",
            UploadConfirmKind::MultiUpload => "pipe.confirm.multi.title",
        }),
        Open::Quick(_) | Open::After(..) | Open::Exists(..) => None,
    }
}

/// Draws the dialog in `open`.
fn show_open(ui: &mut egui::Ui, draw: &Draw<'_>, open: &mut Open) -> Option<super::events::Answer> {
    match open {
        Open::Quick(presets) => show_quick_task(ui, draw, presets),
        Open::After(view, state) => show_after_capture(ui, draw, view, state),
        Open::Before(view, state) => show_before_upload(ui, draw, view, state),
        Open::Effects(view, state) => show_effects_choice(ui, draw, view, state),
        Open::Exists(view, state) => show_file_exists(ui, draw, view, state),
        Open::Confirm(view, state) => show_upload_confirm(ui, draw, view, state),
    }
}
