//! What the background remover window (S-TOOL-09) shows and does, without any drawing: the picture, the models, the
//! removal job and the notice. Ported from `$TS packages/ui-dom/src/tools/background-remover/background-remover-window.tsx`.

use crate::host::ImageToolsHost;
use crate::remover::{ModelEntry, RemoveOutcome, RemoverOptions};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;

/// The devices the window offers.
pub const DEVICES: [&str; 3] = ["Auto", "GPU", "CPU"];

/// How long a notice stays.
pub const NOTICE_LIFE: Duration = Duration::from_secs(4);

/// The guide page of the tool.
const GUIDE_URL: &str = "https://getsharex.com/docs/background-remover";

/// What the user asked for in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum RemoverAction {
    /// Choose a picture.
    Browse,
    /// Read the Models folder again.
    Refresh,
    /// Open the Models folder.
    Folder,
    /// Open the guide page.
    Guide,
    /// A model (index into the shown list).
    Model(usize),
    /// A device (index into `DEVICES`).
    Device(usize),
    /// Remove the background.
    Remove,
    /// Save over the source.
    Save,
    /// Save to a chosen file.
    SaveAs,
    /// The comparison position, 0..=100.
    Slider(f64),
}

/// The message under the window.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    Removed(i64),
    Saved(String),
    Failed(String),
}

/// A finished background job.
enum Done {
    Removed(RemoveOutcome),
    Picked(Option<String>),
    Saved(Result<String, String>),
}

/// Everything the drawing needs.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoverView {
    /// The picture path (empty without one).
    pub path: String,
    /// The model names.
    pub models: Vec<String>,
    /// The chosen model.
    pub model: Option<usize>,
    /// The model picker works.
    pub models_enabled: bool,
    /// The guide button is highlighted.
    pub guide_highlighted: bool,
    /// The device index.
    pub device: usize,
    /// A picture is loaded.
    pub has_source: bool,
    /// A result exists.
    pub has_result: bool,
    /// Remove may start.
    pub can_remove: bool,
    /// Save and Save as may run.
    pub can_save: bool,
    /// The folder button works.
    pub can_open_folder: bool,
    /// A job runs.
    pub busy: bool,
    /// The comparison position.
    pub slider: f64,
    /// The notice text.
    pub notice: Option<String>,
    /// The notice is a failure.
    pub notice_is_error: bool,
}

/// The state of the background remover window.
pub struct RemoverState {
    host: ImageToolsHost,
    session_id: u64,
    path: String,
    source: Option<Arc<Vec<u8>>>,
    result: Option<Arc<Vec<u8>>>,
    models: Vec<ModelEntry>,
    options: RemoverOptions,
    models_folder: Option<String>,
    guide_highlighted: bool,
    busy: bool,
    slider: f64,
    notice: Option<(Notice, Instant)>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

impl RemoverState {
    /// A state over `host`.
    pub fn new(host: ImageToolsHost) -> Self {
        let (tx, rx) = channel();
        let mut state = Self {
            host,
            session_id: 0,
            path: String::new(),
            source: None,
            result: None,
            models: Vec::new(),
            options: RemoverOptions {
                selected_model_file_name: String::new(),
                selected_device: "Auto".to_owned(),
            },
            models_folder: None,
            guide_highlighted: false,
            busy: false,
            slider: 50.0,
            notice: None,
            tx,
            rx,
        };
        state.refresh();
        state
    }

    /// A session is open.
    pub fn has_session(&self) -> bool {
        self.host.hub().remover().is_some()
    }

    /// The picture on the left of the comparison.
    pub fn source(&self) -> Option<&Arc<Vec<u8>>> {
        self.source.as_ref()
    }

    /// The picture on the right of the comparison.
    pub fn result(&self) -> Option<&Arc<Vec<u8>>> {
        self.result.as_ref()
    }

