//! The editor window's link to the app: sessions from the hub, opening from a file, the clipboard or a URL, saving,
//! copying, printing, pinning, uploading, and the answers a task waits for (F-ED-01, FS-14-01).

use super::start::{StartAction, apply_start_action};
use super::window::EditorWindow;
use crate::background::{BackgroundControl, BackgroundHost};
use crate::host::{DownloadError, EditorHost, Opened, SaveRequest};
use crate::hub::{EditorHub, SessionOutcome};
use crate::insert_image::{InsertPlacement, place_incoming_image};
use crate::session::{ExitAnswer, make_blank_image};
use crate::start::{NewImageDraft, StartError, error_for_download, error_for_file};
use crate::state::EditorState;
use crate::toolbar::{BarKind, FileCommand};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;
use sx_editor_core::{should_auto_copy, task_action_outcome};
use sx_raster::RgbaImage;
use sx_shell::ViewportKind;
use sx_shell::intents::Intent;
use sx_shell::windows::WindowCx;

/// What the window needs from the app to open, save and report sessions.
pub struct Link {
    /// The sessions.
    pub hub: EditorHub,
    /// Files, clipboard, printing, pinning and upload.
    pub host: Arc<EditorHost>,
    /// The wallpaper and the background picture.
    pub background: Arc<dyn BackgroundHost>,
    /// Whether the host offers the wallpaper, asked once per session: answering reads the wallpaper file, and a
    /// HEIC one is decoded and re-encoded by the OS (about half a second), which must not happen every frame.
    pub wallpaper: Option<bool>,
    /// The session on screen.
    pub id: Option<u64>,
    /// The task that waits for it.
    pub task: Option<u64>,
    /// A running URL download.
    pub download: Option<Receiver<Result<Opened, DownloadError>>>,
}

impl EditorWindow {
    /// An editor wired to the app: it shows the hub's sessions and acts through the host.
    #[must_use]
    pub fn connected(
        mac: bool,
        hub: EditorHub,
        host: Arc<EditorHost>,
        background: Arc<dyn BackgroundHost>,
    ) -> Self {
        let mut window = Self::new(mac);
        window.link = Some(Link {
            hub,
            host,
            background,
            wallpaper: None,
            id: None,
            task: None,
            download: None,
        });
        window
    }

