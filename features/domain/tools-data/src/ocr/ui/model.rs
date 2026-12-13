//! What the OCR windows show and how they react (S-TOOL-10, S-NEW-09): all decisions live here, the drawing code only
//! draws a [`OcrView`] and reports [`OcrAction`]s. No egui types in this file, so every rule runs in a plain test.
//!
//! Original: `OCRForm`. Ported from: `$TS packages/ui-dom/src/tools/ocr/ocr-window.tsx`.

use crate::ocr::host::OcrHost;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use sx_kernel::i18n::I18n;
use sx_tools_data::ocr::{
    DEFAULT_OCR_SERVICE_LINKS, OcrLanguageChoice, OcrOptions, OcrOverrides, OcrRunResult, ServiceLink,
    new_service_link, selection_after_removal,
};

/// What the user asked for in one frame.
#[derive(Clone, Debug, PartialEq)]
pub enum OcrAction {
    /// Select a region of the screen as the new picture.
    SelectRegion,
    /// Pick an image file as the new picture.
    SelectImage,
    /// Pick language `n` of the list.
    Language(usize),
    /// Open the pack manager.
    ManageLanguages,
    /// Open the OCR help.
    Help,
    /// A new scale factor.
    Scale(f64),
    /// Single-line mode on or off.
    SingleLine(bool),
    /// Copy the text after each recognition on or off.
    AutoCopy(bool),
    /// Pick service `n`.
    Service(usize),
    /// Open the services editor.
    EditServices,
    /// Close the window after opening a service on or off.
    CloseAfter(bool),
    /// Open the selected service with the text.
    OpenService,
    /// Copy the whole text.
    CopyAll,
    /// Editor: add a link.
    EditorNew,
    /// Editor: remove the selected link.
    EditorRemove,
    /// Editor: restore the default links.
    EditorReset,
    /// Editor: select link `n`.
    EditorSelect(usize),
    /// Editor: rename the selected link.
    EditorName(String),
    /// Editor: change the URL of the selected link.
    EditorUrl(String),
    /// Editor: close it.
    EditorClose,
}

/// What the window must do after an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followup {
    /// Nothing more.
    Stay,
    /// Close the window (the text is saved by the close command).
    Close,
    /// Open the language pack manager.
    OpenPacks,
}

/// Everything the OCR window draws, decided.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrView {
    /// The options have arrived (nothing is drawn before).
    pub ready: bool,
    /// The language list labels, "French ↓" for a missing pack.
    pub language_labels: Vec<String>,
    /// The selected language.
    pub language_selected: Option<usize>,
    /// The service names.
    pub link_names: Vec<String>,
    /// The selected service.
    pub link_selected: Option<usize>,
    /// The scale factor.
    pub scale: f64,
    /// Single-line mode.
    pub single_line: bool,
    /// Copy automatically.
    pub auto_copy: bool,
    /// Close after opening a service.
    pub close_after: bool,
    /// A recognition runs.
    pub busy: bool,
    /// The recognition progress in percent, when reported.
    pub progress_percent: Option<u32>,
    /// The last failure.
    pub error: Option<String>,
    /// A picture is loaded.
    pub has_picture: bool,
    /// The text is not empty (copy and open service work).
    pub has_text: bool,
    /// The language list can be used.
    pub has_languages: bool,
    /// The services editor is open.
    pub editing: bool,
    /// The selected link exists.
    pub has_link: bool,
    /// The selected link's name.
    pub link_name: String,
    /// The selected link's URL.
    pub link_url: String,
}

impl OcrView {
    /// The progress line: "…" until a percentage is known.
    pub fn progress_text(&self, i18n: &I18n) -> String {
        // No percentage yet: the placeholder
        let Some(percent) = self.progress_percent else {
            return i18n.tr("ocr-progress-wait");
        };
        i18n.tr_args(
            "ocr-progress-percent",
            &[(
                "percent",
                sx_contracts::message::MessageArg::Int(i64::from(percent)),
            )],
            None,
        )
    }
}

/// The label of a language: a missing pack carries the download arrow.
fn language_label(language: &OcrLanguageChoice) -> String {
    // Installed languages show their plain name
    if language.installed {
        return language.name.to_owned();
    }
    format!("{} ↓", language.name)
}

