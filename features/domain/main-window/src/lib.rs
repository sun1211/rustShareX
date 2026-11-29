//! The `main-window` feature: the logic behind the main window (S-SHELL-01), plan R5-09.
//!
//! Original: `MainWindow` (selection, keyboard shortcuts, thumbnail tiles, theme toggle). Ported from:
//! `$TS packages/ui-dom/src/main-window/{selection,shortcuts,tiles,title-bar,main-window}.ts(x)`. Pure functions only;
//! the egui layout, the viewport registration and the controller are the remaining pieces of the card.
#![forbid(unsafe_code)]

/// The English catalog; the host adds it to the translator under the feature name `main-window`.
pub const MAIN_WINDOW_EN: &str = include_str!("../i18n/en.ftl");

pub mod selection;
pub mod shortcuts;
pub mod task_menu;
pub mod theme;
pub mod tiles;
#[cfg(feature = "ui")]
pub mod ui;

use sx_kernel::{Feature, FeatureKind, InstallError, Installer};

/// The main-window feature: declares the `main` viewport (S-SHELL-01).
pub struct MainWindowFeature;

impl Feature for MainWindowFeature {
    fn id(&self) -> &'static str {
        "main-window"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The shell opens the window by this declaration
        ins.contribute(
            "main",
            sx_contracts::contrib::viewport::ViewportDecl {
                id: "main",
                title_key: "main.title",
                default_size: (1000, 700),
            },
        )
    }
}
