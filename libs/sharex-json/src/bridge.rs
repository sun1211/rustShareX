//! Conversion between [`Value`] and serde types, so typed structs can be read and written through the codec.
//!
//! The bridge goes through compact JSON text: struct field order becomes key order, and serde's float form
//! (`1.0`) is kept as the literal. Number literals of the input that serde would reformat (`0.10`) are only kept on
//! the [`Value`] path, not here.

use crate::error::JsonError;
use crate::read::read_json;
use crate::value::Value;
use crate::value::{Number, Object};
use crate::write::{WriteOptions, write_json};
use serde::de::{self, DeserializeOwned, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use std::fmt;

/// Serialises any serde value into a [`Value`] with the member order of the type.
pub fn to_value<T: Serialize>(value: &T) -> Result<Value, JsonError> {
    // serde_json writes struct fields in declaration order; the tolerant reader reads that text back in order
    let text = serde_json::to_string(value).map_err(|e| JsonError::Serde(e.to_string()))?;
    read_json(&text)
}

/// Deserialises a [`Value`] into a serde type.
pub fn from_value<T: DeserializeOwned>(value: &Value) -> Result<T, JsonError> {
    // The canonical writer output is plain JSON that serde_json accepts
    let text = write_json(value, WriteOptions::default())?;
    serde_json::from_str(&text).map_err(|e| JsonError::Serde(e.to_string()))
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(flag) => serializer.serialize_bool(*flag),
            // Integers stay integers; everything else goes out as a float
            Self::Number(number) => match (number.as_i64(), number.as_u64(), number.as_f64()) {
                (Some(int), _, _) => serializer.serialize_i64(int),
                (None, Some(uint), _) => serializer.serialize_u64(uint),
                (None, None, Some(float)) => serializer.serialize_f64(float),
                (None, None, None) => serializer.serialize_unit(),
            },
            Self::String(text) => serializer.serialize_str(text),
            Self::Array(items) => serializer.collect_seq(items),
            Self::Object(object) => serializer.collect_map(object.iter()),
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Builds a [`Value`] from whatever the format offers, keeping member order.
        struct ValueVisitor;

        impl<'de> Visitor<'de> for ValueVisitor {
            type Value = Value;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any JSON value")
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
                Ok(Value::Bool(v))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
                Ok(Value::from(v))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
                Ok(Value::Number(Number::from_u64(v)))
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
                Ok(Value::from_f64(v))
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
                Ok(Value::String(v.to_owned()))
            }

            fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> {
                Ok(Value::String(v))
            }

            fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }

            fn visit_none<E: de::Error>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }

            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Value, D2::Error> {
                Value::deserialize(d)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut items = Vec::new();
                // Items in order
                while let Some(item) = seq.next_element::<Value>()? {
                    items.push(item);
                }
                Ok(Value::Array(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut object = Object::new();
                // Members in the order the format yields them
                while let Some((key, value)) = map.next_entry::<String, Value>()? {
                    object.insert(key, value);
                }
                Ok(Value::Object(object))
            }
        }

        deserializer.deserialize_any(ValueVisitor)
    }
}