    /// A job runs.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Reads the Models folder and the saved options.
    pub fn refresh(&mut self) {
        // The folder listing and the saved options are read together
        let state = self.host.remover().state();
        self.models = state.models;
        self.options = state.options;
        self.models_folder = state.models_folder;
        self.guide_highlighted = state.guide_highlighted;
    }

    /// Takes over a new session (the file the job handed over loads at once).
    pub fn sync(&mut self) {
        // Without a session there is nothing to take over
        let Some(session) = self.host.hub().remover() else {
            return;
        };
        // The same session was already taken over
        if session.id == self.session_id {
            return;
        }
        self.session_id = session.id;
        self.result = None;
        self.notice = None;
        self.refresh();
        // A handed-over file loads at once
        if let Some(file) = session.file {
            self.load(&file);
        }
    }

    /// Loads a picture as the source.
    fn load(&mut self, path: &str) {
        // An unreadable file is a notice and keeps the old picture
        match self.host.deps().files.read(path) {
            Ok(bytes) => {
                self.path = path.to_owned();
                self.source = Some(Arc::new(bytes));
                self.result = None;
            }
            Err(message) => self.notice = Some((Notice::Failed(message), Instant::now())),
        }
    }

    /// The selected model's index.
    fn model_index(&self) -> Option<usize> {
        self.models
            .iter()
            .position(|m| m.file_name == self.options.selected_model_file_name)
    }

    /// Remove may start: a picture, a model and no job.
    fn can_remove(&self) -> bool {
        self.source.is_some() && self.model_index().is_some() && !self.busy
    }

    /// Drops a notice older than its life.
    pub fn expire(&mut self, now: Instant) {
        // An old notice fades away
        if let Some((_, at)) = &self.notice
            && now.duration_since(*at) >= NOTICE_LIFE
        {
            self.notice = None;
        }
    }

    /// A notice shows.
    pub fn has_notice(&self) -> bool {
        self.notice.is_some()
    }

    /// What the drawing needs.
    pub fn view(&self, i18n: &I18n) -> RemoverView {
        // Each notice kind becomes one line of text
        let notice = self.notice.as_ref().map(|(n, _)| match n {
            Notice::Removed(ms) => i18n.tr_args("bgr-done", &[("ms", MessageArg::Int(*ms))], None),
            Notice::Saved(path) => format!(
                "{}\n{}",
                i18n.tr("bgr-saved"),
                i18n.tr_args(
                    "bgr-saved-path",
                    &[("path", MessageArg::Text(path.clone()))],
                    None
                )
            ),
            Notice::Failed(m) => m.clone(),
        });
        let device = DEVICES
            .iter()
            .position(|d| *d == self.options.selected_device)
            .unwrap_or(0);
        RemoverView {
            path: self.path.clone(),
            models: self.models.iter().map(|m| m.display_name.clone()).collect(),
            model: self.model_index(),
            models_enabled: !self.models.is_empty() && !self.busy,
            guide_highlighted: self.guide_highlighted,
            device,
            has_source: self.source.is_some(),
            has_result: self.result.is_some(),
            can_remove: self.can_remove(),
            can_save: self.result.is_some() && !self.busy,
            can_open_folder: self.models_folder.is_some(),
            busy: self.busy,
            slider: self.slider,
            notice_is_error: matches!(self.notice, Some((Notice::Failed(_), _))),
            notice,
        }
    }

    /// Applies one action.
    pub fn apply(&mut self, action: RemoverAction) {
        // Each action changes the state or starts a job
        match action {
            RemoverAction::Browse => self.browse(),
            RemoverAction::Refresh => self.refresh(),
            RemoverAction::Folder => self.open_folder(),
            RemoverAction::Guide => self.host.io().open_url(GUIDE_URL),
            RemoverAction::Model(i) => self.choose_model(i),
            RemoverAction::Device(i) => self.choose_device(i),
            RemoverAction::Remove => self.remove(),
            RemoverAction::Save => self.save(false),
            RemoverAction::SaveAs => self.save(true),
            RemoverAction::Slider(v) => self.slider = v.clamp(0.0, 100.0),
        }
    }

