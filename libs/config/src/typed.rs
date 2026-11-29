//! Typed access to the settings: serde structs over the schema, an order-keeping map for dictionaries and the helpers
//! that read a class leniently into a struct.
//!
//! Original: the `[JsonProperty]` classes of ShareX. Ported from: `$TS packages/core/src/domain/models/*` (ADR 0005).
//! The structs live in `typed_generated.rs` (`cargo xtask gen-config`): one per class, fields in the original's key
//! order, unknown keys kept in `extra`, plain enums as [`sx_sharex_json::KnownOrRaw`], `[Flags]` enums as their names.

use crate::codec::{decode_text, default_value};
use crate::error::ConfigError;
use serde::de::{DeserializeOwned, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use sx_sharex_json::{Value, WriteOptions, from_value, to_value, write_json};

pub use crate::typed_generated::{enums, *};

/// A settings class with a typed struct.
pub trait Config: Serialize + DeserializeOwned {
    /// The class name in the schema.
    const CLASS: &'static str;
}

/// A JSON object whose entries keep their order (a `Dictionary<string, T>` of the original).
#[derive(Clone, Debug, PartialEq)]
pub struct Map<T>(pub Vec<(String, T)>);

impl<T> Default for Map<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: Serialize> Serialize for Map<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(key, value)| (key, value)))
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Map<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Collects the entries in the order they arrive.
        struct EntryVisitor<T>(std::marker::PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for EntryVisitor<T> {
            type Value = Map<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Map<T>, A::Error> {
                let mut entries = Vec::new();
                // Entries arrive in file order
                while let Some(entry) = access.next_entry::<String, T>()? {
                    entries.push(entry);
                }
                Ok(Map(entries))
            }
        }

        deserializer.deserialize_map(EntryVisitor(std::marker::PhantomData))
    }
}

/// A key that may be missing or `null`: all three states round-trip, so reading and writing never adds or drops a key.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Slot<T> {
    /// The key is not in the file.
    #[default]
    Missing,
    /// The key is `null`.
    Null,
    /// The key has a value.
    Value(T),
}

impl<T> Slot<T> {
    /// True when the key is not in the file (it is then not written).
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }

    /// The value, when there is one.
    pub fn value(&self) -> Option<&T> {
        // Only the third state carries a value
        match self {
            Self::Value(value) => Some(value),
            Self::Missing | Self::Null => None,
        }
    }
}

impl<T: Serialize> Serialize for Slot<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Missing is skipped by the struct; here it can only be written as null
        match self {
            Self::Value(value) => value.serialize(serializer),
            Self::Missing | Self::Null => serializer.serialize_unit(),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Slot<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // `null` is its own state; anything else is the value
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Self::Value(value),
            None => Self::Null,
        })
    }
}

/// Reads settings text leniently (wrong types fall back to the defaults) into the typed struct of its class.
pub fn decode<T: Config>(text: &str) -> Result<T, ConfigError> {
    let decoded = decode_text(T::CLASS, text)?;
    from_value(&decoded.value).map_err(|error| ConfigError::Typed(error.to_string()))
}

/// The struct with the effective defaults of the original's constructors.
pub fn defaults<T: Config>() -> Result<T, ConfigError> {
    from_value(&default_value(T::CLASS)?).map_err(|error| ConfigError::Typed(error.to_string()))
}

/// The tree of a typed struct (struct field order, then the unknown keys).
pub fn encode<T: Config>(config: &T) -> Result<Value, ConfigError> {
    to_value(config).map_err(|error| ConfigError::Typed(error.to_string()))
}

/// Canonical JSON text of a tree, for comparisons.
fn canonical(value: &Value) -> Option<String> {
    write_json(value, WriteOptions::default()).ok()
}

/// `Some(class)` when the typed defaults of `T` do not write back as the schema defaults.
pub fn check_defaults<T: Config>() -> Option<&'static str> {
    let schema = default_value(T::CLASS).ok().and_then(|v| canonical(&v));
    let typed = defaults::<T>()
        .ok()
        .and_then(|t| encode(&t).ok())
        .and_then(|v| canonical(&v));
    // Equal canonical text means the struct loses and adds nothing
    if schema.is_some() && schema == typed {
        None
    } else {
        Some(T::CLASS)
    }
}
