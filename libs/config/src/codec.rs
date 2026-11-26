//! The lenient reader and writer of settings: interprets the generated schema tables over the ordered JSON tree.
//!
//! Rules (flow 02 §6, FS-02-02): unknown keys and unknown enum names are kept; a wrong-typed value is reported and
//! replaced by the default; a missing key takes the default; known keys come out in schema order, unknown keys after.
//!
//! Original: Newtonsoft `JsonConvert.PopulateObject` with `NullValueHandling.Ignore`. Ported from:
//! `$TS packages/core/src/features/settings/codec.ts`.

use crate::error::ConfigError;
use crate::schema::{Class, Def, EnumDef, Field, Ty};
use crate::{class, enum_def};
use sx_sharex_json::{Number, Object, Value, WriteOptions, read_json, write_json};

/// Why a value was replaced or flagged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The value has the wrong JSON type for the key; the default was used.
    WrongType,
    /// An enum name the schema does not know; the text was kept.
    UnknownEnum,
    /// The file (or a nested settings object) is not a JSON object; the defaults were used.
    NotAnObject,
}

/// One problem found while reading. It never contains the offending value (convention §13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    /// Dotted path of the key (`A.B`, list items as `A[2]`); empty for the top level.
    pub path: String,
    /// What was wrong.
    pub reason: Reason,
}

/// A decoded class: the normalised tree and what was wrong in the input.
#[derive(Clone, Debug, PartialEq)]
pub struct Decoded {
    /// The normalised value.
    pub value: Value,
    /// The problems found, in reading order.
    pub issues: Vec<Issue>,
}

/// The default value of a class: every key with the effective default of the original's constructors.
pub fn default_value(class_name: &str) -> Result<Value, ConfigError> {
    // An unknown class is a programming error, not a data error
    let class = class(class_name).ok_or_else(|| ConfigError::UnknownClass(class_name.to_owned()))?;
    Ok(class_default(class))
}

/// Reads a tree as a class: normalises it and reports what had to be replaced.
pub fn decode_class(class_name: &str, json: &Value) -> Result<Decoded, ConfigError> {
    let class = class(class_name).ok_or_else(|| ConfigError::UnknownClass(class_name.to_owned()))?;
    let mut issues = Vec::new();
    // Only an object can be a settings class
    let Some(object) = json.as_object() else {
        issues.push(Issue {
            path: String::new(),
            reason: Reason::NotAnObject,
        });
        // The defaults replace a top level that is not an object
        return Ok(Decoded {
            value: class_default(class),
            issues,
        });
    };
    let value = decode_object(class, object, "", &mut issues);
    Ok(Decoded { value, issues })
}

/// Reads JSON text as a class.
pub fn decode_text(class_name: &str, text: &str) -> Result<Decoded, ConfigError> {
    let json = read_json(text)?;
    decode_class(class_name, &json)
}

/// Writes a tree in Newtonsoft's indented format.
pub fn encode_text(value: &Value) -> Result<String, ConfigError> {
    Ok(write_json(value, WriteOptions::default())?)
}

/// The defaults of a class in schema order.
fn class_default(class: &Class) -> Value {
    let mut object = Object::new();
    // One key per field; a field without a stored default adds no key
    for field in class.fields {
        // A key with no default stays absent
        if let Some(value) = field_default(field) {
            object.insert(field.key, value);
        }
    }
    Value::Object(object)
}

/// The default of one field: `None` when the key is omitted (a number, flag or opaque value without a default).
fn field_default(field: &Field) -> Option<Value> {
    def_value(&field.default, &field.ty)
}

/// The value of a default of the given type.
fn def_value(def: &Def, ty: &Ty) -> Option<Value> {
    // Each default form builds its value differently
    match def {
        // No default: reference types are `null`, value types have no key
        Def::Absent => match ty {
            Ty::Bool | Ty::Int | Ty::Float | Ty::Opaque => None,
            Ty::Str | Ty::Enum(_) | Ty::Flags(_) | Ty::Object(_) | Ty::List(_) | Ty::Dict(_) => {
                Some(Value::Null)
            }
        },
        Def::Bool(flag) => Some(Value::Bool(*flag)),
        Def::Int(number) => Some(Value::from(*number)),
        Def::Float(number) => Some(Value::from_f64(*number)),
        Def::Str(text) => Some(Value::from(*text)),
        // A hand-resolved list: read it through the field's type so missing keys get their defaults
        Def::Json(text) => {
            let parsed = read_json(text).ok()?;
            let mut ignored = Vec::new();
            Some(read_value(ty, &parsed, "", &mut ignored).unwrap_or(parsed))
        }
        Def::New(name) => class(name).map(class_default),
        // `new Class() { Key = value }`: the class defaults with those keys replaced
        Def::NewWith(name, overrides) => {
            let class = class(name)?;
            let mut value = class_default(class);
            // Each override is typed by the field it replaces
            for (key, over) in *overrides {
                // An override of a key the class lacks is ignored
                let Some(field) = class.fields.iter().find(|f| f.key == *key) else {
                    continue;
                };
                let replacement = def_value(over, &field.ty);
                // Replace in place so the schema order is kept
                if let (Some(object), Some(replacement)) = (value.as_object_mut(), replacement) {
                    object.insert(*key, replacement);
                }
            }
            Some(value)
        }
    }
}

