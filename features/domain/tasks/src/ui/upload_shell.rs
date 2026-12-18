//! Connects the upload windows of `upload_windows` to the shell: the manual upload prompts (S-UPL-01..04), the
//! response window (S-DEST-05) and the drop window (S-SHELL-11).
//!
//! Original: `ClipboardUploadWindow`, `URLUploadWindow`, `ShortenURLWindow`, `TextUploadWindow`, `UploadResponseForm`,
//! `DropForm`. Ported from: `$TS apps/desktop/src/main/adapters/task-interaction.ts` (the prompts answer with a typed
//! result) and `packages/ui-dom/src/upload/*`. Each content only turns the answer into a command; the job that asked
//! starts again from `tasks.prompt_answer`.

use super::render::Draw;
use super::upload_windows::{
    CLIPBOARD_PICTURE_URI, ClipboardAnswer, ClipboardContent, DropEvent, ResponseAnswer, ResponseSource,
    ResponseUiState, ResponseView, TextAnswer, UrlAnswer, UrlPurpose, response_view_of,
    show_clipboard_upload, show_drop, show_response, show_text_upload, show_url_upload,
};
use crate::drop_window::{DropRect, DropWindowSettings, drop_opacity_bytes, drop_window_bounds};
use crate::model::{TaskRecord, TaskState};
use crate::state::{ClipboardSnapshot, Prompt, TasksState};
use egui::{Ui, ViewportCommand};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx, is_close_requested};

/// The prompt that is open, if any.
fn open_prompt(view: &ReadView) -> Option<Prompt> {
    view.get::<TasksState>().and_then(|s| s.ui.prompt.clone())
}

/// Which opening the open prompt is (see `UploadUi::prompt_seq`).
fn open_prompt_seq(view: &ReadView) -> u64 {
    view.get::<TasksState>().map_or(0, |s| s.ui.prompt_seq)
}

/// What the open text prompt starts with: the clipboard text.
fn open_prompt_text(view: &ReadView) -> String {
    view.get::<TasksState>()
        .map(|s| s.ui.prompt_text.clone())
        .unwrap_or_default()
}

/// Whether the open clipboard prompt offers "Don't show this window again".
fn is_box_offered(view: &ReadView) -> bool {
    view.get::<TasksState>()
        .is_some_and(|s| s.ui.prompt_offer_dont_show)
}

/// The request that answers the open prompt.
fn answer_request(cancel: bool, value: Option<String>) -> Intent {
    Intent::Run(
        Request::new("tasks.prompt_answer", Origin::Ui).params(json!({ "cancel": cancel, "value": value })),
    )
}

/// The request that answers the clipboard prompt: Upload or Cancel, with the state of the box.
fn clipboard_answer_request(answer: &ClipboardAnswer) -> Intent {
    Intent::Run(Request::new("tasks.prompt_answer", Origin::Ui).params(json!({
        "cancel": !answer.upload,
        "dontShowAgain": answer.dont_show_again,
    })))
}

/// Sends the window title only when the OS window does not show it yet: every viewport command asks egui for another
/// frame, so a title sent on every frame would keep the window from ever going idle.
pub(super) fn send_title(ctx: &egui::Context, title: String) {
    // The title the OS window had when this pass began (also right after a window was reopened)
    let shown = ctx.input(|i| i.viewport().title.clone());
    // A window that already shows the title needs no command
    if shown.as_deref() == Some(title.as_str()) {
        return;
    }
    ctx.send_viewport_cmd(ViewportCommand::Title(title));
}