/// A progress pair as a whole percentage.
fn percent_of(received: u64, total: u64) -> u32 {
    // The total is never zero so an unknown size reads 0..100 instead of dividing by nothing
    let share = received as f64 / total.max(1) as f64;
    (share * 100.0).round().clamp(0.0, 100.0) as u32
}

/// The state behind the OCR window.
pub struct OcrWindowState {
    host: OcrHost,
    session: Option<u64>,
    picture: Option<Arc<Vec<u8>>>,
    options: Option<OcrOptions>,
    languages: Vec<OcrLanguageChoice>,
    /// The result box.
    pub text: String,
    error: Option<String>,
    run: Option<Receiver<OcrRunResult>>,
    /// The region the overlay is picking; the answer is the PNG, `None` for a cancel.
    pick: Option<Receiver<Option<Vec<u8>>>>,
    editing: bool,
}

impl OcrWindowState {
    /// A state over `host`.
    pub fn new(host: OcrHost) -> Self {
        Self {
            host,
            session: None,
            picture: None,
            options: None,
            languages: Vec::new(),
            text: String::new(),
            error: None,
            run: None,
            pick: None,
            editing: false,
        }
    }

    /// The picture on screen.
    pub fn picture(&self) -> Option<&Arc<Vec<u8>>> {
        self.picture.as_ref()
    }

    /// Whether the hub holds a session (the window is wanted).
    pub fn has_session(&self) -> bool {
        self.host.hub().session().is_some()
    }

    /// Whether a recognition runs.
    pub fn is_busy(&self) -> bool {
        self.run.is_some()
    }

    /// Whether the window waits for a worker (a recognition or the region overlay) and must look for its answer.
    pub fn needs_polling(&self) -> bool {
        self.run.is_some() || self.pick.is_some()
    }

    /// Takes over a new session of the hub: options, languages and a first recognition.
    pub fn sync(&mut self) {
        let session = self.host.hub().session();
        // The hub has no session: the window was closed, forget everything
        let Some(session) = session else {
            self.reset();
            return;
        };
        // The same session as before: nothing to take over
        if self.session == Some(session.id) {
            return;
        }
        self.session = Some(session.id);
        self.picture = session.png.clone();
        self.options = Some(self.host.options());
        self.languages = self.host.io().languages();
        self.text.clear();
        self.error = None;
        self.editing = false;
        // A picture is recognized as soon as the window opens
        if self.picture.is_some() {
            self.recognize();
        }
    }

    /// Forgets the session.
    fn reset(&mut self) {
        // The session ends: the picture, options, run and error are forgotten with the text
        self.session = None;
        self.picture = None;
        self.options = None;
        self.run = None;
        // A region still being picked has no window to arrive in
        self.pick = None;
        self.editing = false;
        self.error = None;
        self.text.clear();
    }

    /// Reads the installed marks again (the pack manager may have changed them).
    pub fn refresh_languages(&mut self) {
        self.languages = self.host.io().languages();
    }

    /// Takes a finished region pick, then a finished recognition.
    pub fn poll(&mut self) {
        self.poll_pick();
        // No run in flight
        let Some(receiver) = self.run.as_ref() else {
            return;
        };
        // A finished run hands over its result; an empty channel keeps waiting
        let result = match receiver.try_recv() {
            Ok(result) => result,
            // Still running
            Err(TryRecvError::Empty) => return,
            // The worker died without a result: show it as a failure
            Err(TryRecvError::Disconnected) => OcrRunResult::Failed {
                message: "The recognition stopped unexpectedly.".to_owned(),
            },
        };
        self.run = None;
        self.finish_run(result);
    }

    /// Takes the answer of the region overlay: a picked region replaces the picture and is read again.
    fn poll_pick(&mut self) {
        // No overlay is up
        let Some(receiver) = self.pick.as_ref() else {
            return;
        };
        // A finished pick hands over its region; an empty channel keeps waiting
        let picked = match receiver.try_recv() {
            Ok(picked) => picked,
            // The user is still choosing
            Err(TryRecvError::Empty) => return,
            // The worker died without an answer: the picture stays
            Err(TryRecvError::Disconnected) => None,
        };
        self.pick = None;
        self.replace_picture(picked);
    }