/// Reads an object as a class.
fn decode_object(class: &Class, input: &Object, path: &str, issues: &mut Vec<Issue>) -> Value {
    let mut output = Object::new();
    // Known keys first, in schema order
    for field in class.fields {
        let field_path = join_path(path, field.key);
        // What the file holds for the key decides the value
        let decoded = match input.get(field.key) {
            // A missing key takes the default
            None => field_default(field),
            // `null` is kept for nullable and opaque keys, otherwise it means "not set"
            Some(Value::Null) => {
                // Only a nullable or opaque key may hold null
                if field.nullable || field.ty == Ty::Opaque {
                    Some(Value::Null)
                } else {
                    field_default(field)
                }
            }
            // A wrong-typed value falls back to the default (the issue is recorded by `read_value`)
            Some(stored) => {
                read_value(&field.ty, stored, &field_path, issues).or_else(|| field_default(field))
            }
        };
        // A key without value or default stays absent
        if let Some(value) = decoded {
            output.insert(field.key, value);
        }
    }
    // Unknown keys survive after the known ones (FS-02-02)
    for (key, value) in input.iter() {
        // Known keys were written above
        if !class.fields.iter().any(|f| f.key == key) {
            output.insert(key, value.clone());
        }
    }
    Value::Object(output)
}

/// Reads one value as a type; `None` (with an issue) when it has the wrong shape.
fn read_value(ty: &Ty, value: &Value, path: &str, issues: &mut Vec<Issue>) -> Option<Value> {
    // Each type has its own reading rule
    let result = match ty {
        // Opaque values are kept untouched
        Ty::Opaque => Some(value.clone()),
        Ty::Bool => read_bool(value),
        Ty::Int => read_int(value),
        Ty::Float => read_float(value),
        Ty::Str => value.as_str().map(|_| value.clone()),
        // Enums report their own issues (unknown names are kept)
        Ty::Enum(name) => return read_enum(name, false, value, path, issues),
        Ty::Flags(name) => return read_enum(name, true, value, path, issues),
        // A nested class must be an object; anything else is a wrong type
        Ty::Object(name) => match (class(name), value.as_object()) {
            (Some(nested), Some(object)) => Some(decode_object(nested, object, path, issues)),
            (None, _) | (_, None) => None,
        },
        // Collections report the issues of their items
        Ty::List(inner) => return read_list(inner, value, path, issues),
        Ty::Dict(inner) => return read_dict(inner, value, path, issues),
    };
    // A shape mismatch is a data problem: report it, the caller uses the default
    if result.is_none() {
        issues.push(wrong_type(path));
    }
    result
}

/// A wrong-type issue at a path.
fn wrong_type(path: &str) -> Issue {
    Issue {
        path: path.to_owned(),
        reason: Reason::WrongType,
    }
}

