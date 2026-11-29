//! The desktop side of "Analyze image": the job and the after-capture step hand over a picture, the window drives the
//! analysis through this host, and the options window edits providers and keys.
//!
//! Original: `AnalyzeImageViewModel`. Ported from: `$TS apps/desktop/src/main/analyze-host.ts`. Images are sent to a
//! provider only when the window calls [`AnalyzeHost::analyze`], which the user triggers.

use std::cell::RefCell;
use sx_tools_data::analyze_image::{
    AiOptions, AiProvider, AnalysisOptionsView, AnalysisResult, ConnectionResult, ImageAnalysisService,
    KeyUpdates, ModelsResult, api_key_page,
};

/// The analysis service as the host needs it.
pub trait Analysis {
    /// The options and which keys exist.
    fn view(&self) -> AnalysisOptionsView;
    /// Saves options and keys.
    fn save(&self, options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView;
    /// Remembers the prompt.
    fn set_prompt(&self, prompt: &str);
    /// Sends the picture to the provider.
    fn analyze(&self, image: &[u8], prompt: &str) -> AnalysisResult;
    /// The connection test of the options window; an adapter without a network says so.
    fn test_connection(&self, _options: &AiOptions, _keys: &KeyUpdates) -> ConnectionResult {
        ConnectionResult {
            ok: false,
            message: "Connection test is not available.".into(),
        }
    }
    /// Loads the model ids of the OpenAI family; an adapter without a network says so.
    fn load_models(&self, _options: &AiOptions, _keys: &KeyUpdates) -> ModelsResult {
        ModelsResult::Failed {
            message: "Model list is not available.".into(),
        }
    }
}

impl Analysis for ImageAnalysisService<'_> {
    fn view(&self) -> AnalysisOptionsView {
        ImageAnalysisService::view(self)
    }
    fn save(&self, options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView {
        ImageAnalysisService::save(self, options, keys)
    }
    fn set_prompt(&self, prompt: &str) {
        ImageAnalysisService::set_prompt(self, prompt);
    }
    fn analyze(&self, image: &[u8], prompt: &str) -> AnalysisResult {
        ImageAnalysisService::analyze(self, image, prompt)
    }
    fn test_connection(&self, options: &AiOptions, keys: &KeyUpdates) -> ConnectionResult {
        ImageAnalysisService::test_connection(self, options, keys)
    }
    fn load_models(&self, options: &AiOptions, keys: &KeyUpdates) -> ModelsResult {
        ImageAnalysisService::load_models(self, options, keys)
    }
}

/// The desktop services the host needs.
pub trait AnalyzeEnv {
    /// A region picked in the overlay as PNG; `None` when cancelled.
    fn region_png(&self) -> Option<Vec<u8>>;
    /// The picture dialog; `None` when cancelled.
    fn pick_image(&self) -> Option<String>;
    /// Reads a file; `None` when unreadable.
    fn read_file(&self, path: &str) -> Option<Vec<u8>>;
    /// The file name of a path.
    fn basename(&self, path: &str) -> String;
    /// Opens the Analyze image window.
    fn open_window(&self);
    /// Closes the options window.
    fn close_options_window(&self);
    /// Opens a page in the browser.
    fn open_url(&self, url: &str);
    /// Puts text on the clipboard.
    fn copy_text(&self, text: &str);
    /// Plays the task-completed sound.
    fn play_sound(&self);
}

/// What the window shows when it opens.
#[derive(Clone, Debug, PartialEq)]
pub struct AnalyzeSession {
    /// The picture, `None` when there is none yet.
    pub png: Option<Vec<u8>>,
    /// The file name; `None` for a captured region (the window shows "Captured region").
    pub name: Option<String>,
    /// The options view.
    pub options: AnalysisOptionsView,
}

/// The host of the Analyze image window.
pub struct AnalyzeHost<'a> {
    analysis: &'a dyn Analysis,
    env: &'a dyn AnalyzeEnv,
    /// The current picture and its name.
    picture: RefCell<(Option<Vec<u8>>, Option<String>)>,
}

impl<'a> AnalyzeHost<'a> {
    /// A host over the analysis service and the desktop.
    pub fn new(analysis: &'a dyn Analysis, env: &'a dyn AnalyzeEnv) -> Self {
        Self {
            analysis,
            env,
            picture: RefCell::new((None, None)),
        }
    }

    /// Opens the window on a picture (and a file name when it came from a file).
    pub fn start(&self, png: Option<Vec<u8>>, name: Option<&str>) {
        *self.picture.borrow_mut() = (png, name.map(str::to_owned));
        self.env.open_window();
    }

    /// Opens the window on a file; an unreadable file opens it empty so the user can choose another.
    pub fn start_from_file(&self, path: &str) {
        let bytes = self.env.read_file(path);
        let name = bytes.as_ref().map(|_| self.env.basename(path));
        self.start(bytes, name.as_deref());
    }

    /// The picture, its name and the options.
    pub fn session(&self) -> AnalyzeSession {
        let (png, name) = self.picture.borrow().clone();
        AnalyzeSession {
            png,
            name,
            options: self.analysis.view(),
        }
    }

    /// Picks a region; a cancelled selection keeps the current picture.
    pub fn select_region(&self) -> Option<Vec<u8>> {
        let region = self.env.region_png()?;
        *self.picture.borrow_mut() = (Some(region.clone()), None);
        Some(region)
    }

    /// Picks an image file; a cancelled dialog or an unreadable file keeps the current picture.
    pub fn select_image(&self) -> Option<Vec<u8>> {
        let path = self.env.pick_image()?;
        let bytes = self.env.read_file(&path)?;
        *self.picture.borrow_mut() = (Some(bytes.clone()), Some(self.env.basename(&path)));
        Some(bytes)
    }

    /// Sends the picture with the prompt; the prompt is remembered either way.
    pub fn analyze(&self, prompt: &str) -> AnalysisResult {
        self.analysis.set_prompt(prompt);
        let png = self.picture.borrow().0.clone();
        // No picture, nothing to send
        match png {
            Some(image) => self.analysis.analyze(&image, prompt),
            None => AnalysisResult::Failed {
                message: "Select or drop an image first.".to_owned(),
            },
        }
    }

    /// The answer is shown: copies it when asked and plays the sound.
    pub fn done(&self, text: &str, copy: bool) {
        // Auto copy puts a non-empty answer on the clipboard
        if copy && !text.is_empty() {
            self.env.copy_text(text);
        }
        self.env.play_sound();
    }

    /// Opens the page where `provider` hands out keys; an unknown provider gets the OpenAI page.
    pub fn open_key_page(&self, provider: &str) {
        // The window passes the provider's name
        let known = match provider {
            "Gemini" => AiProvider::Gemini,
            "OpenRouter" => AiProvider::OpenRouter,
            "OpenAILegacy" => AiProvider::OpenAiLegacy,
            _ => AiProvider::OpenAi,
        };
        self.env.open_url(api_key_page(known));
    }

    /// Saves the options and keys and closes the options window.
    pub fn save_options(&self, options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView {
        let view = self.analysis.save(options, keys);
        self.env.close_options_window();
        view
    }
}
