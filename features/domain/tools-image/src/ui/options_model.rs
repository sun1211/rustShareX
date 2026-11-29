//! What the Analyze image options window (S-TOOL-13a) shows and does: the provider, one card per key family, the
//! behaviour switches and the connection test. Ported from the `AnalyzeOptionsWindow` of
//! `$TS packages/ui-dom/src/tools/analyze-image/analyze-image-windows.tsx`.

use crate::host::{Behavior, ImageToolsHost};
use std::sync::mpsc::{Receiver, Sender, channel};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_tools_data::analyze_image::{
    AI_PROVIDERS, AiOptions, AiProvider, KeyUpdates, ModelsResult, OPENAI_REASONING_EFFORTS,
    OPENAI_VERBOSITIES, api_key_page, suggested_models,
};

/// The provider names in the order of `AI_PROVIDERS`.
pub const PROVIDER_NAMES: [&str; 4] = ["OpenAI", "Gemini", "OpenRouter", "OpenAILegacy"];

/// The key families that have a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// OpenAI (and the legacy API).
    OpenAi,
    /// Gemini.
    Gemini,
    /// OpenRouter.
    OpenRouter,
}

/// What the user asked for in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionsAction {
    /// A provider (index into `AI_PROVIDERS`).
    Provider(usize),
    /// The API key page of the provider.
    KeyPage,
    /// A typed key.
    Key(Family, String),
    /// A model of a family (index into the shown list).
    Model(Family, usize),
    /// Load the OpenAI models.
    LoadModels,
    /// The custom base URL.
    Url(String),
    /// A reasoning effort (index).
    Reasoning(usize),
    /// A verbosity (index).
    Verbosity(usize),
    /// Region switch.
    AutoRegion(bool),
    /// Analyze switch.
    AutoAnalyze(bool),
    /// Copy switch.
    AutoCopy(bool),
    /// Test the connection.
    Test,
    /// Save and close.
    Save,
    /// Close without saving.
    Cancel,
}

/// What the window must do beyond redrawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followup {
    /// Nothing.
    Stay,
    /// Close the options window.
    Close,
}

/// The line under the test button.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Status {
    Testing,
    Loading,
    Loaded(usize),
    NoModels,
    Text(String),
}

/// A finished background job.
enum Done {
    Tested(String),
    Models(ModelsResult),
}

/// One family card as the drawing needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardView {
    /// The key field hint: dots while a key is stored.
    pub key_hint: String,
    /// The typed key (never a stored one).
    pub key_value: String,
    /// The models offered.
    pub models: Vec<String>,
    /// The chosen model.
    pub model: Option<usize>,
}

/// Everything the drawing needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionsView {
    /// The provider names.
    pub providers: Vec<String>,
    /// The chosen provider.
    pub provider: usize,
    /// The card of the chosen provider.
    pub family: Family,
    /// OpenAI card.
    pub openai: CardView,
    /// Gemini card.
    pub gemini: CardView,
    /// OpenRouter card.
    pub openrouter: CardView,
    /// The custom URL.
    pub url: String,
    /// The reasoning efforts and the chosen one.
    pub reasoning: (Vec<String>, Option<usize>),
    /// The verbosities and the chosen one.
    pub verbosity: (Vec<String>, Option<usize>),
    /// The behaviour switches.
    pub behavior: Behavior,
    /// The status line.
    pub status: Option<String>,
    /// A job runs.
    pub busy: bool,
}

/// The list with `current` kept in it (a saved model the list lacks stays selectable).
fn with_current(list: &[&str], current: &str) -> (Vec<String>, Option<usize>) {
    let mut items: Vec<String> = list.iter().map(|s| (*s).to_owned()).collect();
    // A current value the list lacks is added in front
    if !current.is_empty() && !items.iter().any(|i| i == current) {
        items.insert(0, current.to_owned());
    }
    let index = items.iter().position(|i| i == current);
    (items, index)
}

/// The state of the options window.
pub struct OptionsState {
    host: ImageToolsHost,
    options: AiOptions,
    stored: [bool; 3],
    keys: [String; 3],
    loaded: Vec<String>,
    behavior: Behavior,
    status: Option<Status>,
    busy: bool,
    ready: bool,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

impl OptionsState {
    /// A state over `host`.
    pub fn new(host: ImageToolsHost) -> Self {
        let (tx, rx) = channel();
        Self {
            host,
            options: AiOptions::default(),
            stored: [false; 3],
            keys: [String::new(), String::new(), String::new()],
            loaded: Vec::new(),
            behavior: Behavior::default(),
            status: None,
            busy: false,
            ready: false,
            tx,
            rx,
        }
    }

