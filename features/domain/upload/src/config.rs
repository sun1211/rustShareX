//! The destination settings window's side of `UploadersConfig` (S-DEST-01, flow 10): what the window may read and write.
//!
//! Ported from: `$TS uploader-config-service.ts`. The window gets the config with every secret replaced by a mask (the real values stay
//! in the secure store, ADR 0010), writes go through the page members so only fields of a destination page can change, and a masked
//! value coming back means "unchanged".

use crate::engine::{Setup, UploadServices};
use crate::pages::{PAGES, is_page_member};
use std::sync::{Arc, Mutex};
use sx_config::{Class, Ty, class, enum_def};
use sx_sharex_json::{Number, Object, Value};

/// What a stored secret looks like in the window; typing replaces it, leaving it alone keeps the stored value.
pub const SECRET_MASK: &str = "••••••••";

/// The mask of a secret inside a list item: the mask, `#`, and the position the item had in the stored list when the view was
/// made. Deviation from `$TS restoreMasked` (security): `$TS` compares the lists by position of the SENT list, so after Remove
/// of the first account the second one is read as "the first" and gets its password, and a Duplicate loses its password. Here
/// the secret follows the item it was masked from, however the window reorders, removes or copies the items.
fn item_mask(position: usize) -> String {
    format!("{SECRET_MASK}#{position}")
}

/// The position in the stored list that a masked list-item secret names (`None` for a text that is no item mask).
fn mask_reference(text: &str) -> Option<usize> {
    // The mask, then `#`, then the position
    text.strip_prefix(SECRET_MASK)?.strip_prefix('#')?.parse().ok()
}

/// Whether a text is a mask: the plain one, or the one of a list item.
fn is_mask(text: &str) -> bool {
    text == SECRET_MASK || mask_reference(text).is_some()
}

/// The stored position a list item was masked from: the one its first masked secret names.
fn origin_of(item: &Value) -> Option<usize> {
    // Every masked secret of the item names the same position
    item.as_object()?
        .iter()
        .find_map(|(_, member)| member.as_str().and_then(mask_reference))
}

/// Why a write or a disconnect was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The path is not a writable page field.
    UnknownPath,
    /// The value does not suit the field.
    InvalidValue,
}

/// The settings the service edits (the uploaders document, as the settings feature keeps it).
pub trait UploadersStore: Send + Sync {
    /// A copy of the uploaders document.
    fn get(&self) -> Value;
    /// Replaces the uploaders document.
    fn replace(&self, doc: Value);
    /// Schedules the debounced save of the uploaders file.
    fn save_soon(&self);
}

/// An in-memory store that counts the saves it was asked for.
#[derive(Default)]
pub struct MemoryStore {
    doc: Mutex<Option<Value>>,
    saves: Mutex<usize>,
}

impl MemoryStore {
    /// A store holding `doc`.
    pub fn new(doc: Value) -> Self {
        Self {
            doc: Mutex::new(Some(doc)),
            saves: Mutex::new(0),
        }
    }

    /// How many saves were requested.
    pub fn saves(&self) -> usize {
        self.saves.lock().map(|n| *n).unwrap_or(0)
    }
}

impl UploadersStore for MemoryStore {
    fn get(&self) -> Value {
        // A poisoned lock or an empty store reads as an empty document
        self.doc
            .lock()
            .ok()
            .and_then(|d| d.clone())
            .unwrap_or_else(|| Value::Object(Object::new()))
    }

    fn replace(&self, doc: Value) {
        // A poisoned lock drops the write; nothing else can be done here
        if let Ok(mut slot) = self.doc.lock() {
            *slot = Some(doc);
        }
    }

    fn save_soon(&self) {
        // Count the request
        if let Ok(mut n) = self.saves.lock() {
            *n += 1;
        }
    }
}

/// Whether a destination (registry id) has what it needs to upload.
pub type IsConfigured = dyn Fn(&str, &Value) -> bool + Send + Sync;

/// A listener of the `changed` event.
type Listener = Box<dyn Fn() + Send + Sync>;

/// The service.
pub struct UploaderConfig {
    store: Arc<dyn UploadersStore>,
    is_configured: Box<IsConfigured>,
    listeners: Mutex<Vec<Listener>>,
}

/// The account classes: their tokens never leave the host.
fn is_account(cls: &str) -> bool {
    cls == "OAuth2Info" || cls == "OAuthInfo"
}

/// Account profile classes, filled by the connect flow only.
fn is_profile(cls: &str) -> bool {
    cls == "OAuthUserInfo" || cls == "PhotobucketAccountInfo"
}

