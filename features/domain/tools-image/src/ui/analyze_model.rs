//! What the Analyze image window (S-TOOL-13) shows and does, without any drawing: the picture, the prompt, the answer
//! and the background jobs. Ported from: `$TS packages/ui-dom/src/tools/analyze-image/analyze-image-windows.tsx`.

use crate::host::ImageToolsHost;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_tools_data::analyze_image::{AiProvider, AnalysisOptionsView, AnalysisResult, PRESET_PROMPTS};

/// What the user asked for in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnalyzeAction {
    /// Select a region of the screen.
    Region,
    /// Choose a picture file.
    Image,
    /// Send the picture to the provider.
    Analyze,
    /// Copy the answer.
    Copy,
    /// Open the options window.
    Options,
    /// Read the options and keys again.
    Reload,
    /// An entry of the presets list: 0 is the "choose" entry, then each preset prompt.
    Preset(usize),
}

/// What the window must do beyond redrawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followup {
    /// Nothing.
    Stay,
    /// Show the options window.
    OpenOptions,
}

/// Why the answer line shows an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The provider has no key.
    MissingKey,
    /// The provider's or the file's message.
    Message(String),
}

/// A finished background job.
enum Done {
    /// The provider answered.
    Analyzed(AnalysisResult),
    /// A picture was chosen: bytes, the shown name kind and the file.
    Picked {
        image: Vec<u8>,
        from_file: bool,
        path: Option<String>,
    },
    /// The pick was cancelled.
    Cancelled,
}

/// The name shown above the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Name {
    /// No picture.
    None,
    /// A file name.
    File(String),
    /// A picture chosen in the window.
    Selected,
    /// A region.
    Region,
}

/// Everything the drawing needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalyzeView {
    /// The text above the picture.
    pub name: String,
    /// A picture is loaded.
    pub has_picture: bool,
    /// The hint of the empty frame.
    pub show_hint: bool,
    /// The preset entries; the first is the "choose" entry.
    pub presets: Vec<String>,
    /// Analyze may start.
    pub can_analyze: bool,
    /// A job runs.
    pub busy: bool,
    /// The answer can be copied.
    pub has_result: bool,
    /// The elapsed line.
    pub elapsed: Option<String>,
    /// The failure line.
    pub error: Option<String>,
}

/// Whether the provider of `view` has a key (OpenAI and the legacy API share one).
pub fn has_key_for(view: &AnalysisOptionsView, provider: AiProvider) -> bool {
    // Each provider family maps to its own key
    match provider {
        AiProvider::Gemini => view.keys.gemini,
        AiProvider::OpenRouter => view.keys.openrouter,
        AiProvider::OpenAi | AiProvider::OpenAiLegacy => view.keys.openai,
    }
}

/// The state of the Analyze window.
pub struct AnalyzeState {
    host: ImageToolsHost,
    session_id: u64,
    image: Option<Arc<Vec<u8>>>,
    name: Name,
    path: Option<String>,
    /// The prompt box.
    pub prompt: String,
    /// The answer box.
    pub result: String,
    failure: Option<Failure>,
    elapsed_ms: Option<i64>,
    options: Option<AnalysisOptionsView>,
    busy: bool,
    options_were_open: bool,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

impl AnalyzeState {
    /// A state over `host`.
    pub fn new(host: ImageToolsHost) -> Self {
        let (tx, rx) = channel();
        Self {
            host,
            session_id: 0,
            image: None,
            name: Name::None,
            path: None,
            prompt: String::new(),
            result: String::new(),
            failure: None,
            elapsed_ms: None,
            options: None,
            busy: false,
            options_were_open: false,
            tx,
            rx,
        }
    }

    /// A session is open.
    pub fn has_session(&self) -> bool {
        self.host.hub().analyze().is_some()
    }

    /// The picture to show.
    pub fn picture(&self) -> Option<&Arc<Vec<u8>>> {
        self.image.as_ref()
    }

