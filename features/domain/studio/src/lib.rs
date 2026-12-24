//! The Studio: opens a raw recording in the editor, shows it as a scene and exports it.
//!
//! Original: none (deviation X19, plan v8, ADR 0025).
#![forbid(unsafe_code)]

pub mod camera;
pub mod commands;
pub mod controls;
pub mod crop_model;
pub mod decode;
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
pub mod open;
pub mod presets;
pub mod project;
pub mod scene;
pub mod selection;
pub mod separate;
pub mod shortcuts;
pub mod timeline;
pub mod timeline_model;
#[cfg(feature = "ui")]
pub mod ui;
pub mod waveform;
pub mod webcam_track;

pub use commands::{HudState, StudioState, StudioStatus, Tool};

use commands::{Desktop, StudioEnv};
use export_choices::{ChoiceStore, EXPORT_FILE};
use hub::StudioHub;
use kept::Kept;
use presets::{PRESETS_FILE, PresetStore};
use project::PROJECTS;
use shortcuts::SHORTCUTS_FILE;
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
        let desktop = (self.desktop.clone(), self.projects.clone());
        let env = StudioEnv::new(Arc::clone(&self.hub), kept, desktop);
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
        jobs::install(ins)
    }
}
