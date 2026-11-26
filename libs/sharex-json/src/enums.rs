//! Lenient enum fields (Original: `SafeStringEnumConverter`).
//!
//! An unknown name reads as the schema default at runtime, but the raw string is kept and written back unchanged
//! until the user changes the field, so values from a newer ShareX (or destinations dropped under D9) are never lost.
//!
//! Ported from: `$TS packages/core/src/formats/sharex-json/enum.ts`.

use crate::value::Value;
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use std::fmt;

/// An enum with the names (and numeric values) it has in the original's JSON.
pub trait NamedEnum: Copy + 'static {
    /// Every member: JSON name, numeric value, member. Declaration order.
    const MEMBERS: &'static [(&'static str, i64, Self)];

    /// The JSON name of this member.
    fn name(self) -> &'static str;
}

/// Finds a member by name, ignoring case (Newtonsoft's enum parsing is case-insensitive).
fn find_by_name<T: NamedEnum>(stored: &str) -> Option<T> {
    T::MEMBERS
        .iter()
        .find(|(name, _, _)| name.eq_ignore_ascii_case(stored))
        .map(|(_, _, member)| *member)
}

/// Finds a member by its numeric value.
fn find_by_value<T: NamedEnum>(stored: i64) -> Option<T> {
    T::MEMBERS
        .iter()
        .find(|(_, value, _)| *value == stored)
        .map(|(_, _, member)| *member)
}

/// An enum value as stored: a known member, or an unknown string kept verbatim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KnownOrRaw<T> {
    /// A member this build knows.
    Known(T),
    /// A stored name this build does not know, written back unchanged.
    Raw(String),
}

impl<T: NamedEnum> KnownOrRaw<T> {
    /// The member, or `fallback` while the stored name is unknown.
    pub fn resolve(&self, fallback: T) -> T {
        match self {
            Self::Known(member) => *member,
            Self::Raw(_) => fallback,
        }
    }

    /// The name that is written.
    pub fn name(&self) -> &str {
        match self {
            Self::Known(member) => member.name(),
            Self::Raw(raw) => raw,
        }
    }

    /// Whether the stored name was unknown.
    pub fn is_raw(&self) -> bool {
        matches!(self, Self::Raw(_))
    }
}

impl<T: NamedEnum> Serialize for KnownOrRaw<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de, T: NamedEnum> Deserialize<'de> for KnownOrRaw<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Accepts names (case-insensitive) and numeric values.
        struct EnumVisitor<T>(std::marker::PhantomData<T>);

        impl<T: NamedEnum> Visitor<'_> for EnumVisitor<T> {
            type Value = KnownOrRaw<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an enum name or number")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                // A known name (any case) becomes the member; anything else is kept raw
                Ok(find_by_name::<T>(v).map_or_else(|| KnownOrRaw::Raw(v.to_owned()), KnownOrRaw::Known))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                // A number is the underlying value; an unknown number is kept as its text
                Ok(find_by_value::<T>(v).map_or_else(|| KnownOrRaw::Raw(v.to_string()), KnownOrRaw::Known))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                // Values beyond i64 cannot match a member
                match i64::try_from(v) {
                    Ok(signed) => self.visit_i64(signed),
                    Err(_) => Ok(KnownOrRaw::Raw(v.to_string())),
                }
            }
        }

        deserializer.deserialize_any(EnumVisitor(std::marker::PhantomData))
    }
}

/// A lenient enum field with a runtime value and the raw stored string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumField<T> {
    /// The value the program works with (the fallback while the stored name is unknown).
    pub value: T,
    /// The unrecognised stored string; `None` when `value` came from a known name.
    pub raw: Option<String>,
}

/// Result of [`read_enum`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumRead<T> {
    /// The field.
    pub field: EnumField<T>,
    /// True when the stored value was unknown (log a warning).
    pub unknown: bool,
}

/// Reads an enum field from a stored value: a name (any case), a numeric value, or absent.
pub fn read_enum<T: NamedEnum>(stored: Option<&Value>, fallback: T) -> EnumRead<T> {
    match stored {
        // A stored name matches case-insensitively; an unknown name is kept raw
        Some(Value::String(name)) => match find_by_name::<T>(name) {
            Some(value) => EnumRead {
                field: EnumField { value, raw: None },
                unknown: false,
            },
            None => EnumRead {
                field: EnumField {
                    value: fallback,
                    raw: Some(name.clone()),
                },
                unknown: true,
            },
        },
        // A stored number is the member's numeric value
        Some(Value::Number(number)) => match number.as_i64().and_then(find_by_value::<T>) {
            Some(value) => EnumRead {
                field: EnumField { value, raw: None },
                unknown: false,
            },
            None => EnumRead {
                field: EnumField {
                    value: fallback,
                    raw: None,
                },
                unknown: true,
            },
        },
        // Missing values fall back silently
        None => EnumRead {
            field: EnumField {
                value: fallback,
                raw: None,
            },
            unknown: false,
        },
        // Any other JSON type is unusable: fallback, flagged
        Some(Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_)) => EnumRead {
            field: EnumField {
                value: fallback,
                raw: None,
            },
            unknown: true,
        },
    }
}

/// Serialized form: the raw string while the value is untouched, else the current name.
pub fn write_enum<T: NamedEnum>(field: &EnumField<T>) -> String {
    field.raw.clone().unwrap_or_else(|| field.value.name().to_owned())
}

/// User edit: drops the preserved raw string.
pub fn set_enum<T>(value: T) -> EnumField<T> {
    EnumField { value, raw: None }
}
