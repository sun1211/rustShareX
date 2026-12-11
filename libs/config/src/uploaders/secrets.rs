//! Moves secret values out of a settings tree and back.
//!
//! Secrets never go into the settings JSON; they are stored in the `SecureStore` under `<scope>.<path>` keys. Paths
//! use the JSON keys, list items are `[i]` (`uploaders.FTPAccountList[0].Password`). Only non-empty secrets are stored.
//! In a dictionary secret (the headers, parameters and arguments of a custom uploader) only the entries whose name looks
//! like a credential are stored; every other entry stays in the JSON with its value.
//! Ported from: `$TS packages/core/src/features/settings/secrets.ts` and `custom-uploader/secrets.ts`.
use crate::class;
use crate::codec::{decode_class, default_value};
use crate::error::ConfigError;
use crate::schema::{Class, Ty};
use std::collections::BTreeMap;
use sx_sharex_json::{Object, Value, WriteOptions, read_json, write_json};

/// The settings tree without its secrets, and the secrets by store key.
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    /// The tree with every stored secret blanked (empty text, default object, a dictionary without its secret entries).
    pub public: Value,
    /// Store key → secret (text, or JSON text for object and dictionary secrets).
    pub secrets: BTreeMap<String, String>,
}

/// The class of a name, or the error for an unknown one.
fn class_of(name: &str) -> Result<&'static Class, ConfigError> {
    class(name).ok_or_else(|| ConfigError::UnknownClass(name.to_owned()))
}

/// Whether a dictionary entry name looks like a credential: `Authorization`, `*token*`, `*key*`, `*secret*`,
/// `*password*`, case-insensitive.
// Ported: $TS custom-uploader/secrets.ts `isSecretName`; a private copy of `sx_sxcu::secrets::is_secret_name`
// because `libs/config` may not depend on `libs/sxcu` (xtask/layers.toml).
fn is_secret_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["authorization", "token", "key", "secret", "password"]
        .iter()
        .any(|word| lower.contains(word))
}

/// The settings class a list or object type refers to.
fn nested_class(ty: &Ty) -> Option<&'static str> {
    // A plain object or a list of objects
    match ty {
        Ty::Object(name) | Ty::List(Ty::Object(name)) => Some(name),
        // Every other type has no nested class
        Ty::Bool
        | Ty::Int
        | Ty::Float
        | Ty::Str
        | Ty::Opaque
        | Ty::Enum(_)
        | Ty::Flags(_)
        | Ty::List(_)
        | Ty::Dict(_) => None,
    }
}

/// The paths of every secret field reachable from a class (list items as `[]`).
pub fn list_secret_paths(class_name: &str) -> Result<Vec<String>, ConfigError> {
    let mut paths = Vec::new();
    collect_paths(class_of(class_name)?, "", &mut Vec::new(), &mut paths)?;
    Ok(paths)
}

/// Collects the secret paths of a class; `stack` guards against classes that contain themselves.
fn collect_paths(
    class: &'static Class,
    prefix: &str,
    stack: &mut Vec<&'static str>,
    out: &mut Vec<String>,
) -> Result<(), ConfigError> {
    // A class already on the path would recurse forever
    if stack.contains(&class.name) {
        return Ok(());
    }
    stack.push(class.name);
    // One entry per secret field, a descent per nested class
    for field in class.fields {
        let path = format!("{prefix}{}", field.key);
        // A secret field ends the descent
        if field.secret {
            out.push(path);
        } else if let Some(name) = nested_class(&field.ty) {
            // Lists add the item marker
            let suffix = if matches!(field.ty, Ty::List(_)) {
                "[]."
            } else {
                "."
            };
            collect_paths(class_of(name)?, &format!("{path}{suffix}"), stack, out)?;
        }
    }
    stack.pop();
    Ok(())
}

/// Splits the secrets out of a value of the class; `scope` prefixes every store key.
pub fn split_secrets(class_name: &str, value: &Value, scope: &str) -> Result<Split, ConfigError> {
    let mut public = value.clone();
    let mut secrets = BTreeMap::new();
    split_into(class_of(class_name)?, &mut public, scope, &mut secrets)?;
    Ok(Split { public, secrets })
}