/// The window's view of what the clipboard held.
fn content_of(snapshot: &ClipboardSnapshot) -> ClipboardContent {
    // One shape per kind of content
    match snapshot {
        ClipboardSnapshot::Image { width, height, .. } => ClipboardContent::Image {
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
    // The opening of the prompt whose picture is loaded under `CLIPBOARD_PICTURE_URI`
    picture_for: Option<u64>,
}

impl ClipboardUploadWindow {
    /// Hands the clipboard picture to egui's image loaders on the first frame of each opening of the prompt.
    fn load_picture(&mut self, ctx: &egui::Context, opening: u64, snapshot: &ClipboardSnapshot) {
        // Later frames of the same opening keep the picture that is loaded
        if self.picture_for == Some(opening) {
            return;
        }
        self.picture_for = Some(opening);
        // Only a picture has bytes to hand over
        let ClipboardSnapshot::Image { png, .. } = snapshot else {
            return;
        };
        // Every opening uses the same name, so the previous picture's decoded copy goes before the new bytes
        ctx.forget_image(CLIPBOARD_PICTURE_URI);
        ctx.include_bytes(CLIPBOARD_PICTURE_URI, Arc::clone(png));
    }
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
        send_title(ui.ctx(), cx.i18n.tr("upl.clipboard.title"));
        self.load_picture(ui.ctx(), open_prompt_seq(cx.view), &snapshot);
        // Only the Upload menu's variant offers the box
        let offer_box = is_box_offered(cx.view);
        let answer = show_clipboard_upload(ui, &draw, &content_of(&snapshot), offer_box, &mut self.dont_show)
            // The OS close button is Cancel, with the box as it stands
            .or(is_close_requested(ui).then_some(ClipboardAnswer {
                upload: false,
                dont_show_again: self.dont_show,
            }));
        // Upload starts the job, Cancel only closes; both carry the box, which starts unticked the next time
        let intent = answer.map(|answer| clipboard_answer_request(&answer));
        intent.into_iter().for_each(|intent| {
            self.dont_show = false;
            // The prompt is answered and the window closes: the picture's bytes and its decoded copy go with it
            ui.ctx().forget_image(CLIPBOARD_PICTURE_URI);
            cx.intents.push(intent);
        });
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(matches!(open_prompt(view), Some(Prompt::Clipboard(_))))
    }
}

/// The i18n key of the URL window's title: it is titled by what it does.
fn get_url_title_key(purpose: UrlPurpose) -> &'static str {
    match purpose {
        UrlPurpose::Upload => "upl.url.upload.title",
        UrlPurpose::Shorten => "upl.url.shorten.title",
    }
}

/// The URL window: S-UPL-02 to upload, S-UPL-03 to shorten.
#[derive(Default)]
pub struct UrlUploadWindow {
    value: String,
    // The opening of the prompt the field took its prefill from: what the user types afterwards is never overwritten,
    // but a new prompt, even one that replaces the open window's, starts from its own prefill
    seeded_for: Option<u64>,
}

impl UrlUploadWindow {
    /// Puts the prompt's prefill (the clipboard URL) into the field on the first frame of each opening of the prompt.
    fn seed(&mut self, opening: u64, initial: String) {
        // Later frames of the same opening keep what the user typed
        if self.seeded_for != Some(opening) {
            self.value = initial;
            self.seeded_for = Some(opening);
        }
    }

    /// Forgets the typed value once the window answered.
    fn reset(&mut self) {
        self.value.clear();
        self.seeded_for = None;
    }
}

