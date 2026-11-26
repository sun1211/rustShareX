//! Newtonsoft-compatible JSON conventions: the tree, tolerant reader, indented writer, lenient enums, DPAPI markers
//! and `$type` names that let ShareX settings files round-trip without losing unknown data.
//!
//! Original: `HelpersLib/Settings/*` (`SettingsBase`, `SafeStringEnumConverter`, `KnownTypesSerializationBinder`,
//! `DPAPIEncryptedStringValueProvider`).
//! Ported from: `$TS packages/core/src/formats/sharex-json/`.
#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

mod bridge;
mod enums;
mod error;
mod limits;
mod read;
mod secret;
mod type_names;
mod value;
mod write;

pub use bridge::{from_value, to_value};
pub use enums::{EnumField, EnumRead, KnownOrRaw, NamedEnum, read_enum, set_enum, write_enum};
pub use error::{JsonError, Syntax};
pub use limits::{MAX_DEPTH, MAX_FILE_BYTES, MAX_STRING_BYTES};
pub use read::read_json;
pub use secret::{DPAPI_TAG, StoredSecret, classify_secret, write_secret};
pub use type_names::{TypeNameRegistry, bare_type_name};
pub use value::{Number, Object, Value};
pub use write::{Eol, WriteOptions, write_json};
