//! The Studio: opens a raw recording in the editor, shows it as a scene and exports it.
//!
//! Original: none (deviation X19, plan v8, ADR 0025).
#![forbid(unsafe_code)]

pub mod camera;
pub mod commands;
pub mod controls;
pub mod crop_model;
pub mod decode;
mod draw_frames;
pub mod edit;
pub mod export;
pub mod export_choices;
pub mod files;
pub mod gif;
pub mod hub;
pub mod hud_model;
pub mod insert;
pub mod jobs;
pub mod kept;
pub mod library;
pub mod library_model;
pub mod open;
mod playback_sound;
pub mod presets;
pub mod project;
mod recordly_sound;
pub mod scene;
pub mod selection;
pub mod separate;
pub mod shortcuts;
pub mod speech;
pub mod speech_job;
pub mod timeline;
pub mod timeline_model;
mod tool;
#[cfg(feature = "ui")]
pub mod ui;
pub mod waveform;
pub mod webcam_track;

pub use commands::{HudState, StudioState, StudioStatus, Tool};

use commands::{Desktop, StudioEnv};
use export_choices::{ChoiceStore, EXPORT_FILE};
use hub::StudioHub;
use kept::Kept;
use library::{LIBRARY_FILE, LibraryEnv, STILLS};
use presets::{PRESETS_FILE, PresetStore};
use project::PROJECTS;
use shortcuts::SHORTCUTS_FILE;
use speech::SpeechTools;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_hotkeys_model::EditorShortcuts;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};

/// The strings of the Studio windows (Fluent).
pub const STUDIO_EN: &str = include_str!("../i18n/en.ftl");

/// The feature.
pub struct Studio {
    hub: Arc<StudioHub>,
    presets: PresetStore,
    shortcuts: Kept<EditorShortcuts>,
    choices: ChoiceStore,
    desktop: Option<Desktop>,
    projects: Option<PathBuf>,
    library: LibraryEnv,
    speech: Option<SpeechTools>,
}

impl Studio {
    /// The Studio over a hub the window shares.
    pub fn new(hub: Arc<StudioHub>) -> Self {
        Self {
            hub,
            presets: PresetStore::default(),
            shortcuts: Kept::default(),
            choices: Kept::default(),
            desktop: None,
            projects: None,
            library: LibraryEnv::default(),
            speech: None,
        }
    }

    /// Lets the Studio ask for files and open pages.
    #[must_use]
    pub fn with_desktop(mut self, desktop: Desktop) -> Self {
        self.desktop = Some(desktop);
        self
    }

    /// Keeps the style presets, the keys and the projects in the personal folder.
    #[must_use]
    pub fn with_personal_folder(mut self, folder: &Path) -> Self {
        // Each kind has a file of its own
        self.presets = PresetStore::new(folder.join(PRESETS_FILE));
        self.shortcuts = Kept::new(folder.join(SHORTCUTS_FILE));
        self.choices = Kept::new(folder.join(EXPORT_FILE));
        self.projects = Some(folder.join(PROJECTS));
        self.library.shelf = Kept::new(folder.join(LIBRARY_FILE));
        self.library.stills = Some(folder.join(STILLS));
        self
    }

    /// Makes captions from speech with this engine.
    #[must_use]
    pub fn with_speech(mut self, tools: SpeechTools) -> Self {
        self.speech = Some(tools);
        self
    }

    /// Shows the recordings of this folder.
    #[must_use]
    pub fn with_recordings(mut self, folder: PathBuf) -> Self {
        self.library.recordings = Some(folder);
        self
    }
}

impl Feature for Studio {
    fn id(&self) -> &'static str {
        "studio"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The environment and the state first, the commands read both
        let kept = (self.presets.clone(), self.shortcuts.clone(), self.choices.clone());
        let desktop = (self.desktop.clone(), self.projects.clone(), self.library.clone());
        let mut env = StudioEnv::new(Arc::clone(&self.hub), kept, desktop);
        env.speech.clone_from(&self.speech);
        ins.slice(false, env)?;
        ins.slice(true, StudioState::default())?;
        // Every module brings its own
        commands::install(ins)?;
        edit::install(ins)?;
        selection::install(ins)?;
        insert::install(ins)?;
        files::install(ins)?;
        separate::install(ins)?;
        presets::install(ins)?;
        project::install(ins)?;
        shortcuts::install(ins)?;
        export_choices::install(ins)?;
        library::install(ins)?;
        speech_job::install(ins)?;
        jobs::install(ins)
    }
}
