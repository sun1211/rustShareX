//! The directory indexer tool (original `Indexer` and `DirectoryIndexerViewModel`): scan a folder, render it as HTML,
//! text, XML or JSON, and save or upload the result. The scanning and rendering are pure (`sx_tools_data::indexer`);
//! this service owns the settings, the optional custom CSS and the hand-over.
//! Ported from: `$TS packages/core/src/services/indexer-service.ts`.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use sx_platform::fs::FileSystem;
use sx_tools_data::indexer::{
    IndexerSettings, IndexerSource, RenderOptions, folder_name_of, indexer_file_extension, render_index,
    scan_folder,
};

/// What the service takes from the host besides files.
pub trait IndexEnv: Send + Sync {
    /// The current instant in epoch milliseconds (printed in the footer).
    fn now_ms(&self) -> i64;
    /// Hands generated text to the upload pipeline as a file with this extension.
    fn upload_text(&self, text: &str, extension: &str);
}

/// A listing source that can be shared between threads.
pub trait SharedSource: IndexerSource + Send + Sync {}

impl<T: IndexerSource + Send + Sync> SharedSource for T {}

/// Where the indexer options are kept: in memory for a headless run, in the settings document in the app.
pub trait IndexerSettingsStore: Send + Sync {
    /// The saved options.
    fn get(&self) -> IndexerSettings;
    /// Replaces the saved options.
    fn set(&self, settings: IndexerSettings);
}

/// The options kept for the session only.
struct MemorySettings(Mutex<IndexerSettings>);

impl IndexerSettingsStore for MemorySettings {
    fn get(&self) -> IndexerSettings {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set(&self, settings: IndexerSettings) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = settings;
    }
}

/// The outcome of indexing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexResult {
    /// The index text, its file extension and the default file name.
    Done {
        /// The rendered text.
        text: String,
        /// `html`, `txt`, `xml` or `json`.
        extension: String,
        /// `Index for <folder>`.
        default_name: String,
    },
    /// Why nothing was made.
    Failed(String),
}

/// The indexer over files, a listing source and the host.
#[derive(Clone)]
pub struct IndexerService {
    fs: Arc<dyn FileSystem>,
    source: Arc<dyn SharedSource>,
    env: Arc<dyn IndexEnv>,
    settings: Arc<dyn IndexerSettingsStore>,
}

impl IndexerService {
    /// A service with the default settings.
    pub fn new(fs: Arc<dyn FileSystem>, source: Arc<dyn SharedSource>, env: Arc<dyn IndexEnv>) -> Self {
        Self {
            fs,
            source,
            env,
            settings: Arc::new(MemorySettings(Mutex::new(IndexerSettings::default()))),
        }
    }

    /// The same service keeping its options in `store` (the app's settings document) instead of in memory.
    #[must_use]
    pub fn with_store(mut self, store: Arc<dyn IndexerSettingsStore>) -> Self {
        self.settings = store;
        self
    }

    /// The current settings.
    pub fn settings(&self) -> IndexerSettings {
        self.settings.get()
    }

    /// Replaces the settings.
    pub fn save_settings(&self, settings: IndexerSettings) {
        self.settings.set(settings);
    }

    /// Scans a folder and renders the index with `over` or the current settings.
    pub fn generate(&self, folder: &str, over: Option<&IndexerSettings>) -> IndexResult {
        let settings = over.cloned().unwrap_or_else(|| self.settings());
        let missing = || IndexResult::Failed("The folder could not be found.".to_owned());
        // An empty or missing folder cannot be indexed
        if folder.trim().is_empty() || !self.fs.stat(Path::new(folder)).is_ok_and(|s| s.is_dir) {
            return missing();
        }
        // The custom CSS is read here so the renderer stays pure; an unreadable file means the default style
        let custom_css = (settings.use_custom_css_file && !settings.custom_css_file_path.is_empty())
            .then(|| self.fs.read(Path::new(&settings.custom_css_file_path)).ok())
            .flatten()
            .map(|b| String::from_utf8_lossy(&b).into_owned());
        let root = scan_folder(self.source.as_ref(), folder, &settings);
        let options = RenderOptions {
            now: self.env.now_ms(),
            custom_css,
            input_path: Some(folder.to_owned()),
            separator: Some(std::path::MAIN_SEPARATOR),
            ..RenderOptions::default()
        };
        IndexResult::Done {
            text: render_index(&root, &settings, &options),
            extension: indexer_file_extension(&settings.output).to_owned(),
            default_name: format!("Index for {}", folder_name_of(folder)),
        }
    }

    /// Writes generated text to a file the user chose.
    pub fn save(&self, text: &str, path: &str) -> bool {
        self.fs
            .write_atomic(Path::new(path), text.as_bytes(), false)
            .is_ok()
    }

    /// Hands generated text to the upload pipeline.
    pub fn upload(&self, text: &str, extension: &str) {
        self.env.upload_text(text, extension);
    }

    /// The text and extension the upload tasks expect for the `IndexFolder` job and clipboard folder paths.
    pub fn index_folder(&self, folder: &str) -> Option<(String, String)> {
        // A failure has nothing to hand over
        match self.generate(folder, None) {
            IndexResult::Done { text, extension, .. } => Some((text, extension)),
            IndexResult::Failed(_) => None,
        }
    }
}