    /// Reads the saved options once per opening.
    pub fn sync(&mut self, open: bool) {
        // A closed window forgets typed keys so the next opening starts clean
        if !open {
            self.ready = false;
            self.keys = [String::new(), String::new(), String::new()];
            // Typed keys are cleared; nothing else to read
            return;
        }
        // Already read for this opening
        if self.ready {
            return;
        }
        let view = self.host.deps().analysis.view();
        self.options = view.options;
        self.stored = [view.keys.openai, view.keys.gemini, view.keys.openrouter];
        self.behavior = self.host.hub().behavior();
        self.loaded.clear();
        self.status = None;
        self.ready = true;
    }

    /// A job runs.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// The index of a family.
    fn slot(family: Family) -> usize {
        // The three families map onto the three key slots
        match family {
            Family::OpenAi => 0,
            Family::Gemini => 1,
            Family::OpenRouter => 2,
        }
    }

    /// The card of a family.
    fn card(&self, family: Family, list: &[&str], current: &str) -> CardView {
        // A card shows its key state, its model list and the chosen model
        let (models, model) = with_current(list, current);
        let slot = Self::slot(family);
        CardView {
            // A stored key shows as dots in the hint, never its value
            key_hint: if self.stored[slot] {
                "●●●●●●●●".to_owned()
            } else {
                String::new()
            },
            key_value: self.keys[slot].clone(),
            models,
            model,
        }
    }

    /// What the drawing needs.
    pub fn view(&self, i18n: &I18n) -> OptionsView {
        let o = &self.options;
        // A loaded list replaces the suggestions of the OpenAI family
        let loaded: Vec<&str> = self.loaded.iter().map(String::as_str).collect();
        // A loaded list replaces the suggestions of the OpenAI family
        let openai_list: &[&str] = if self.loaded.is_empty() {
            suggested_models(AiProvider::OpenAi)
        } else {
            &loaded
        };
        // Each status becomes one line of text
        let status = self.status.as_ref().map(|s| match s {
            Status::Testing => i18n.tr("aio-testing"),
            Status::Loading => i18n.tr("aio-loading"),
            Status::Loaded(n) => i18n.tr_args(
                "aio-loaded",
                &[("count", MessageArg::Int(i64::try_from(*n).unwrap_or(0)))],
                None,
            ),
            Status::NoModels => i18n.tr("aio-none"),
            Status::Text(t) => t.clone(),
        });
        OptionsView {
            providers: PROVIDER_NAMES.iter().map(|p| (*p).to_owned()).collect(),
            provider: AI_PROVIDERS.iter().position(|p| *p == o.provider).unwrap_or(0),
            // The legacy OpenAI API shares the OpenAI card
            family: match o.provider {
                AiProvider::Gemini => Family::Gemini,
                AiProvider::OpenRouter => Family::OpenRouter,
                AiProvider::OpenAi | AiProvider::OpenAiLegacy => Family::OpenAi,
            },
            openai: self.card(Family::OpenAi, openai_list, &o.openai_model),
            gemini: self.card(
                Family::Gemini,
                suggested_models(AiProvider::Gemini),
                &o.gemini_model,
            ),
            openrouter: self.card(
                Family::OpenRouter,
                suggested_models(AiProvider::OpenRouter),
                &o.openrouter_model,
            ),
            url: o.openai_custom_url.clone().unwrap_or_default(),
            reasoning: with_current(
                &OPENAI_REASONING_EFFORTS,
                o.openai_reasoning_effort.as_deref().unwrap_or(""),
            ),
            verbosity: with_current(&OPENAI_VERBOSITIES, &o.openai_verbosity),
            behavior: self.behavior,
            status,
            busy: self.busy,
        }
    }

    /// The typed key updates: only keys the user typed are sent.
    fn updates(&self) -> KeyUpdates {
        let typed = |slot: usize| Some(self.keys[slot].clone()).filter(|k| !k.is_empty());
        KeyUpdates {
            openai: typed(0),
            gemini: typed(1),
            openrouter: typed(2),
        }
    }

    /// Applies one action.
    pub fn apply(&mut self, action: OptionsAction) -> Followup {
        // Each action edits the working copy or starts a job
        match action {
            OptionsAction::Provider(i) => {
                // A provider index outside the list changes nothing
                if let Some(p) = AI_PROVIDERS.get(i) {
                    self.options.provider = *p;
                }
            }
            OptionsAction::KeyPage => self.host.io().open_url(api_key_page(self.options.provider)),
            OptionsAction::Key(family, text) => self.keys[Self::slot(family)] = text,
            OptionsAction::Model(family, i) => self.choose_model(family, i),
            OptionsAction::LoadModels => self.load_models(),
            OptionsAction::Url(text) => {
                self.options.openai_custom_url = Some(text).filter(|t| !t.is_empty());
            }
            OptionsAction::Reasoning(i) => {
                self.options.openai_reasoning_effort =
                    OPENAI_REASONING_EFFORTS.get(i).map(|s| (*s).to_owned());
            }
            OptionsAction::Verbosity(i) => {
                // A verbosity outside the list keeps the current one
                if let Some(v) = OPENAI_VERBOSITIES.get(i) {
                    self.options.openai_verbosity = (*v).to_owned();
                }
            }
            OptionsAction::AutoRegion(on) => self.set_behavior(|b| b.auto_region = on),
            OptionsAction::AutoAnalyze(on) => self.set_behavior(|b| b.auto_analyze = on),
            OptionsAction::AutoCopy(on) => self.set_behavior(|b| b.auto_copy = on),
            OptionsAction::Test => self.test(),
            OptionsAction::Save => {
                self.save();
                // Save closes the window after storing
                return Followup::Close;
            }
            // Cancel closes without storing
            OptionsAction::Cancel => return Followup::Close,
        }
        Followup::Stay
    }