/// What the window needs to know about an account without its tokens.
fn account_state(cls: &str, value: &Value) -> Value {
    let mut out = Object::new();
    // OAuth 2 holds its tokens in `Token`; OAuth 1 in the user token pair
    if cls == "OAuth2Info" {
        let token_text = value
            .as_object()
            .and_then(|o| o.get("Token"))
            .and_then(Value::as_object)
            .and_then(|t| t.get("access_token"))
            .and_then(Value::as_str)
            .unwrap_or("");
        out.insert("connected", Value::Bool(!token_text.is_empty()));
        let client = value
            .as_object()
            .and_then(|o| o.get("Client_ID"))
            .and_then(Value::as_str)
            .unwrap_or("");
        out.insert("clientId", Value::String(client.to_owned()));
    } else {
        let user = value
            .as_object()
            .and_then(|o| o.get("UserToken"))
            .and_then(Value::as_str)
            .unwrap_or("");
        out.insert("connected", Value::Bool(!user.is_empty()));
    }
    Value::Object(out)
}

/// Replaces secrets by the mask and accounts by their state, following the schema (`position`: the place of the list item
/// that holds `value`, `None` outside lists).
fn mask_object(cls: &Class, value: &Object, position: Option<usize>) -> Object {
    let mut out = Object::new();
    // Keep the member order of the document
    for (key, current) in value.iter() {
        let field = cls.fields.iter().find(|f| f.key == key);
        // One arm per case
        let masked = match field {
            // Unknown members pass through unchanged
            None => current.clone(),
            Some(f) => mask_field(f.ty, f.secret, current, position),
        };
        out.insert(key, masked);
    }
    out
}

/// One field's masked value (`position`: as in `mask_object`).
fn mask_field(ty: Ty, secret: bool, current: &Value, position: Option<usize>) -> Value {
    // One arm per kind of field that needs masking
    match ty {
        // Accounts show their state only
        Ty::Object(name) if is_account(name) => account_state(name, current),
        // A nested object is masked by its own class
        Ty::Object(name) => match (class(name), current.as_object()) {
            (Some(inner), Some(obj)) => Value::Object(mask_object(inner, obj, position)),
            (None, _) | (_, None) => current.clone(),
        },
        // A list masks each item
        Ty::List(inner) => match current.as_array() {
            // Each item knows its own place in the stored list, so its secrets can find it again
            Some(items) => Value::Array(
                items
                    .iter()
                    .enumerate()
                    .map(|(at, item)| mask_field(*inner, false, item, Some(at)))
                    .collect(),
            ),
            None => current.clone(),
        },
        // A stored secret shows as the mask (in a list item, the mask of that item); an empty one stays empty so the box looks empty
        Ty::Str if secret => match (current.as_str(), position) {
            (Some("") | None, _) => current.clone(),
            (Some(_), Some(at)) => Value::String(item_mask(at)),
            (Some(_), None) => Value::String(SECRET_MASK.to_owned()),
        },
        Ty::Bool | Ty::Int | Ty::Float | Ty::Str | Ty::Opaque | Ty::Enum(_) | Ty::Flags(_) | Ty::Dict(_) => {
            current.clone()
        }
    }
}

/// Puts the stored secret back wherever the window sent the mask (a list item finds its stored item by the position its mask
/// names; an item with the plain mask is compared by its own position, as `$TS` does).
fn restore_masked(ty: Ty, next: &mut Value, old: Option<&Value>) {
    // One arm per shape that can hold secrets
    match ty {
        // An object restores its secret members and recurses into the nested ones
        Ty::Object(name) => {
            // Only objects of known classes can hold secrets
            let (Some(cls), Some(obj)) = (class(name), next.as_object_mut()) else {
                return;
            };
            let before = old.and_then(Value::as_object);
            // Visit each schema field the window sent
            for f in cls.fields {
                let stored = before.and_then(|b| b.get(f.key));
                // Without the expected shape there is nothing to do here
                let Some(current) = obj.get_mut(f.key) else {
                    continue;
                };
                // A secret that came back masked (plain or as a list item's) is replaced by the stored one
                if f.secret && current.as_str().is_some_and(is_mask) {
                    *current = stored.cloned().unwrap_or_else(|| Value::String(String::new()));
                } else {
                    restore_masked(f.ty, current, stored);
                }
            }
        }
        // A list editor sends the whole list: each item is restored against the stored item its mask names
        Ty::List(inner) => {
            // Only arrays are lists
            if let Value::Array(items) = next {
                let before = old.and_then(Value::as_array);
                // Each item against its stored item; without a masked secret of its own, against the one at its position
                for (i, item) in items.iter_mut().enumerate() {
                    let stored = origin_of(item).unwrap_or(i);
                    restore_masked(*inner, item, before.and_then(|b| b.get(stored)));
                }
            }
        }
        Ty::Bool | Ty::Int | Ty::Float | Ty::Str | Ty::Opaque | Ty::Enum(_) | Ty::Flags(_) | Ty::Dict(_) => {}
    }
}