    /// Whether the session on screen belongs to a task.
    pub(super) fn is_task(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.task.is_some())
    }

    /// Whether the hub has a session to show.
    pub(super) fn hub_wants_open(&self) -> Option<bool> {
        self.link.as_ref().map(|l| l.hub.wants_open())
    }

    /// `ShowNotifications` off: the notice this frame raised is dropped before it is drawn or probed (`$TS` `say` shows nothing
    /// then).
    pub(super) fn drop_notice_when_off(&mut self) {
        // Notices on: the one raised stays
        if self.settings.show_notifications {
            return;
        }
        self.chrome.notice = None;
    }

    /// Whether the Background panel lists the wallpaper. The host answers by reading the whole desktop picture, so it is asked
    /// only when the panel is open, and once per session: every other frame reuses the answer.
    pub(super) fn ask_wallpaper(&mut self) {
        // An unconnected window has no host to ask
        let Some(link) = self.link.as_mut() else {
            return;
        };
        self.chrome.can_wallpaper = *link
            .wallpaper
            .get_or_insert_with(|| link.background.offers_wallpaper());
    }

    /// Per frame: sets what the host offers and picks up a waiting session.
    pub(super) fn sync_link(&mut self, ctx: &egui::Context) {
        // An unconnected window has no host to offer
        let Some(link) = self.link.as_mut() else {
            return;
        };
        self.chrome.can_print = true;
        self.chrome.can_upload = true;
        self.chrome.recent_files = self.state.core.tool_options().recent_image_files.clone();
        // The settings the host copied in rule the confirmation and the automatic actions
        self.settings = link.hub.settings();
        self.show_exit_confirmation = self.settings.show_exit_confirmation;
        // A picture loaded from now on opens the way the settings say
        self.state.zoom_to_fit_on_open = self.settings.zoom_to_fit_on_open;
        // The saved Quick crop option rules the crop tool
        if self.state.core.tool_options().quick_crop != self.settings.quick_crop {
            self.apply_quick_crop();
        }
        // The options of the settings file replace the defaults once, before any session starts
        let seed = self.link.as_ref().and_then(|l| l.hub.take_seed());
        // A seed on offer replaces the options
        if let Some(seed) = seed {
            self.state.core.set_tool_options(seed);
        }
        self.begin_session();
        // A panel that is open when a new session starts asks again, so a changed desktop picture is noticed; a closed one
        // asks when it opens
        if self.chrome.background_open && self.link.as_ref().is_some_and(|l| l.wallpaper.is_none()) {
            self.ask_wallpaper();
        }
        self.poll_download(ctx);
    }

    /// Copies the saved Quick crop option into the core's tool options.
    fn apply_quick_crop(&mut self) {
        let mut options = self.state.core.tool_options().clone();
        options.quick_crop = self.settings.quick_crop;
        self.state.core.set_tool_options(options);
    }

    /// A document state that keeps the user's tool `options` and opens pictures the way the settings say (a new state starts
    /// from the default, so the setting has to be applied to every one that is made).
    fn fresh_state(&self, task: bool, options: sx_editor_core::ImageEditorOptions) -> EditorState {
        let mut state = EditorState::with_options(self.mac, 1.0, task, options);
        state.zoom_to_fit_on_open = self.settings.zoom_to_fit_on_open;
        state
    }

    /// Starts the hub's front session when none is on screen.
    fn begin_session(&mut self) {
        // Work only while no session is shown and one is waiting
        let Some(link) = self.link.as_mut() else {
            return;
        };
        // A session is on screen: the hub is not asked, because `active()` copies the session, picture included (8 MiB per frame
        // for a 1080p picture)
        if link.id.is_some() {
            return;
        }
        // A session starts only when the hub has one
        let Some(active) = link.hub.active() else {
            // Stop: nothing to do
            return;
        };
        link.id = Some(active.id);
        link.task = active.task;
        // A new session asks the host about the wallpaper again, so a changed desktop picture is noticed
        link.wallpaper = None;
        let host = Arc::clone(&link.host);
        // A fresh document keeps the user's tool options
        let options = self.state.core.tool_options().clone();
        self.state = self.fresh_state(active.task.is_some(), options);
        self.texture = None;
        self.path = None;
        self.start = crate::start::StartScreen::default();
        self.new_image = None;
        self.exit_dialog = false;
        self.chrome.background_open = active.beautify;
        // The picture comes with the session, from the beautifier's file dialog, or the start screen asks
        match (active.image, active.beautify) {
            (Some(image), _) => self.load(image, active.path),
            (None, true) => self.begin_beautify_open(&host),
            (None, false) => {}
        }
    }

    /// The standalone beautifier opens a file first; cancelling the dialog ends the session.
    fn begin_beautify_open(&mut self, host: &EditorHost) {
        // A chosen file is the picture; no choice ends the session
        match host.open_file() {
            Some(opened) => self.load(opened.image, opened.path),
            None => self.end_session(false),
        }
    }

    /// Loads a picture and remembers its file.
    fn load(&mut self, image: RgbaImage, path: Option<String>) {
        self.state.load_picture(image);
        // A picture from a file joins the recent list
        if let Some(path) = &path {
            self.state.core.add_recent_image_file(path);
        }
        self.path = path;
        self.start.clear_error();
        // A fresh picture is copied once when the option asks
        self.history_mark = (self.state.core.undo_count(), self.state.core.redo_count());
        self.auto_copy();
    }

    /// The picture to export: the composite, framed when the Background panel is open.
    pub(super) fn picture(&self) -> Option<RgbaImage> {
        let base = self.state.composite.image()?;
        // The open panel frames the export
        if self.chrome.background_open {
            return Some(crate::background::beautify_composite(
                &self.state.core,
                &base,
                self.chrome.background.sources(),
            ));
        }
        Some(base)
    }

    /// Ends the session: a task gets its answer, and the window closes when nothing else waits.
    pub(super) fn end_session(&mut self, keep: bool) {
        let picture = self.picture().filter(|_| keep);
        // Nothing to answer without a link
        let Some(link) = self.link.as_mut() else {
            return;
        };
        // A task continues with the picture only when the user kept it
        let outcome = match (link.task, picture) {
            (Some(_), Some(image)) => SessionOutcome::Finished(image),
            _ => SessionOutcome::Cancelled,
        };
        // A shown session reports how it ended
        if let Some(id) = link.id.take() {
            link.hub.finish(id, outcome);
        }
        link.task = None;
        let options = self.state.core.tool_options().clone();
        self.state = self.fresh_state(false, options);
        self.texture = None;
        self.chrome.background_open = false;
        self.chrome.background.close();
    }

    /// Leaves the editor: reports the session, and closes the window unless another session waits.
    pub(super) fn leave(&mut self, keep: bool, cx: &mut WindowCx<'_>) {
        self.end_session(keep);
        // A queued session keeps the window; otherwise it closes
        if !self.link.as_ref().is_some_and(|l| l.hub.wants_open()) {
            cx.intents.push(Intent::CloseViewport(ViewportKind::Editor));
        }
    }

    /// Whether the edits are kept when Yes is answered: a task continues, a standalone picture is saved first.
    fn keep_changes(&mut self, cx: &mut WindowCx<'_>) -> bool {
        // A task continues with its picture; without a host there is nothing to save with
        if self.is_task() || self.link.is_none() {
            return true;
        }
        self.save(false, cx)
    }

    /// Carries out an answer of the exit confirmation.
    pub(super) fn answer_exit(&mut self, answer: ExitAnswer, cx: &mut WindowCx<'_>) {
        self.exit_dialog = false;
        // Cancel stays; No leaves without keeping; Yes keeps first
        match answer {
            ExitAnswer::Cancel => {}
            ExitAnswer::No => self.leave(false, cx),
            ExitAnswer::Yes => {
                // A failed or cancelled save keeps the editor open
                if self.keep_changes(cx) {
                    self.leave(true, cx);
                }
            }
        }
    }

    /// Carries out an action of the start screen or the New image dialog.
    pub(super) fn run_start(&mut self, action: StartAction, ctx: &egui::Context, cx: &mut WindowCx<'_>) {
        // Local state is handled; the rest needs the host
        let Some(rest) = apply_start_action(&mut self.start, &mut self.new_image, action) else {
            return;
        };
        // Each host action
        match rest {
            StartAction::OpenFile => self.open_dialog(),
            StartAction::Clipboard => self.open_clipboard(),
            StartAction::UrlOpen => self.open_url_box(),
            StartAction::UrlLoad => self.begin_download(ctx),
            StartAction::Recent(path) => self.open_recent(&path),
            StartAction::Exit => self.leave(false, cx),
            StartAction::NewOk => self.make_new_image(),
            StartAction::NewDialog
            | StartAction::UrlText(_)
            | StartAction::UrlCancel
            | StartAction::NewWidth(_)
            | StartAction::NewHeight(_)
            | StartAction::NewSolid(_)
            | StartAction::NewColor(_)
            | StartAction::NewCancel => {}
        }
    }

    /// Makes the blank picture of the dialog.
    fn make_new_image(&mut self) {
        let blank = self.new_image.take().as_ref().and_then(NewImageDraft::blank);
        // A draft that is not valid makes nothing (OK is disabled then)
        if let Some(blank) = blank {
            self.state.load_picture(make_blank_image(&blank));
            self.path = None;
            self.start.clear_error();
        }
    }

    /// Open image file…
    fn open_dialog(&mut self) {
        // A window without a link has no host to ask
        let Some(link) = self.link.as_ref() else {
            // Stop: nothing to do
            return;
        };
        // A cancelled dialog changes nothing
        if let Some(opened) = link.host.open_file() {
            self.load(opened.image, opened.path);
        }
    }

    /// Load image from clipboard.
    fn open_clipboard(&mut self) {
        // A window without a link has no host to ask
        let Some(link) = self.link.as_ref() else {
            // Stop: nothing to do
            return;
        };
        // No picture on the clipboard is an error line
        match link.host.read_clipboard_image() {
            Some(opened) => self.load(opened.image, None),
            None => self.start.fail(StartError::ClipboardEmpty),
        }
    }

    /// Paste with no copied annotation: a picture on the system clipboard lands in the middle of the canvas.
    pub(super) fn paste_system_image(&mut self) {
        let opened = self.link.as_ref().and_then(|l| l.host.read_clipboard_image());
        // No picture on the clipboard: nothing to paste
        let Some(opened) = opened else {
            // Stop: nothing to do
            return;
        };
        // The setting asks where the picture goes, as the Image tool does
        if self.settings.show_insert_image_dialog && self.state.core.source_image().is_some() {
            self.chrome.incoming = Some(opened.image);
            return;
        }
        let (width, height) = self.state.core.canvas_size();
        let centre = sx_annotations::pt(f64::from(width) / 2.0, f64::from(height) / 2.0);
        self.state.core.insert_image(opened.image, centre, "");
        self.state.session.on_changed();
    }

    /// Shows the URL box, pre-filled with a URL on the clipboard.
    fn open_url_box(&mut self) {
        let text = self.link.as_ref().and_then(|l| l.host.read_clipboard_text());
        self.start.open_url_box(text.as_deref());
    }

    /// Starts the download on a thread so the window stays responsive.
    fn begin_download(&mut self, ctx: &egui::Context) {
        // An empty or invalid URL starts nothing
        let Some(url) = self.start.begin_download() else {
            // Stop: nothing to do
            return;
        };
        // A window without a link has no host to ask
        let Some(link) = self.link.as_mut() else {
            // Stop: nothing to do
            return;
        };
        let host = Arc::clone(&link.host);
        let (tx, rx) = channel();
        // The thread sends one result and ends
        std::thread::spawn(move || {
            let _ = tx.send(host.download_image(&url));
        });
        link.download = Some(rx);
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    /// Takes the finished download, if any.
    fn poll_download(&mut self, ctx: &egui::Context) {
        // A window without a link has no host to ask
        let Some(link) = self.link.as_mut() else {
            // Stop: nothing to do
            return;
        };
        // Without a running download there is nothing to poll
        let Some(rx) = link.download.as_ref() else {
            // Stop: nothing to do
            return;
        };
        // One of: a result, still running, or the thread vanished
        match rx.try_recv() {
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            ended => self.end_download(ended),
        }
    }

    /// Drops the finished download and shows what it brought.
    fn end_download(&mut self, ended: Result<Result<Opened, DownloadError>, TryRecvError>) {
        // The channel is spent either way
        if let Some(link) = self.link.as_mut() {
            link.download = None;
        }
        // A result, or a thread that vanished without one
        match ended {
            Ok(result) => self.finish_download(result),
            Err(_) => self.start.fail(StartError::DownloadFailed(String::new())),
        }
    }

    /// Loads the downloaded picture or shows why there is none.
    fn finish_download(&mut self, result: Result<Opened, DownloadError>) {
        // A picture opens; a failure is the error line
        match result {
            Ok(opened) => self.load(opened.image, None),
            Err(error) => self.start.fail(error_for_download(&error)),
        }
    }

    /// Opens a recent file; a gone or unreadable one is an error line and leaves the list.
    fn open_recent(&mut self, path: &str) {
        // A window without a link has no host to ask
        let Some(link) = self.link.as_ref() else {
            // Stop: nothing to do
            return;
        };
        // A readable file opens; otherwise the line says why
        match link.host.read_file(path) {
            Some(opened) => self.load(opened.image, opened.path),
            None => {
                let exists = link.host.file_exists(path);
                self.start.fail(error_for_file(path, exists));
                // A file that is gone leaves the list
                if !exists {
                    self.state.core.remove_recent_image_file(path);
                }
            }
        }
    }

    /// A File menu command.
    pub(super) fn run_file(&mut self, command: FileCommand, cx: &mut WindowCx<'_>) {
        // One effect per command
        match command {
            FileCommand::New => self.new_image = Some(NewImageDraft::default()),
            FileCommand::Open => self.open_dialog(),
            FileCommand::OpenRecent(path) => self.open_recent(&path),
            FileCommand::Save => {
                self.save(false, cx);
            }
            FileCommand::SaveAs => {
                self.save(true, cx);
            }
            FileCommand::Exit => self.escape(cx),
        }
    }

    /// A bottom bar button.
    pub(super) fn run_bar(&mut self, kind: BarKind, cx: &mut WindowCx<'_>) {
        // Cancel and Continue end the task; the rest act on the picture
        match kind {
            BarKind::Cancel => self.escape(cx),
            BarKind::Continue => self.leave(true, cx),
            BarKind::Save => {
                self.save(false, cx);
            }
            BarKind::SaveAs => {
                self.save(true, cx);
            }
            BarKind::Copy | BarKind::Pin | BarKind::Print | BarKind::Upload => self.send_out(kind, cx),
        }
    }

    /// Copy, pin, print or upload the picture; the notice says how it went.
    fn send_out(&mut self, kind: BarKind, cx: &mut WindowCx<'_>) {
        // Without a link or a picture there is nothing to send
        let (Some(link), Some(picture)) = (self.link.as_ref(), self.picture()) else {
            // Stop: nothing to do
            return;
        };
        // Each destination reports success or its error text
        let result = match kind {
            BarKind::Copy => link.host.copy_image(&picture).map_err(|e| e.0),
            BarKind::Print => link.host.print_image(&picture).map_err(|e| e.0),
            BarKind::Upload => link.host.upload_image(&picture).map_err(|e| e.0),
            BarKind::Pin => link
                .host
                .pin_image(&picture)
                .then_some(())
                .ok_or_else(String::new),
            // These are not outputs of this kind
            BarKind::Save | BarKind::SaveAs | BarKind::Cancel | BarKind::Continue => return,
        };
        // The result becomes the notice line; a success may also close the editor
        match result {
            Ok(()) => self.after_task_action(cx.i18n.tr_or(sent_key(kind), "Done"), cx),
            Err(detail) => self.chrome.notice = Some(failed_notice(cx.i18n, &detail)),
        }
    }

    /// Notifies, or closes without a notification when AutoCloseEditorOnTask is on (the original's
    /// `CloseAfterTaskActionIfEnabled`).
    fn after_task_action(&mut self, message: String, cx: &mut WindowCx<'_>) {
        let outcome = task_action_outcome(self.settings.auto_close_editor_on_task, true);
        // The notice is skipped when the editor closes anyway
        if outcome.notify {
            self.chrome.notice = Some(message);
        }
        // A closing editor answers its task as cancelled
        if outcome.close {
            self.leave(false, cx);
        }
    }

    /// The Image tool asked for a picture: the file dialog opens, then the placement dialog (or the centre).
    pub(super) fn request_image(&mut self, cx: &mut WindowCx<'_>) {
        // Without a link there is no file dialog
        let Some(link) = self.link.as_ref() else {
            return;
        };
        // A cancelled or unreadable pick places nothing
        let Some(opened) = link.host.open_file() else {
            return;
        };
        self.insert_pictures(vec![opened.image], cx);
    }

    /// Puts pictures on the open canvas: the insert dialog asks about the first one (it places one at a time), without the
    /// dialog every picture goes to the centre. Says "Image inserted." when something went in.
    fn insert_pictures(&mut self, images: Vec<RgbaImage>, cx: &mut WindowCx<'_>) {
        let mut images = images.into_iter();
        // The setting on, with a canvas: the dialog gets the first picture
        if self.settings.show_insert_image_dialog && self.state.core.source_image().is_some() {
            self.chrome.incoming = images.next();
            return;
        }
        // The setting off, or no canvas yet: every picture goes in the centre without asking
        let mut placed = false;
        // Each picture goes in on its own
        for image in images {
            placed |= place_incoming_image(&mut self.state.core, image, InsertPlacement::Center, "");
        }
        // Only a picture that really went in is told
        if placed {
            self.state.session.on_changed();
            self.chrome.notice = Some(cx.i18n.tr_or("editor-notice-inserted", "Image inserted."));
        }
    }

    /// Picture files dropped on the window (Original: `EditorView.OnDrop`): with no picture open the first one opens, without
    /// binding its path (`UpdatePreview`, so Save asks for a new file); otherwise they are inserted. Other files are skipped.
    pub(super) fn take_dropped_pictures(&mut self, ctx: &egui::Context, cx: &mut WindowCx<'_>) {
        // The files the OS dropped on this window this frame
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().into_owned())
                .collect()
        });
        self.place_dropped(&dropped, cx);
    }

    /// Opens or inserts the dropped picture files (see [`Self::take_dropped_pictures`]).
    fn place_dropped(&mut self, dropped: &[String], cx: &mut WindowCx<'_>) {
        // Nothing dropped, or no host to read the files
        let Some(link) = self.link.as_ref().filter(|_| !dropped.is_empty()) else {
            return;
        };
        // Only readable pictures count; the rest is skipped
        let mut pictures: Vec<RgbaImage> = dropped
            .iter()
            .filter_map(|path| link.host.read_file(path))
            .map(|opened| opened.image)
            .collect();
        // Nothing that is a picture was dropped
        if pictures.is_empty() {
            return;
        }
        // No picture yet: the first one becomes the picture, unbound from its file
        if self.state.core.source_image().is_none() {
            self.load(pictures.swap_remove(0), None);
            return;
        }
        self.insert_pictures(pictures, cx);
    }

    /// QueueAutoCopyImageToClipboard: with the option on, the picture goes to the clipboard after a load and after
    /// every history change.
    pub(super) fn auto_copy(&mut self) {
        // The option is off, or there is no picture to copy
        if !should_auto_copy(
            self.settings.auto_copy_image_to_clipboard,
            self.state.core.source_image().is_some(),
        ) {
            // The option is off or no picture: nothing to copy
            return;
        }
        // Right after a load the composite has not drawn yet: the base picture stands in for it
        let picture = self.picture().or_else(|| self.state.core.source_image().cloned());
        // Without a hub or a picture the copy has no target
        let (Some(link), Some(picture)) = (self.link.as_ref(), picture) else {
            // Nothing to copy
            return;
        };
        // A failed copy is not worth a notice: the user did not ask for it
        let _ = link.host.copy_image(&picture);
    }

    /// Copies automatically when the history moved since the last frame.
    pub(super) fn auto_copy_on_history(&mut self) {
        let mark = (self.state.core.undo_count(), self.state.core.redo_count());
        // Only a change of the history queues a copy
        if mark != self.history_mark {
            self.history_mark = mark;
            self.auto_copy();
        }
    }

    /// Saves the picture; true when it was written.
    pub(super) fn save(&mut self, save_as: bool, cx: &mut WindowCx<'_>) -> bool {
        // Without a link or a picture there is nothing to save
        let (Some(link), Some(image)) = (self.link.as_ref(), self.picture()) else {
            // Stop: nothing to do
            return false;
        };
        let request = SaveRequest {
            image,
            path: self.path.clone(),
            save_as,
        };
        // A written file is the document's path; a cancelled dialog writes nothing
        match link.host.save_image(&request) {
            Ok(Some(path)) => {
                self.state.core.add_recent_image_file(&path);
                self.path = Some(path.clone());
                self.state.session.mark_saved();
                let args = [("detail", sx_contracts::message::MessageArg::Text(path.clone()))];
                let message = cx.i18n.tr_args("editor-notice-saved", &args, Some(path.as_str()));
                self.after_task_action(message, cx);
                true
            }
            Ok(None) => false,
            Err(error) => {
                self.chrome.notice = Some(failed_notice(cx.i18n, &error.0));
                false
            }
        }
    }

    /// A Background panel control; the host supplies wallpaper and picture pixels.
    pub(super) fn run_background(&mut self, control: BackgroundControl) {
        // Without a host there is no wallpaper or picker to ask
        if let Some(link) = self.link.as_ref() {
            self.chrome
                .background
                .apply(&mut self.state.core, control, link.background.as_ref());
        }
    }
}

/// The notice key of a destination.
const fn sent_key(kind: BarKind) -> &'static str {
    // One key per destination
    match kind {
        BarKind::Copy => "editor-notice-copied",
        BarKind::Print => "editor-notice-printed",
        BarKind::Upload => "editor-notice-uploading",
        BarKind::Pin => "editor-notice-pinned",
        BarKind::Save | BarKind::SaveAs | BarKind::Cancel | BarKind::Continue => "editor-notice-saved",
    }
}

/// The notice of a failed action with its detail.
fn failed_notice(i18n: &sx_kernel::i18n::I18n, detail: &str) -> String {
    let args = [(
        "detail",
        sx_contracts::message::MessageArg::Text(detail.to_owned()),
    )];
    i18n.tr_args("editor-notice-failed", &args, Some(detail))
}