    /// Opens the region overlay on a worker thread: it waits for the user and the UI thread draws it, so the window must
    /// not wait for it (R-03). The answer is taken by `poll`.
    fn select_region(&mut self) {
        // One selection at a time: a second click while the overlay is up would only replace the first
        if self.pick.is_some() {
            return;
        }
        let (sender, receiver) = channel();
        self.pick = Some(receiver);
        let host = self.host.clone();
        std::thread::spawn(move || {
            // The host puts a picked region into the session; the window reads it when it takes the answer
            let _ = sender.send(host.select_region());
        });
    }

    /// Applies a result: a failure shows its reason and keeps the text; a success replaces it.
    fn finish_run(&mut self, result: OcrRunResult) {
        // A failure and a success are applied differently
        match result {
            OcrRunResult::Failed { message } => self.error = Some(message),
            OcrRunResult::Text(text) => {
                self.error = None;
                // Auto copy puts a found text on the clipboard
                if self.options.as_ref().is_some_and(|o| o.auto_copy) && !text.is_empty() {
                    self.host.io().copy(&text);
                }
                self.text = text;
            }
        }
    }

    /// Starts a recognition with the window's controls as the overrides.
    fn recognize(&mut self) {
        // Options are loaded with the session; without them nothing can run
        let Some(options) = self.options.clone() else {
            // Nothing to recognize yet
            return;
        };
        let overrides = OcrOverrides {
            language: Some(options.language),
            scale_factor: Some(options.scale_factor),
            single_line: Some(options.single_line),
        };
        let (sender, receiver) = channel();
        let host = self.host.clone();
        self.error = None;
        self.run = Some(receiver);
        // Recognition is slow: it runs off the UI thread and the window polls for its result
        std::thread::spawn(move || {
            let _ = sender.send(host.recognize(&overrides));
        });
    }

    /// Saves a changed option set.
    fn change(&mut self, edit: impl FnOnce(&mut OcrOptions)) {
        // Without loaded options there is nothing to save
        let Some(options) = self.options.as_mut() else {
            // Nothing to change yet
            return;
        };
        edit(options);
        self.host.io().set_options(options.clone());
    }

    /// The links in use: the saved ones, or the defaults when none are saved.
    fn links(&self) -> Vec<ServiceLink> {
        let saved = self
            .options
            .as_ref()
            .map(|o| o.service_links.clone())
            .unwrap_or_default();
        // An empty list falls back to the built-in services
        if saved.is_empty() {
            return DEFAULT_OCR_SERVICE_LINKS.clone();
        }
        saved
    }

    /// The selected link, kept inside the list.
    fn selected_link(&self) -> usize {
        let count = self.links().len();
        let wanted = self.options.as_ref().map_or(0, |o| o.selected_service_link);
        wanted.min(count.saturating_sub(1))
    }

    /// Stores new links with a selection.
    fn set_links(&mut self, links: Vec<ServiceLink>, selected: usize) {
        self.change(|o| {
            o.service_links = links;
            o.selected_service_link = selected;
        });
    }

    /// The decided view.
    pub fn view(&self) -> OcrView {
        // Nothing to show until the options arrive
        let Some(options) = self.options.as_ref() else {
            return OcrView::default();
        };
        let links = self.links();
        let selected = self.selected_link();
        let current = links.get(selected);
        OcrView {
            ready: true,
            language_labels: self.languages.iter().map(language_label).collect(),
            language_selected: self.languages.iter().position(|l| l.code == options.language),
            link_names: links.iter().map(|l| l.name.clone()).collect(),
            link_selected: current.map(|_| selected),
            scale: options.scale_factor,
            single_line: options.single_line,
            auto_copy: options.auto_copy,
            close_after: options.close_window_after_opening_service_link,
            busy: self.is_busy(),
            progress_percent: self.host.hub().progress().map(|(r, t)| percent_of(r, t)),
            error: self.error.clone(),
            has_picture: self.picture.is_some(),
            has_text: !self.text.is_empty(),
            has_languages: !self.languages.is_empty(),
            editing: self.editing,
            has_link: current.is_some(),
            link_name: current.map(|l| l.name.clone()).unwrap_or_default(),
            link_url: current.map(|l| l.url.clone()).unwrap_or_default(),
        }
    }

    /// Replaces the picture from the host's selection (`None` keeps the current one) and reads it again.
    fn replace_picture(&mut self, picked: Option<Vec<u8>>) {
        // A cancelled selection keeps the picture
        if picked.is_none() {
            return;
        }
        self.picture = self.host.hub().session().and_then(|s| s.png);
        self.recognize();
    }