/// A boolean or the strings `"true"` / `"false"`.
fn read_bool(value: &Value) -> Option<Value> {
    // Newtonsoft converts the strings too
    match value {
        Value::Bool(_) => Some(value.clone()),
        Value::String(text) if text.eq_ignore_ascii_case("true") => Some(Value::Bool(true)),
        Value::String(text) if text.eq_ignore_ascii_case("false") => Some(Value::Bool(false)),
        Value::String(_) | Value::Null | Value::Number(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

/// The number a value holds: a JSON number or a numeric string.
fn number_of(value: &Value) -> Option<f64> {
    // Only numbers and numeric strings hold a number
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

/// An integer: an integer literal, a whole-valued number or a numeric string.
fn read_int(value: &Value) -> Option<Value> {
    // An integer literal is kept as written
    if let Value::Number(number) = value
        && number.as_i64().is_some()
    {
        // Keep the literal
        return Some(value.clone());
    }
    let parsed = number_of(value)?;
    // `5.0` is an integer, `5.5` is not; the bound keeps the cast exact (below 2^53)
    if parsed.fract() == 0.0 && parsed.abs() < 9.0e15 {
        return Some(Value::from(parsed as i64));
    }
    None
}

/// A float: written with a fraction (`5` becomes `5.0`) like Newtonsoft's `double`.
fn read_float(value: &Value) -> Option<Value> {
    // A literal with a fraction or exponent is kept as written
    if let Value::Number(number) = value
        && number.text().contains(['.', 'e', 'E'])
    {
        // Keep the literal
        return Some(value.clone());
    }
    let parsed = number_of(value)?;
    Some(Value::Number(Number::from_f64(parsed)?))
}

/// An enum or flags value: a name (kept verbatim, reported when unknown) or a number.
fn read_enum(name: &str, flags: bool, value: &Value, path: &str, issues: &mut Vec<Issue>) -> Option<Value> {
    // A schema that names a missing enum cannot judge the value: keep it
    let Some(def) = enum_def(name) else {
        return Some(value.clone());
    };
    // A name or a number are the two stored forms
    match value {
        Value::String(text) => {
            // A numeric string is a number, as `Enum.Parse` reads it
            if let Ok(number) = text.trim().parse::<i64>() {
                return Some(from_number(def, flags, number));
            }
            // Every comma-separated token of a flags value, or the whole text of a plain enum, must be a member
            let known = if flags {
                text.split(',').all(|token| member_known(def, token.trim()))
            } else {
                member_known(def, text.trim())
            };
            // An unknown name is kept (the file may come from a newer version) but reported
            if !known {
                issues.push(Issue {
                    path: path.to_owned(),
                    reason: Reason::UnknownEnum,
                });
            }
            Some(value.clone())
        }
        Value::Number(number) => {
            // A fractional number is no enum value
            let Some(number) = number.as_i64() else {
                issues.push(wrong_type(path));
                return None;
            };
            Some(from_number(def, flags, number))
        }
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => {
            issues.push(wrong_type(path));
            None
        }
    }
}

/// The text of a numeric enum value; a value without a member stays as its number text.
fn from_number(def: &EnumDef, flags: bool, number: i64) -> Value {
    // A member with exactly that value names it (plain enums read by value, not by index)
    if let Some(position) = def.values.iter().position(|v| *v == number)
        && let Some(member) = def.members.get(position)
    {
        // The member name
        return Value::from(*member);
    }
    // A flags mask is decomposed like `Enum.ToString`
    if flags {
        return Value::from(flags_text(def, number));
    }
    Value::from(number.to_string())
}

/// `Enum.ToString` for a flags value without an exact member: the members whose bits are set, joined with `, `.
fn flags_text(def: &EnumDef, mask: i64) -> String {
    let mut remaining = mask;
    let mut found: Vec<&str> = Vec::new();
    // Take members from the largest value down, like .NET
    let mut order: Vec<(i64, &str)> = def
        .values
        .iter()
        .copied()
        .zip(def.members.iter().copied())
        .collect();
    order.sort_by_key(|(value, _)| std::cmp::Reverse(*value));
    // Collect the set bits
    for (bit, member) in order {
        // A zero member and members whose bits are not all set do not take part
        if bit != 0 && remaining & bit == bit {
            found.push(member);
            remaining &= !bit;
        }
    }
    // A bit no member names leaves the number as the text
    if remaining != 0 || found.is_empty() {
        return mask.to_string();
    }
    // The names are written in ascending value order
    found.reverse();
    found.join(", ")
}

/// Whether a name is a member, ignoring case (a numeric token is also valid).
fn member_known(def: &EnumDef, token: &str) -> bool {
    token.parse::<i64>().is_ok()
        || def
            .members
            .iter()
            .any(|member| member.eq_ignore_ascii_case(token))
}

/// A list: items of the wrong type are dropped and reported with their index.
fn read_list(inner: &Ty, value: &Value, path: &str, issues: &mut Vec<Issue>) -> Option<Value> {
    // Anything but an array is a wrong type
    let Some(items) = value.as_array() else {
        issues.push(wrong_type(path));
        return None;
    };
    let mut output = Vec::with_capacity(items.len());
    // Read each item as the element type
    for (index, item) in items.iter().enumerate() {
        // `null` items are kept
        if item.is_null() {
            output.push(Value::Null);
            continue;
        }
        // A wrong-typed item is dropped; `read_value` reported it
        if let Some(read) = read_value(inner, item, &format!("{path}[{index}]"), issues) {
            output.push(read);
        }
    }
    Some(Value::Array(output))
}

/// A dictionary: entries of the wrong type are dropped and reported with their key.
fn read_dict(inner: &Ty, value: &Value, path: &str, issues: &mut Vec<Issue>) -> Option<Value> {
    // Anything but an object is a wrong type
    let Some(entries) = value.as_object() else {
        issues.push(wrong_type(path));
        return None;
    };
    let mut output = Object::new();
    // Read each entry as the value type
    for (key, item) in entries.iter() {
        // `null` entries are kept
        if item.is_null() {
            output.insert(key, Value::Null);
            continue;
        }
        // A wrong-typed entry is dropped; `read_value` reported it
        if let Some(read) = read_value(inner, item, &join_path(path, key), issues) {
            output.insert(key, read);
        }
    }
    Some(Value::Object(output))
}

/// `parent.key`, or just `key` at the top.
fn join_path(parent: &str, key: &str) -> String {
    // The top level has no parent segment
    if parent.is_empty() {
        key.to_owned()
    } else {
        format!("{parent}.{key}")
    }
}
