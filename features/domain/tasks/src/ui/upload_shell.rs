//! Connects the upload windows of `upload_windows` to the shell: the manual upload prompts (S-UPL-01..04), the
//! response window (S-DEST-05) and the drop window (S-SHELL-11).
//!
//! Original: `ClipboardUploadWindow`, `URLUploadWindow`, `ShortenURLWindow`, `TextUploadWindow`, `UploadResponseForm`,
//! `DropForm`. Ported from: `$TS apps/desktop/src/main/adapters/task-interaction.ts` (the prompts answer with a typed
//! result) and `packages/ui-dom/src/upload/*`. Each content only turns the answer into a command; the job that asked
//! starts again from `tasks.prompt_answer`.

use super::render::Draw;
use super::upload_windows::{
    ClipboardAnswer, ClipboardContent, DropEvent, ResponseAnswer, ResponseSource, ResponseUiState,
    ResponseView, TextAnswer, UrlAnswer, UrlPurpose, response_view_of, show_clipboard_upload, show_drop,
    show_response, show_text_upload, show_url_upload,
};
use crate::model::{TaskRecord, TaskState};
use crate::state::{ClipboardSnapshot, Prompt, TasksState};
use egui::Ui;
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};

/// The prompt that is open, if any.
fn open_prompt(view: &ReadView) -> Option<Prompt> {
    view.get::<TasksState>().and_then(|s| s.ui.prompt.clone())
}

/// The request that answers the open prompt.
fn answer_request(cancel: bool, value: Option<String>) -> Intent {
    Intent::Run(
        Request::new("tasks.prompt_answer", Origin::Ui).params(json!({ "cancel": cancel, "value": value })),
    )
}

/// The window's view of what the clipboard held.
fn content_of(snapshot: &ClipboardSnapshot) -> ClipboardContent {
    // One shape per kind of content
    match snapshot {
        ClipboardSnapshot::Image { width, height } => ClipboardContent::Image {
            width: *width,
            height: *height,
        },
        ClipboardSnapshot::Text(text) => ClipboardContent::Text(text.clone()),
        ClipboardSnapshot::Files(files) => ClipboardContent::Files(files.clone()),
        ClipboardSnapshot::Empty => ClipboardContent::Empty,
    }
}

/// The clipboard upload window (S-UPL-01).
#[derive(Default)]
pub struct ClipboardUploadWindow {
    dont_show: bool,
}

impl WindowContent for ClipboardUploadWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Only a clipboard prompt draws here
        let Some(Prompt::Clipboard(snapshot)) = open_prompt(cx.view) else {
            return;
        };
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let answer = show_clipboard_upload(ui, &draw, &content_of(&snapshot), false, &mut self.dont_show);
        // Upload starts the job, Cancel only closes
        if let Some(ClipboardAnswer { upload, .. }) = answer {
            cx.intents.push(answer_request(!upload, None));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(matches!(open_prompt(view), Some(Prompt::Clipboard(_))))
    }
}

/// The URL window: S-UPL-02 to upload, S-UPL-03 to shorten.
#[derive(Default)]
pub struct UrlUploadWindow {
    value: String,
}

impl WindowContent for UrlUploadWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Only a URL prompt draws here
        let Some(Prompt::Url { shorten }) = open_prompt(cx.view) else {
            return;
        };
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // Shortening and uploading ask with different words
        let purpose = if shorten {
            UrlPurpose::Shorten
        } else {
            UrlPurpose::Upload
        };
        // A submitted URL starts the job, a cancel only closes; the field starts empty the next time
        let intent = match show_url_upload(ui, &draw, purpose, &mut self.value) {
            Some(UrlAnswer::Submit(url)) => Some(answer_request(false, Some(url))),
            Some(UrlAnswer::Cancel) => Some(answer_request(true, None)),
            None => None,
        };
        // The window is done with the typed value once it answered
        intent.into_iter().for_each(|intent| {
            self.value.clear();
            cx.intents.push(intent);
        });
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(matches!(open_prompt(view), Some(Prompt::Url { .. })))
    }
}

/// The text upload window (S-UPL-04).
#[derive(Default)]
pub struct TextUploadWindow {
    text: String,
}