impl WindowContent for UrlUploadWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Only a URL prompt draws here
        let Some(Prompt::Url { shorten, initial }) = open_prompt(cx.view) else {
            return;
        };
        self.seed(open_prompt_seq(cx.view), initial);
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
        send_title(ui.ctx(), cx.i18n.tr(get_url_title_key(purpose)));
        // A submitted URL starts the job, a cancel only closes; the field starts empty the next time
        let answer = show_url_upload(ui, &draw, purpose, &mut self.value)
            // The OS close button is Cancel
            .or_else(|| is_close_requested(ui).then_some(UrlAnswer::Cancel));
        // One request per answer
        let intent = match answer {
            Some(UrlAnswer::Submit(url)) => Some(answer_request(false, Some(url))),
            Some(UrlAnswer::Cancel) => Some(answer_request(true, None)),
            None => None,
        };
        // The window is done with the typed value once it answered
        intent.into_iter().for_each(|intent| {
            self.reset();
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
    // The opening of the prompt the area took its prefill from (same rule as `UrlUploadWindow`)
    seeded_for: Option<u64>,
}

impl TextUploadWindow {
    /// Puts the prompt's prefill (the clipboard text) into the area on the first frame of each opening of the prompt.
    fn seed(&mut self, opening: u64, initial: String) {
        // Later frames of the same opening keep what the user typed
        if self.seeded_for != Some(opening) {
            self.text = initial;
            self.seeded_for = Some(opening);
        }
    }
}

impl WindowContent for TextUploadWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Only a text prompt draws here
        if !matches!(open_prompt(cx.view), Some(Prompt::Text)) {
            return;
        }
        self.seed(open_prompt_seq(cx.view), open_prompt_text(cx.view));
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        send_title(ui.ctx(), cx.i18n.tr("upl.text.title"));
        // Submit starts the upload with the typed text; the next opening starts from its own prefill
        let answer = show_text_upload(ui, &draw, &mut self.text)
            // The OS close button is Cancel
            .or_else(|| is_close_requested(ui).then_some(TextAnswer::Cancel));
        // One request per answer
        let intent = match answer {
            Some(TextAnswer::Submit(text)) => Some(answer_request(false, Some(text))),
            Some(TextAnswer::Cancel) => Some(answer_request(true, None)),
            None => None,
        };
        intent.into_iter().for_each(|intent| {
            self.text.clear();
            self.seeded_for = None;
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
        // The status line, the address and the headers of the destination's last response (`$TS` `responseView`)
        status: record.result.response_status,
        response_url: record.result.response_url.clone(),
        headers: record.result.response_headers.clone(),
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
        // The URL the destination answered from is the task's own `open-response-url` action, not its result URL
        ResponseAnswer::OpenResponseUrl => task_action(task, "open-response-url"),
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
        // The OS close button takes the ask for the window back, so the shell closes it and does not open it again
        if is_close_requested(ui) {
            cx.intents.push(Intent::Run(
                Request::new("tasks.show_response", Origin::Ui).params(json!({ "task": null })),
            ));
        }
        // A different task starts a fresh view
        if self.shown.as_ref().is_none_or(|(t, ..)| *t != task) {
            self.shown = fresh_response(cx.view, task);
        }
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The window carries the design's title (S-DEST-05), not its kind id
        send_title(ui.ctx(), cx.i18n.tr("resp.title"));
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

/// Where the primary display's work area is, in points; `None` when no display is known.
pub type WorkAreaSource = Arc<dyn Fn() -> Option<DropRect> + Send + Sync>;

/// The drop window (S-SHELL-11): files dropped on it upload.
#[derive(Default)]
pub struct DropWindow {
    /// The work area the window is placed in; without one the window stays where the shell opened it.
    work_area: Option<WorkAreaSource>,
    /// What the OS window was last asked for: the settings and the work area they were measured in.
    placed: Option<(DropWindowSettings, DropRect)>,
    /// The pass the window last drew in; passes of one OS window only count up, so a smaller one is a new OS window.
    last_pass: Option<u64>,
}

impl DropWindow {
    /// A drop window placed in the work area `source` reports.
    pub fn with_work_area(source: WorkAreaSource) -> Self {
        Self {
            work_area: Some(source),
            ..Self::default()
        }
    }

    /// Sizes and moves the OS window to what the settings name, when that differs from what it was last asked for and
    /// whenever the OS window is a new one (`$TS` `openDropWindow` places the window each time it opens).
    fn place(&mut self, ctx: &egui::Context, settings: &DropWindowSettings) {
        // A pass number that did not grow means the shell created the OS window again
        let pass = ctx.cumulative_pass_nr();
        let reopened = self.last_pass.is_none_or(|last| pass <= last);
        self.last_pass = Some(pass);
        // Without a known display the window stays where the shell opened it
        let Some(area) = self.work_area.as_ref().and_then(|source| source()) else {
            return;
        };
        // Only a new window or a change is sent, so a window the user dragged stays
        if !reopened && self.placed.as_ref() == Some(&(settings.clone(), area)) {
            return;
        }
        self.placed = Some((settings.clone(), area));
        let b = drop_window_bounds(area, settings.size, settings.offset, &settings.alignment);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
            b.width as f32,
            b.height as f32,
        )));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(b.x as f32, b.y as f32)));
    }
}

impl WindowContent for DropWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The five `Drop*` members the settings hook keeps in the tasks state (the schema defaults before it ran)
        let settings = cx
            .view
            .get::<TasksState>()
            .map(|s| s.drop_window.clone())
            .unwrap_or_default();
        self.place(ui.ctx(), &settings);
        let (idle, hovering) = drop_opacity_bytes(&settings);
        // Each dropped file is a `DragDropUpload` job; Esc closes the window
        match show_drop(ui, &draw, idle, hovering) {
            Some(DropEvent::Dropped(data)) => {
                // Every dropped file starts its own upload
                for file in data.files {
                    cx.intents.push(Intent::Run(
                        Request::new("jobs.run", Origin::Ui)
                            .params(json!({ "job": "FileUpload", "file": file })),
                    ));
                }
            }
            // Esc takes the ask for the window back, so the shell closes it and does not open it again
            Some(DropEvent::Close) => cx.intents.push(Intent::Run(
                Request::new("tasks.show_drop_window", Origin::Ui).params(json!({ "open": false })),
            )),
            None => {}
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        // The window is open exactly while the tasks state asks for it
        Some(view.get::<TasksState>().is_some_and(|s| s.ui.drop_window))
    }

    /// The window `$TS` `drop-window.ts` opens: no frame (a title bar would make the OS keep the window below the menu
    /// bar), fixed size, above other windows, no taskbar entry, no shadow.
    fn configure(&self, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        builder
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_has_shadow(false)
    }
}