/// Blanks and records the secrets of one object, descending into nested classes.
fn split_into(
    class: &Class,
    value: &mut Value,
    path: &str,
    secrets: &mut BTreeMap<String, String>,
) -> Result<(), ConfigError> {
    // Only objects have fields
    let Some(object) = value.as_object_mut() else {
        return Ok(());
    };
    // One field at a time
    for field in class.fields {
        let key_path = format!("{path}.{}", field.key);
        // An absent member has nothing to split
        let Some(member) = object.get_mut(field.key) else {
            continue;
        };
        // Secret fields are blanked, the rest is walked
        if field.secret {
            split_secret_field(&field.ty, member, &key_path, secrets)?;
            continue;
        }
        // Nested classes and lists of classes are walked
        match (&field.ty, member) {
            // A nested class
            (Ty::Object(name), member) => split_into(class_of(name)?, member, &key_path, secrets)?,
            // Every item of a list of classes
            (Ty::List(Ty::Object(name)), Value::Array(items)) => {
                // Items are indexed in the key path
                for (index, item) in items.iter_mut().enumerate() {
                    split_into(class_of(name)?, item, &format!("{key_path}[{index}]"), secrets)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Stores one secret member and blanks it in place.
fn split_secret_field(
    ty: &Ty,
    member: &mut Value,
    key_path: &str,
    secrets: &mut BTreeMap<String, String>,
) -> Result<(), ConfigError> {
    // The blank form and the stored text depend on the member's shape
    let blank = match (ty, &*member) {
        // Non-empty text is stored as is
        (_, Value::String(text)) if !text.is_empty() => {
            secrets.insert(key_path.to_owned(), text.clone());
            Some(Value::from(""))
        }
        // An object secret (the OAuth2 token) is stored as JSON unless it equals the default
        (Ty::Object(name), object @ Value::Object(_)) if *object != default_value(name)? => {
            secrets.insert(key_path.to_owned(), write_json(object, WriteOptions::default())?);
            Some(default_value(name)?)
        }
        // A dictionary secret (headers, parameters, arguments): only the credential-named entries with a text value are
        // stored (as JSON); the other entries stay in the public dictionary ($TS custom-uploader/secrets.ts)
        (Ty::Dict(_), Value::Object(entries)) => {
            let mut stored = Object::new();
            let mut kept = Object::new();
            // Each entry goes to the store or stays public
            for (name, value) in entries.iter() {
                // A credential name with a non-empty text value is secret
                let secret = matches!(value, Value::String(text) if !text.is_empty()) && is_secret_name(name);
                // Other names, empty values and non-text values stay public
                if secret {
                    stored.insert(name, value.clone());
                } else {
                    kept.insert(name, value.clone());
                }
            }
            // Nothing secret in the dictionary leaves it as it is
            if stored.is_empty() {
                None
            } else {
                secrets.insert(
                    key_path.to_owned(),
                    write_json(&Value::Object(stored), WriteOptions::default())?,
                );
                Some(Value::Object(kept))
            }
        }
        // Nothing secret in it
        _ => None,
    };
    // Blank it when something was stored
    if let Some(blank) = blank {
        *member = blank;
    }
    Ok(())
}

/// Puts stored secrets back into a split value (the inverse of [`split_secrets`]).
pub fn join_secrets(
    class_name: &str,
    public: &Value,
    scope: &str,
    secrets: &BTreeMap<String, String>,
) -> Result<Value, ConfigError> {
    let mut value = public.clone();
    join_into(class_of(class_name)?, &mut value, scope, secrets)?;
    Ok(value)
}

/// The public dictionary plus the stored secret entries (a stored entry wins over a plain one of the same name).
fn merge_entries(public: Option<&Value>, stored: Value) -> Value {
    // The plain entries are the base; a missing or non-object public member starts empty
    let mut merged = match public {
        Some(Value::Object(plain)) => plain.clone(),
        _ => Object::new(),
    };
    // The stored entries are added after the plain ones
    if let Value::Object(entries) = &stored {
        // A stored entry replaces a plain one of the same name
        for (name, value) in entries.iter() {
            merged.insert(name, value.clone());
        }
    }
    Value::Object(merged)
}

/// Restores the secrets of one object, descending into nested classes.
fn join_into(
    class: &Class,
    value: &mut Value,
    path: &str,
    secrets: &BTreeMap<String, String>,
) -> Result<(), ConfigError> {
    // Only objects have fields
    let Some(object) = value.as_object_mut() else {
        return Ok(());
    };
    // One field at a time
    for field in class.fields {
        let key_path = format!("{path}.{}", field.key);
        // A stored secret replaces the blank
        if field.secret {
            // A missing secret leaves the blank public value
            if let Some(text) = secrets.get(&key_path) {
                // The stored form depends on the field type
                let restored = match &field.ty {
                    // Object secrets were stored as JSON and are normalised on the way back
                    Ty::Object(name) => decode_class(name, &read_json(text)?)?.value,
                    // Dictionary secrets are JSON holding only the secret entries: they join the public dictionary
                    Ty::Dict(_) => merge_entries(object.get(field.key), read_json(text)?),
                    // Everything else is text
                    Ty::Bool
                    | Ty::Int
                    | Ty::Float
                    | Ty::Str
                    | Ty::Opaque
                    | Ty::Enum(_)
                    | Ty::Flags(_)
                    | Ty::List(_) => Value::from(text.as_str()),
                };
                object.insert(field.key, restored);
            }
            continue;
        }
        // An absent member has nothing to join
        let Some(member) = object.get_mut(field.key) else {
            continue;
        };
        // Nested classes and lists of classes are walked
        match (&field.ty, member) {
            // A nested class
            (Ty::Object(name), member) => join_into(class_of(name)?, member, &key_path, secrets)?,
            // Every item of a list of classes
            (Ty::List(Ty::Object(name)), Value::Array(items)) => {
                // Items are indexed in the key path
                for (index, item) in items.iter_mut().enumerate() {
                    join_into(class_of(name)?, item, &format!("{key_path}[{index}]"), secrets)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
