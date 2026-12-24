//! The Studio: opens a raw recording in the editor, shows it as a scene and exports it.
//!
//! Original: none (deviation X19, plan v8, ADR 0025).
#![forbid(unsafe_code)]

pub mod commands;
pub mod decode;
pub mod export;
pub mod hub;
pub mod jobs;
pub mod open;
pub mod timeline;
#[cfg(feature = "ui")]
pub mod ui;

pub use commands::{StudioState, StudioStatus, Tool};

use commands::StudioEnv;
use hub::StudioHub;
use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};

/// The strings of the Studio windows (Fluent).
pub const STUDIO_EN: &str = include_str!("../i18n/en.ftl");

/// The feature.
pub struct Studio {
    hub: Arc<StudioHub>,
}

impl Studio {
    /// The Studio over a hub the window shares.
    pub fn new(hub: Arc<StudioHub>) -> Self {
        Self { hub }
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
        ins.slice(false, StudioEnv::new(Arc::clone(&self.hub)))?;
        ins.slice(true, StudioState::default())?;
        commands::install(ins)?;
        jobs::install(ins)
    }
}