    /// A job runs.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Takes over a new session and re-reads the options after the options window closed.
    pub fn sync(&mut self) {
        let open = self.host.hub().options_open();
        // The options window just closed: keys or the provider may have changed
        if self.options_were_open && !open {
            self.reload();
        }
        self.options_were_open = open;
        // Without a session there is nothing to take over
        let Some(session) = self.host.hub().analyze() else {
            return;
        };
        // The same session was already taken over
        if session.id == self.session_id {
            return;
        }
        self.session_id = session.id;
        self.image = session.image.clone();
        self.path = session.path.clone();
        self.name = Self::name_of(&session);
        self.result.clear();
        self.failure = None;
        self.elapsed_ms = None;
        self.reload();
        // A job-provided picture may start the analysis, an empty window may select a region
        self.auto_start();
    }

    /// The name kind of a fresh session.
    fn name_of(session: &crate::host::AnalyzeSession) -> Name {
        // A picture needs a name: the file's, or "Captured region" for a region
        match (&session.image, session.name.is_empty()) {
            (None, _) => Name::None,
            (Some(_), true) => Name::Region,
            (Some(_), false) => Name::File(session.name.clone()),
        }
    }

    /// Reads the saved options and which keys exist; the prompt comes from the saved input.
    fn reload(&mut self) {
        let view = self.host.deps().analysis.view();
        // The first read fills the prompt box with the saved input
        if self.options.is_none() {
            self.prompt = view.options.input.clone();
        }
        self.options = Some(view);
    }

    /// The switches of the options window decide what happens on open.
    fn auto_start(&mut self) {
        let behavior = self.host.hub().behavior();
        // No picture: select a region when asked
        if self.image.is_none() {
            // The region selection is opt-in
            if behavior.auto_region {
                self.apply(AnalyzeAction::Region);
            }
            // Nothing more to do for a window without a picture
            return;
        }
        // A picture and a key: analyze at once when asked
        if behavior.auto_analyze && self.can_analyze() {
            self.apply(AnalyzeAction::Analyze);
        }
    }

    /// The provider has a key.
    fn has_key(&self) -> bool {
        // Without options read yet there is no key to speak of
        self.options
            .as_ref()
            .is_some_and(|v| has_key_for(v, v.options.provider))
    }

    /// Analyze may start: a picture, a key and no job.
    fn can_analyze(&self) -> bool {
        self.image.is_some() && self.has_key() && !self.busy
    }

    /// What the drawing needs; `i18n` supplies the fixed texts.
    pub fn view(&self, i18n: &I18n) -> AnalyzeView {
        // The name line depends on where the picture came from
        let name = match &self.name {
            Name::None => String::new(),
            Name::File(n) => n.clone(),
            Name::Selected => i18n.tr("ai-selected"),
            Name::Region => i18n.tr("ai-captured"),
        };
        // A failure shows its fixed text or the provider message
        let error = self.failure.as_ref().map(|f| match f {
            Failure::MissingKey => i18n.tr("ai-error-key"),
            Failure::Message(m) => m.clone(),
        });
        // Without a key a picture explains why Analyze is off
        let missing_key = self.image.is_some() && self.options.is_some() && !self.has_key();
        AnalyzeView {
            name,
            has_picture: self.image.is_some(),
            show_hint: self.image.is_none(),
            // The list starts with its own "choose" entry, as the old select's empty option
            presets: std::iter::once(i18n.tr("ai-preset"))
                .chain(PRESET_PROMPTS.iter().map(|p| (*p).to_owned()))
                .collect(),
            can_analyze: self.can_analyze(),
            busy: self.busy,
            has_result: !self.result.is_empty(),
            elapsed: self
                .elapsed_ms
                .map(|ms| i18n.tr_args("ai-elapsed", &[("ms", MessageArg::Int(ms))], None)),
            error: error.or_else(|| missing_key.then(|| i18n.tr("ai-error-key"))),
        }
    }

