//! Settings schema and logic (R2-02 ApplicationConfig; R2-03 TaskSettings and R2-04 workflows build on it).
//!
//! The schema tables in [`generated`] are written by `cargo xtask gen-config` from the settings reference; the
//! lenient reader in [`codec`] interprets them over the ordered JSON tree of `sx-sharex-json`.
//!
//! Original: `ApplicationConfig.cs`, `SettingsBase.cs`, `SettingManager.cs`. Ported from: `$TS packages/core/src/domain/models/`
//! and `$TS packages/core/src/features/settings/`.
#![forbid(unsafe_code)]

pub mod application;
pub mod codec;
pub mod deviations;
pub mod error;
// Generated tables keep the layout the generator writes; `cargo xtask gen-config --check` guards them.
#[rustfmt::skip]
pub mod generated;
pub mod backup;
pub mod import_report;
pub mod migrations;
pub mod paths;
pub mod platform;
pub mod runtime_apply;
pub mod schema;
pub mod task;
pub mod typed;
#[rustfmt::skip]
#[allow(missing_docs)]
mod typed_generated;
pub mod uploaders;
pub mod versions;
pub mod workflows;

pub use codec::{Decoded, Issue, Reason, decode_class, decode_text, default_value, encode_text};
pub use error::ConfigError;
pub use schema::{Class, Def, EnumDef, Field, Ty};

/// The settings class of that name.
pub fn class(name: &str) -> Option<&'static Class> {
    // A linear scan: there are 76 classes and lookups are rare
    generated::CLASSES.iter().find(|class| class.name == name)
}

/// The enum of that name.
pub fn enum_def(name: &str) -> Option<&'static EnumDef> {
    generated::ENUMS.iter().find(|def| def.name == name)
}