impl WindowContent for TextUploadWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Only a text prompt draws here
        if !matches!(open_prompt(cx.view), Some(Prompt::Text)) {
            return;
        }
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // Submit starts the upload with the typed text; the area starts empty the next time
        let intent = match show_text_upload(ui, &draw, &mut self.text) {
            Some(TextAnswer::Submit(text)) => Some(answer_request(false, Some(text))),
            Some(TextAnswer::Cancel) => Some(answer_request(true, None)),
            None => None,
        };
        intent.into_iter().for_each(|intent| {
            self.text.clear();
            cx.intents.push(intent);
        });
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(matches!(open_prompt(view), Some(Prompt::Text)))
    }
}

/// What a finished task recorded, as the response window's source.
fn source_of(record: &TaskRecord) -> ResponseSource {
    let mut errors = Vec::new();
    // A failed task's status text is its first error; the later errors follow
    if matches!(record.state, TaskState::Failed(_)) && !record.status_text.is_empty() {
        errors.push(record.status_text.clone());
    }
    errors.extend(record.errors.iter().cloned());
    ResponseSource {
        shortened_url: record.result.shortened_url.clone(),
        url: record.result.url.clone(),
        thumbnail_url: record.result.thumbnail_url.clone(),
        deletion_url: record.result.deletion_url.clone(),
        errors,
        response_text: record.result.response.clone(),
        ..ResponseSource::default()
    }
}

/// The response window (S-DEST-05): what the destination answered for one task.
#[derive(Default)]
pub struct ResponseWindow {
    shown: Option<(u64, ResponseView, ResponseUiState)>,
}

/// The task whose response is to show.
fn response_task(view: &ReadView) -> Option<u64> {
    view.get::<TasksState>().and_then(|s| s.ui.response_task)
}

/// The request that runs `action` on the task.
fn task_action(task: u64, action: &'static str) -> Intent {
    Intent::Run(Request::new("tasks.action", Origin::Ui).params(json!({ "action": action, "ids": [task] })))
}

/// The intent an answer of the response window stands for.
fn response_intent(task: u64, answer: ResponseAnswer) -> Intent {
    // Copy goes to the clipboard, the opens go through the task's actions
    match answer {
        ResponseAnswer::Copy(text) => Intent::CopyText(text),
        ResponseAnswer::OpenUrl => task_action(task, "open-url"),
        // The response URL is the task's URL in this build; no separate action exists
        ResponseAnswer::OpenResponseUrl => task_action(task, "open-url"),
    }
}

/// The view and state of the response window for `task`, or nothing when the task is gone.
fn fresh_response(view: &ReadView, task: u64) -> Option<(u64, ResponseView, ResponseUiState)> {
    let record = view
        .get::<TasksState>()
        .and_then(|s| s.queue.get(sx_contracts::ids::TaskId(task)).cloned())?;
    let view = response_view_of(&source_of(&record));
    let state = ResponseUiState::new(&view);
    Some((task, view, state))
}

impl WindowContent for ResponseWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Nothing asked for: nothing to draw
        let Some(task) = response_task(cx.view) else {
            return;
        };
        // A different task starts a fresh view
        if self.shown.as_ref().is_none_or(|(t, ..)| *t != task) {
            self.shown = fresh_response(cx.view, task);
        }
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The view was just made above; this only guards the type
        let Some((_, view, state)) = self.shown.as_mut() else {
            // Nothing to draw
            return;
        };
        // Each answer of the window becomes one request
        for answer in show_response(ui, &draw, view, state) {
            cx.intents.push(response_intent(task, answer));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(response_task(view).is_some())
    }
}

/// The drop window (S-SHELL-11): files dropped on it upload.
pub struct DropWindow {
    idle: u8,
    hovering: u8,
}

impl Default for DropWindow {
    fn default() -> Self {
        // The original's `DropWindow` opacity settings: faint while idle, nearly opaque under a drag
        Self {
            idle: 128,
            hovering: 255,
        }
    }
}

impl WindowContent for DropWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // Each dropped file is a `DragDropUpload` job; Esc closes the window
        match show_drop(ui, &draw, self.idle, self.hovering) {
            Some(DropEvent::Dropped(data)) => {
                // Every dropped file starts its own upload
                for file in data.files {
                    cx.intents.push(Intent::Run(
                        Request::new("jobs.run", Origin::Ui)
                            .params(json!({ "job": "DragDropUpload", "file": file })),
                    ));
                }
            }
            Some(DropEvent::Close) => cx.intents.push(Intent::CloseViewport(ViewportKind::Drop)),
            None => {}
        }
    }
}