    /// Applies one action; the follow-up tells the window what else to do.
    pub fn apply(&mut self, action: AnalyzeAction) -> Followup {
        // Each action changes the state or starts a job
        match action {
            AnalyzeAction::Region => self.pick(false),
            AnalyzeAction::Image => self.pick(true),
            AnalyzeAction::Analyze => self.analyze(),
            AnalyzeAction::Copy => self.host.io().copy_text(&self.result),
            // Options only asks the window to open the options window
            AnalyzeAction::Options => return Followup::OpenOptions,
            AnalyzeAction::Reload => self.reload(),
            AnalyzeAction::Preset(i) => {
                // The first entry is "choose": it leaves the prompt; any other replaces it
                if let Some(p) = i.checked_sub(1).and_then(|n| PRESET_PROMPTS.get(n)) {
                    self.prompt = (*p).to_owned();
                }
            }
        }
        Followup::Stay
    }

    /// Selects a region or a file on a worker thread (the overlay and the dialog block).
    fn pick(&mut self, file: bool) {
        // One job at a time
        if self.busy {
            return;
        }
        self.busy = true;
        let host = self.host.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let done = Self::pick_now(&host, file);
            let _ = tx.send(done);
            // The window repaints to show the outcome
            host.hub().wake();
        });
    }

    /// The pick itself: a file dialog or the region overlay.
    fn pick_now(host: &ImageToolsHost, file: bool) -> Done {
        // A file is chosen then read; a region comes as PNG
        if file {
            // A cancelled dialog selects nothing
            let Some(path) = host.io().pick_image() else {
                return Done::Cancelled;
            };
            // An unreadable file is a failure, a readable one the new picture
            return match host.deps().files.read(&path) {
                Ok(image) => Done::Picked {
                    image,
                    from_file: true,
                    path: Some(path),
                },
                Err(_) => Done::Cancelled,
            };
        }
        // A cancelled region keeps the picture
        match host.io().region_png() {
            Some(image) => Done::Picked {
                image,
                from_file: false,
                path: None,
            },
            None => Done::Cancelled,
        }
    }

    /// Sends the picture to the provider on a worker thread.
    fn analyze(&mut self) {
        // Nothing to send without a picture, and one job at a time
        let Some(image) = self.image.clone().filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        self.failure = None;
        let host = self.host.clone();
        let tx = self.tx.clone();
        let prompt = self.prompt.clone();
        std::thread::spawn(move || {
            host.deps().analysis.set_prompt(&prompt);
            let result = host.deps().analysis.analyze(&image, &prompt);
            let _ = tx.send(Done::Analyzed(result));
            // The window repaints to show the answer
            host.hub().wake();
        });
    }

    /// Takes the finished jobs.
    pub fn poll(&mut self) {
        // Every finished job is applied in order
        while let Ok(done) = self.rx.try_recv() {
            self.busy = false;
            // Each outcome updates the picture or the answer
            match done {
                Done::Analyzed(result) => self.finish(result),
                Done::Picked {
                    image,
                    from_file,
                    path,
                } => {
                    self.image = Some(Arc::new(image));
                    self.path = path;
                    // A window pick is named "Selected image", a region "Captured region"
                    self.name = if from_file { Name::Selected } else { Name::Region };
                    self.result.clear();
                    self.failure = None;
                    self.elapsed_ms = None;
                    // A captured region is analyzed at once when the switch is on
                    if !from_file && self.host.hub().behavior().auto_analyze && self.can_analyze() {
                        self.apply(AnalyzeAction::Analyze);
                    }
                }
                // A cancelled pick keeps the picture
                Done::Cancelled => {}
            }
        }
    }

    /// An answer: show it, copy and sound as the options say.
    fn finish(&mut self, result: AnalysisResult) {
        // Done shows the text, a failure its message
        match result {
            AnalysisResult::Done { text, milliseconds } => {
                self.result = text;
                self.elapsed_ms = Some(milliseconds);
                self.failure = None;
                // The switch copies the answer for the user
                if self.host.hub().behavior().auto_copy {
                    self.host.io().copy_text(&self.result);
                }
                self.host.io().play_sound();
            }
            AnalysisResult::Failed { message } => {
                self.failure = Some(Failure::Message(message));
                self.elapsed_ms = None;
            }
        }
    }

    /// The file the picture came from.
    pub fn source_path(&self) -> Option<&str> {
        self.path.as_deref()
    }
}
