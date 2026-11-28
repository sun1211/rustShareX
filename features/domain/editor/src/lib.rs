//! The `editor` feature: the editor window (S-ED-01), plan R6-01.
//!
//! Original: `ImageEditorForm` (canvas, zoom and pan, keyboard, context menu). Ported from:
//! `$TS packages/ui-dom/src/editor/*`. Pure functions first; the egui view models and `render_*` functions are in `ui`.
#![forbid(unsafe_code)]

/// The English catalog; the host adds it to the translator under the feature name `editor`.
pub const EDITOR_EN: &str = include_str!("../i18n/en.ftl");
#[cfg(feature = "ui")]
pub mod ui;

pub mod annotation_clipboard;
pub mod canvas;
pub mod composite;
pub mod context_menu;
pub mod keys;
pub mod session;
pub mod state;
pub mod text_measure;
pub mod viewport;
