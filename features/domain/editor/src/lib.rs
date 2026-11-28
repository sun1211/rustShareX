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
pub mod background;
pub mod canvas;
pub mod colors;
pub mod composite;
pub mod context_menu;
pub mod cursor_glyphs;
pub mod customization;
pub mod effects_browser;
pub mod emoji;
pub mod feature;
pub mod host;
pub mod hub;
pub mod insert_image;
pub mod keys;
pub mod operations;
pub mod option_bar;
pub mod options_io;
pub mod overlay;
pub mod session;
pub mod start;
pub mod state;
pub mod text_measure;
pub mod toolbar;
pub mod viewport;

pub use feature::Editor;
pub use hub::EditorHub;
