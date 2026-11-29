//! Actions toolbar, its editor and the quick task editor (R9-07).

pub mod controller;
pub mod feature;
pub mod services;
#[cfg(feature = "ui")]
pub mod ui;

pub use feature::ActionsToolbarFeature;
pub use services::{HubHost, OptionsPatch, QuickTaskServices, ToolbarHub, ToolbarServices};

/// English strings of the toolbar windows.
pub const TOOLBAR_EN: &str = include_str!("../i18n/en.ftl");
