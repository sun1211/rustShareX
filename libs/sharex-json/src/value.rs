//! The JSON tree that keeps what Newtonsoft needs to round-trip: key order, explicit nulls and number literals.
//!
//! Ported from: `$TS packages/core/src/formats/sharex-json/value.ts`.

use std::fmt;

/// A JSON number kept as its literal text so `1.0`, `0.10` and `1e5` are written back unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Number {
    text: String,
}

impl Number {
    /// Wraps a literal the reader already validated (digits, optional fraction and exponent).
    pub(crate) fn from_literal(text: &str) -> Self {
        Self {
            text: text.to_owned(),
        }
    }

    /// An integer number.
    pub fn from_i64(value: i64) -> Self {
        Self {
            text: value.to_string(),
        }
    }

    /// An unsigned integer number.
    pub fn from_u64(value: u64) -> Self {
        Self {
            text: value.to_string(),
        }
    }

    /// A floating-point number written the way Newtonsoft writes a double; `None` for NaN and infinities.
    pub fn from_f64(value: f64) -> Option<Self> {
        // JSON has no NaN or infinity (Newtonsoft's writer would emit a non-JSON token)
        if !value.is_finite() {
            return None;
        }
        // `{:?}` is the shortest round-trip form and always has a `.0` or an exponent for whole numbers
        let debug = format!("{value:?}");
        // .NET writes exponents as `E+16` / `E-07`, Rust as `e16` / `e-7`
        let text = match debug.split_once('e') {
            Some((mantissa, exponent)) => {
                // Split the sign off the exponent digits so they can be padded to two digits
                let (sign, digits) = match exponent.strip_prefix('-') {
                    Some(rest) => ('-', rest),
                    None => ('+', exponent),
                };
                format!("{mantissa}E{sign}{digits:0>2}")
            }
            None => debug,
        };
        Some(Self { text })
    }

    /// The literal text exactly as it is written.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The numeric value (may round for literals beyond 2^53).
    pub fn as_f64(&self) -> Option<f64> {
        self.text.parse::<f64>().ok().filter(|v| v.is_finite())
    }

    /// The value when the literal is an integer that fits `i64`.
    pub fn as_i64(&self) -> Option<i64> {
        self.text.parse::<i64>().ok()
    }

    /// The value when the literal is a non-negative integer that fits `u64`.
    pub fn as_u64(&self) -> Option<u64> {
        self.text.parse::<u64>().ok()
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// A JSON object whose members keep their insertion order; the last duplicate wins when inserting.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Object {
    members: Vec<(String, Value)>,
}

impl Object {
    /// An empty object.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a member: replaces the value in place when the key exists (order kept), appends otherwise.
    pub fn insert(&mut self, key: impl Into<String>, value: Value) {
        let key = key.into();
        // An existing key keeps its position, like Newtonsoft's JObject indexer
        if let Some(slot) = self.members.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
            return;
        }
        self.members.push((key, value));
    }

    /// The value of a member.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.members.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The value of a member, mutable.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.members.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Removes a member and returns its value.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let index = self.members.iter().position(|(k, _)| k == key)?;
        Some(self.members.remove(index).1)
    }

    /// Whether the key is present (a null member counts as present).
    pub fn contains_key(&self, key: &str) -> bool {
        self.members.iter().any(|(k, _)| k == key)
    }

    /// The members in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.members.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The keys in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.members.iter().map(|(k, _)| k.as_str())
    }

    /// Number of members.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Whether there are no members.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }
}

impl FromIterator<(String, Value)> for Object {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(iter: I) -> Self {
        let mut object = Self::new();
        // Collecting goes through `insert` so duplicates collapse the same way the reader does
        for (key, value) in iter {
            object.insert(key, value);
        }
        object
    }
}

/// A JSON value. `Null` is an explicit `null`, distinct from an absent member, so a rewrite keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// An explicit JSON null.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number with its literal text.
    Number(Number),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Value>),
    /// An object with ordered members.
    Object(Object),
}

impl Value {
    /// A float value; NaN and infinities become `Null`, as the original writer's `Number.isFinite` rule.
    pub fn from_f64(value: f64) -> Self {
        Number::from_f64(value).map_or(Self::Null, Self::Number)
    }

    /// The object, when this is one.
    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Self::Object(object) => Some(object),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Array(_) => None,
        }
    }

    /// The object, mutable.
    pub fn as_object_mut(&mut self) -> Option<&mut Object> {
        match self {
            Self::Object(object) => Some(object),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Array(_) => None,
        }
    }

    /// The array items, when this is an array.
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(items) => Some(items),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Object(_) => None,
        }
    }

    /// The string, when this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::Array(_) | Self::Object(_) => None,
        }
    }

    /// The boolean, when this is one.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(flag) => Some(*flag),
            Self::Null | Self::Number(_) | Self::String(_) | Self::Array(_) | Self::Object(_) => None,
        }
    }

    /// The numeric value of a number (plain or raw literal).
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(number) => number.as_f64(),
            Self::Null | Self::Bool(_) | Self::String(_) | Self::Array(_) | Self::Object(_) => None,
        }
    }

    /// Whether this is an explicit null.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// The shape app code works with: null object members read as absent and are dropped, recursively.
    ///
    /// Array items keep their nulls (positions matter) and number literals stay as they are.
    pub fn to_plain(&self) -> Value {
        match self {
            // Arrays convert element by element
            Self::Array(items) => Self::Array(items.iter().map(Value::to_plain).collect()),
            // Objects drop null members and convert the rest
            Self::Object(object) => Self::Object(
                object
                    .iter()
                    .filter(|(_, child)| !child.is_null())
                    .map(|(key, child)| (key.to_owned(), child.to_plain()))
                    .collect(),
            ),
            // Scalars are already plain
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) => self.clone(),
        }
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Number(Number::from_i64(value))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::from_f64(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<Object> for Value {
    fn from(value: Object) -> Self {
        Self::Object(value)
    }
}

impl From<Vec<Value>> for Value {
    fn from(value: Vec<Value>) -> Self {
        Self::Array(value)
    }
}