    /// Applies one action.
    pub fn apply(&mut self, action: OcrAction) -> Followup {
        // Each action is one arm: the host call or the state change it asks for
        // One arm per action
        match action {
            OcrAction::SelectRegion => self.select_region(),
            OcrAction::SelectImage => {
                let picked = self.host.select_image();
                self.replace_picture(picked);
            }
            OcrAction::Language(index) => self.pick_language(index),
            // Opening the manager is the window's job: the follow-up carries it out
            OcrAction::ManageLanguages => return Followup::OpenPacks,
            OcrAction::Help => self.host.io().open_help(),
            OcrAction::Scale(scale) => self.set_scale(scale),
            OcrAction::SingleLine(on) => {
                self.change(|o| o.single_line = on);
                self.recognize();
            }
            OcrAction::AutoCopy(on) => self.change(|o| o.auto_copy = on),
            OcrAction::Service(index) => self.change(|o| o.selected_service_link = index),
            OcrAction::EditServices => self.editing = true,
            OcrAction::CloseAfter(on) => self.change(|o| o.close_window_after_opening_service_link = on),
            // Opening the link may also close the window: the follow-up says which
            OcrAction::OpenService => return self.open_service(),
            OcrAction::CopyAll => self.host.io().copy(&self.text),
            OcrAction::EditorClose => self.editing = false,
            editor @ (OcrAction::EditorNew
            | OcrAction::EditorRemove
            | OcrAction::EditorReset
            | OcrAction::EditorSelect(_)
            | OcrAction::EditorName(_)
            | OcrAction::EditorUrl(_)) => self.edit_links(editor),
        }
        Followup::Stay
    }

    /// Picks language `index` and reads the picture again.
    fn pick_language(&mut self, index: usize) {
        // An index outside the list is ignored
        let Some(code) = self.languages.get(index).map(|l| l.code) else {
            return;
        };
        self.change(|o| o.language = code.to_owned());
        self.recognize();
    }

    /// Saves a changed scale and reads the picture again.
    fn set_scale(&mut self, scale: f64) {
        self.change(|o| o.scale_factor = scale);
        self.recognize();
    }

    /// Opens the selected service; closes the window afterwards when asked.
    fn open_service(&mut self) -> Followup {
        let opened = self.host.open_service_link(self.selected_link(), &self.text);
        let close = self
            .options
            .as_ref()
            .is_some_and(|o| o.close_window_after_opening_service_link);
        // The window closes after a link opened when asked
        if opened && close {
            return Followup::Close;
        }
        Followup::Stay
    }

    /// The edits of the services editor.
    #[allow(
        clippy::wildcard_enum_match_arm,
        reason = "only the editor actions reach here; the rest is ignored"
    )]
    fn edit_links(&mut self, action: OcrAction) {
        let mut links = self.links();
        let selected = self.selected_link();
        // Each editor action changes the link list differently
        match action {
            OcrAction::EditorNew => {
                links.push(new_service_link());
                let last = links.len() - 1;
                self.set_links(links, last);
            }
            OcrAction::EditorRemove => {
                // Nothing selected, nothing to remove
                if selected < links.len() {
                    links.remove(selected);
                    let next = selection_after_removal(selected, links.len());
                    self.set_links(links, next);
                }
            }
            OcrAction::EditorReset => self.set_links(DEFAULT_OCR_SERVICE_LINKS.clone(), 0),
            OcrAction::EditorSelect(index) => self.set_links(links, index),
            OcrAction::EditorName(name) => {
                // Only an existing link has a name to change
                if let Some(link) = links.get_mut(selected) {
                    link.name = name;
                    self.set_links(links, selected);
                }
            }
            OcrAction::EditorUrl(url) => {
                // Only an existing link has a URL to change
                if let Some(link) = links.get_mut(selected) {
                    link.url = url;
                    self.set_links(links, selected);
                }
            }
            // Other actions are not editor actions
            _ => {}
        }
    }
}

/// Pack sizes as the list shows them: one decimal in MB, KB below one MB.
pub fn format_pack_size(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    // Below 1 MB a whole number of KB reads better than "0.4 MB"
    if bytes < MB {
        return format!("{} KB", (bytes as f64 / 1024.0).round() as u64);
    }
    format!("{:.1} MB", bytes as f64 / MB as f64)
}