/// The largest number a field takes: ports are 16-bit, everything else 32-bit.
fn max_for(key: &str) -> f64 {
    // A key naming a port
    if key.to_ascii_lowercase().ends_with("port") {
        65_535.0
    } else {
        2_147_483_647.0
    }
}

/// Checks `value` against the field and returns what to store.
fn coerce(key: &str, ty: Ty, value: &Value) -> Result<Value, Refusal> {
    // One arm per field type
    match ty {
        // A check needs a boolean
        Ty::Bool => match value {
            Value::Bool(_) => Ok(value.clone()),
            Value::Null | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
                Err(Refusal::InvalidValue)
            }
        },
        // Text needs a string
        Ty::Str => match value {
            Value::String(_) => Ok(value.clone()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
                Err(Refusal::InvalidValue)
            }
        },
        // A number is clamped, never refused
        Ty::Int | Ty::Float => match value.as_f64() {
            Some(n) => {
                let clamped = n.clamp(0.0, max_for(key));
                // Integers drop the fraction, floats keep it
                if matches!(ty, Ty::Int) {
                    Ok(Value::Number(Number::from_i64(clamped.trunc() as i64)))
                } else {
                    Ok(Value::from_f64(clamped))
                }
            }
            None => Err(Refusal::InvalidValue),
        },
        // An enum value must be a known member
        Ty::Enum(name) => match (value.as_str(), enum_def(name)) {
            (Some(text), Some(def)) if def.members.contains(&text) => Ok(value.clone()),
            _ => Err(Refusal::InvalidValue),
        },
        // Flags are written by name
        Ty::Flags(_) => match value {
            Value::String(_) => Ok(value.clone()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
                Err(Refusal::InvalidValue)
            }
        },
        // An object field takes an object
        Ty::Object(_) => match value {
            Value::Object(_) => Ok(value.clone()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
                Err(Refusal::InvalidValue)
            }
        },
        // A list field takes an array
        Ty::List(_) => match value {
            Value::Array(_) => Ok(value.clone()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
                Err(Refusal::InvalidValue)
            }
        },
        // Dictionaries and opaque values are stored as sent
        Ty::Dict(_) | Ty::Opaque => Ok(value.clone()),
    }
}

/// The field a path names, when it is writable: a page member and, below it, plain members of nested objects.
fn resolve(path: &str) -> Option<(Vec<&str>, Ty, &'static str)> {
    let parts: Vec<&str> = path.split('.').collect();
    // The first segment must be on a destination page
    if !is_page_member(parts.first().copied().unwrap_or("")) {
        return None;
    }
    let mut cls = class("UploadersConfig")?;
    let mut found = None;
    // Walk the path through the schema
    for (i, part) in parts.iter().enumerate() {
        let field = cls.fields.iter().find(|f| f.key == *part)?;
        found = Some((field.ty, field.key));
        // Anything but the last segment must be an object to descend into
        if i + 1 < parts.len() {
            // One arm per case
            match field.ty {
                // A nested object continues with its own class
                Ty::Object(name) => cls = class(name)?,
                Ty::Bool
                | Ty::Int
                | Ty::Float
                | Ty::Str
                | Ty::Opaque
                | Ty::Enum(_)
                | Ty::Flags(_)
                | Ty::List(_)
                // Stop here: the rest does not apply
                | Ty::Dict(_) => return None,
            }
        }
    }
    let (ty, key) = found?;
    Some((parts, ty, key))
}

/// The value at `path` in `doc`.
fn read_path<'a>(doc: &'a Value, parts: &[&str]) -> Option<&'a Value> {
    let mut cur = doc;
    // Descend one member per segment
    for part in parts {
        cur = cur.as_object()?.get(part)?;
    }
    Some(cur)
}

/// Writes `value` at `path`, creating missing parents.
fn write_path(doc: &mut Value, parts: &[&str], value: Value) {
    // Without the expected shape there is nothing to do here
    let Some((last, parents)) = parts.split_last() else {
        // Stop here: the rest does not apply
        return;
    };
    let mut cur = doc;
    // Descend, creating the objects on the way
    for part in parents {
        // A non-object parent is replaced by an object
        if cur.as_object().is_none() {
            *cur = Value::Object(Object::new());
        }
        // Without the expected shape there is nothing to do here
        let Some(obj) = cur.as_object_mut() else {
            // Stop here: the rest does not apply
            return;
        };
        // A missing member is created
        if obj.get(part).is_none() {
            obj.insert(*part, Value::Object(Object::new()));
        }
        // Without the expected shape there is nothing to do here
        let Some(next) = obj.get_mut(part) else {
            // Stop here: the rest does not apply
            return;
        };
        cur = next;
    }
    // A non-object holder cannot take the member
    if cur.as_object().is_none() {
        *cur = Value::Object(Object::new());
    }
    // The final insert
    if let Some(obj) = cur.as_object_mut() {
        obj.insert(*last, value);
    }
}