    /// Opens the Models folder.
    fn open_folder(&self) {
        // Sandbox mode has no folder
        if let Some(folder) = &self.models_folder {
            self.host.io().open_folder(folder);
        }
    }

    /// Stores a model choice.
    fn choose_model(&mut self, index: usize) {
        // An index outside the list changes nothing
        let Some(model) = self.models.get(index) else {
            return;
        };
        self.options.selected_model_file_name = model.file_name.clone();
        self.host.remover().set_options(self.options.clone());
    }

    /// Stores a device choice.
    fn choose_device(&mut self, index: usize) {
        // An index outside the list changes nothing
        let Some(device) = DEVICES.get(index) else {
            return;
        };
        self.options.selected_device = (*device).to_owned();
        self.host.remover().set_options(self.options.clone());
    }

    /// Chooses a picture on a worker thread (the dialog blocks).
    fn browse(&mut self) {
        // One job at a time
        if self.busy {
            return;
        }
        self.busy = true;
        let (host, tx) = (self.host.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Done::Picked(host.io().pick_image()));
            // The window repaints to show the picture
            host.hub().wake();
        });
    }

    /// Removes the background on a worker thread.
    fn remove(&mut self) {
        // The button is off without a picture and a model
        if !self.can_remove() {
            return;
        }
        self.busy = true;
        self.notice = None;
        let (host, tx) = (self.host.clone(), self.tx.clone());
        let (path, model, device) = (
            self.path.clone(),
            self.options.selected_model_file_name.clone(),
            self.options.selected_device.clone(),
        );
        std::thread::spawn(move || {
            let outcome = host.remover().remove(&path, &model, &device);
            let _ = tx.send(Done::Removed(outcome));
            // The window repaints to show the result
            host.hub().wake();
        });
    }

    /// Saves the result: over a PNG source, or to a chosen file.
    fn save(&mut self, save_as: bool) {
        // Nothing to save before a removal
        let Some(png) = self.result.clone() else {
            return;
        };
        self.busy = true;
        let (host, tx, source) = (self.host.clone(), self.tx.clone(), self.path.clone());
        std::thread::spawn(move || {
            let target = host.remover().save_target(Some(&source));
            // Save over the source when it is a PNG, otherwise (or on Save as) ask where
            let path = match target.path {
                Some(p) if !save_as => Some(p),
                Some(_) | None => host.io().pick_save_path(&target.suggested_name),
            };
            // A cancelled dialog writes nothing
            let done = match path {
                Some(p) => host.remover().save(&png, &p).map(|()| p),
                None => Err(String::new()),
            };
            let _ = tx.send(Done::Saved(done));
            // The window repaints to show the notice
            host.hub().wake();
        });
    }

    /// Takes the finished jobs.
    pub fn poll(&mut self) {
        // Every finished job is applied in order
        while let Ok(done) = self.rx.try_recv() {
            self.busy = false;
            // Each outcome updates the picture or the notice
            match done {
                Done::Picked(Some(path)) => self.load(&path),
                Done::Picked(None) => {}
                Done::Removed(outcome) => self.finish(outcome),
                Done::Saved(Ok(path)) => self.notice = Some((Notice::Saved(path), Instant::now())),
                // A cancelled save dialog has no message
                Done::Saved(Err(message)) if message.is_empty() => {}
                Done::Saved(Err(message)) => self.notice = Some((Notice::Failed(message), Instant::now())),
            }
        }
    }

    /// A removal outcome: the result and its notice.
    fn finish(&mut self, outcome: RemoveOutcome) {
        // Done keeps the picture and shows the time, a failure its message
        match outcome {
            RemoveOutcome::Done {
                png, milliseconds, ..
            } => {
                self.result = Some(Arc::new(png));
                self.notice = Some((Notice::Removed(milliseconds), Instant::now()));
                self.host.io().play_sound();
            }
            RemoveOutcome::Failed { message } => {
                self.notice = Some((Notice::Failed(message), Instant::now()));
            }
        }
    }
}