    /// Changes one switch; it takes effect at once (the original keeps them in the task settings).
    fn set_behavior(&mut self, change: impl FnOnce(&mut Behavior)) {
        change(&mut self.behavior);
        self.host.hub().set_behavior(self.behavior);
    }

    /// Picks a model of a family from the list the card shows.
    fn choose_model(&mut self, family: Family, index: usize) {
        let view = self.view_lists();
        // Each family writes its own model field
        match family {
            Family::OpenAi => self.options.openai_model = view.0.get(index).cloned().unwrap_or_default(),
            Family::Gemini => self.options.gemini_model = view.1.get(index).cloned().unwrap_or_default(),
            Family::OpenRouter => {
                self.options.openrouter_model = view.2.get(index).cloned().unwrap_or_default()
            }
        }
    }

    /// The three model lists as shown.
    fn view_lists(&self) -> (Vec<String>, Vec<String>, Vec<String>) {
        // The OpenAI list is the loaded one when a load happened
        let loaded: Vec<&str> = self.loaded.iter().map(String::as_str).collect();
        // A loaded list replaces the suggestions of the OpenAI family
        let openai: &[&str] = if self.loaded.is_empty() {
            suggested_models(AiProvider::OpenAi)
        } else {
            &loaded
        };
        (
            with_current(openai, &self.options.openai_model).0,
            with_current(suggested_models(AiProvider::Gemini), &self.options.gemini_model).0,
            with_current(
                suggested_models(AiProvider::OpenRouter),
                &self.options.openrouter_model,
            )
            .0,
        )
    }

    /// Runs the connection test on a worker thread.
    fn test(&mut self) {
        // One job at a time
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = Some(Status::Testing);
        let (host, tx) = (self.host.clone(), self.tx.clone());
        let (options, keys) = (self.options.clone(), self.updates());
        std::thread::spawn(move || {
            let result = host.deps().analysis.test_connection(&options, &keys);
            let _ = tx.send(Done::Tested(result.message));
            // The window repaints to show the outcome
            host.hub().wake();
        });
    }

    /// Loads the model ids on a worker thread.
    fn load_models(&mut self) {
        // One job at a time
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = Some(Status::Loading);
        let (host, tx) = (self.host.clone(), self.tx.clone());
        let (options, keys) = (self.options.clone(), self.updates());
        std::thread::spawn(move || {
            let result = host.deps().analysis.load_models(&options, &keys);
            let _ = tx.send(Done::Models(result));
            // The window repaints to show the list
            host.hub().wake();
        });
    }

    /// Saves the options and only the typed keys.
    fn save(&mut self) {
        let keys = self.updates();
        let view = self.host.deps().analysis.save(self.options.clone(), &keys);
        self.options = view.options;
        self.stored = [view.keys.openai, view.keys.gemini, view.keys.openrouter];
    }

    /// Takes the finished jobs.
    pub fn poll(&mut self) {
        // Every finished job updates the status line
        while let Ok(done) = self.rx.try_recv() {
            self.busy = false;
            // A test reports its message, a load replaces the list
            match done {
                Done::Tested(message) => self.status = Some(Status::Text(message)),
                Done::Models(result) => self.take_models(result),
            }
        }
    }

    /// A model list: replaces the suggestions and keeps the model valid.
    fn take_models(&mut self, result: ModelsResult) {
        // A failure shows its message, an empty list says so, a list replaces the suggestions
        match result {
            ModelsResult::Failed { message } => self.status = Some(Status::Text(message)),
            ModelsResult::Loaded(list) if list.is_empty() => self.status = Some(Status::NoModels),
            ModelsResult::Loaded(list) => {
                self.status = Some(Status::Loaded(list.len()));
                // The chosen model must stay in the list
                if !list.contains(&self.options.openai_model)
                    && let Some(first) = list.first()
                {
                    self.options.openai_model = first.clone();
                }
                self.loaded = list;
            }
        }
    }
}