impl UploaderConfig {
    /// A service over `store`; `is_configured` is the destination validator.
    pub fn new(store: Arc<dyn UploadersStore>, is_configured: Box<IsConfigured>) -> Self {
        Self {
            store,
            is_configured,
            listeners: Mutex::new(Vec::new()),
        }
    }

    /// Registers a listener of the `changed` event.
    pub fn on_changed(&self, listener: Box<dyn Fn() + Send + Sync>) {
        // A poisoned lock drops the registration
        if let Ok(mut l) = self.listeners.lock() {
            l.push(listener);
        }
    }

    /// Tells the listeners and schedules the save.
    fn changed(&self) {
        self.store.save_soon();
        // Tell every listener
        if let Ok(l) = self.listeners.lock() {
            // One call per listener
            for f in l.iter() {
                f();
            }
        }
    }

    /// The config for the window: secrets masked, accounts reduced to their state, plus `$status` (page id → ready).
    pub fn view(&self) -> Value {
        let doc = self.store.get();
        // One arm per case
        let mut out = match (class("UploadersConfig"), doc.as_object()) {
            (Some(cls), Some(obj)) => mask_object(cls, obj, None),
            (None, _) | (_, None) => Object::new(),
        };
        let mut status = Object::new();
        // A page is ready when one of its destinations passes the validator
        for p in PAGES {
            let ready = p.uploaders.iter().any(|id| (self.is_configured)(id, &doc));
            status.insert(p.id, Value::Bool(ready));
        }
        out.insert("$status", Value::Object(status));
        Value::Object(out)
    }

    /// What the destination `id` (`kind:Name`) still needs, under the stored settings: the engine knows, else the validator.
    pub fn setup_of(&self, id: &str, engine: Option<&UploadServices>) -> Setup {
        let doc = self.store.get();
        // The feature has no engine before it has a platform
        match engine {
            Some(engine) => engine.setup_of(id, &doc),
            None if (self.is_configured)(id, &doc) => Setup::Ready,
            None => Setup::Missing,
        }
    }

    /// Writes a field of a destination page.
    pub fn set(&self, path: &str, value: &Value) -> Result<(), Refusal> {
        // 1. Only fields of a destination page are writable
        let (parts, ty, key) = resolve(path).ok_or(Refusal::UnknownPath)?;
        // Accounts change through connect / disconnect; their profiles through the flow
        if let Ty::Object(name) = ty {
            // Read-only editors
            if is_account(name) || is_profile(name) {
                return Err(Refusal::UnknownPath);
            }
        }
        // 2. The value must suit the field
        let mut next = coerce(key, ty, value)?;
        // 3. A secret that came back masked was not touched
        if next.as_str() == Some(SECRET_MASK) {
            return Ok(());
        }
        // 4. Lists and folders may contain masked secrets of their items: restore them from the stored copy
        let mut doc = self.store.get();
        restore_masked(ty, &mut next, read_path(&doc, &parts));
        // 5. Write and schedule the save
        write_path(&mut doc, &parts, next);
        self.store.replace(doc);
        self.changed();
        Ok(())
    }

    /// Forgets the tokens of an account member (the account card's Disconnect).
    pub fn disconnect(&self, path: &str) -> Result<(), Refusal> {
        // Only account members can be disconnected
        let (parts, ty, _) = resolve(path).ok_or(Refusal::UnknownPath)?;
        // Without the expected shape there is nothing to do here
        let Ty::Object(name) = ty else {
            // Stop here: the rest does not apply
            return Err(Refusal::UnknownPath);
        };
        // A plain object is no account
        if !is_account(name) {
            return Err(Refusal::UnknownPath);
        }
        let mut doc = self.store.get();
        let mut account = read_path(&doc, &parts)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        // OAuth 2 keeps the client id and secret and loses the token; OAuth 1 loses the token set and keeps the consumer key
        if name == "OAuth2Info" {
            account.insert("Token", Value::Null);
        } else {
            // Each part of the OAuth 1 token set
            for k in [
                "AuthToken",
                "AuthSecret",
                "AuthVerifier",
                "UserToken",
                "UserSecret",
            ] {
                account.insert(k, Value::String(String::new()));
            }
        }
        write_path(&mut doc, &parts, Value::Object(account));
        self.store.replace(doc);
        self.changed();
        Ok(())
    }
}
