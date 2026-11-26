//! Secrets in `.sxcu` files: header, argument and parameter values whose name looks like a credential move to the
//! secret store on import and come back on export or when an upload runs.
//!
//! Ported from: `$TS secrets.ts` (rebuild decision, flow 09 §1).

use regex::Regex;

use crate::item::Item;

/// The three dictionaries of an item that can hold secrets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretGroup {
    /// Query parameters.
    Parameters,
    /// Headers.
    Headers,
    /// Form arguments.
    Arguments,
}

/// `Authorization`, `*token*`, `*key*`, `*secret*`, `*password*`, case-insensitive.
pub fn is_secret_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["authorization", "token", "key", "secret", "password"]
        .iter()
        .any(|word| lower.contains(word))
}

/// The id inside a `{secret:<id>}` reference, when the whole value is one.
fn reference_id(value: &str) -> Option<String> {
    // The whole value must be one `{secret:id}` reference
    let reference = Regex::new(r"^\{secret:([^}]+)\}$").ok()?;
    reference
        .captures(value)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_owned())
}

/// The three groups of an item, mutable.
fn groups(item: &mut Item) -> [(SecretGroup, &mut Vec<(String, String)>); 3] {
    [
        (SecretGroup::Parameters, &mut item.parameters),
        (SecretGroup::Headers, &mut item.headers),
        (SecretGroup::Arguments, &mut item.arguments),
    ]
}

/// Moves every secret value out of the item; `id_for` names a secret (unique per item, stable for the same field).
/// Returns the item with references and the (id, value) pairs to store.
pub fn extract_secrets(
    item: &Item,
    id_for: &dyn Fn(SecretGroup, &str) -> String,
) -> (Item, Vec<(String, String)>) {
    let mut result = item.clone();
    let mut secrets = Vec::new();
    // Each of the three dictionaries
    for (group, pairs) in groups(&mut result) {
        for (name, value) in pairs.iter_mut() {
            // A secret name with a value that is not empty or already a reference is replaced
            if !value.is_empty() && is_secret_name(name) && reference_id(value).is_none() {
                let id = id_for(group, name);
                secrets.push((id.clone(), std::mem::take(value)));
                *value = format!("{{secret:{id}}}");
            }
        }
    }
    (result, secrets)
}

/// Puts the secrets back in; a reference without a secret stays as it is.
pub fn inline_secrets(item: &Item, secret_for: &dyn Fn(&str) -> Option<String>) -> Item {
    let mut result = item.clone();
    // Every group of pairs is visited
    for (_, pairs) in groups(&mut result) {
        // Every value of the group is checked
        for (_, value) in pairs.iter_mut() {
            // Only whole-value references with a known secret are replaced
            if let Some(secret) = reference_id(value).and_then(|id| secret_for(&id)) {
                *value = secret;
            }
        }
    }
    result
}

/// Whether any secret-named value still holds a plain credential (the export warning).
pub fn has_inline_secrets(item: &Item) -> bool {
    let mut copy = item.clone();
    groups(&mut copy).iter().any(|(_, pairs)| {
        pairs
            .iter()
            .any(|(name, value)| !value.is_empty() && is_secret_name(name) && reference_id(value).is_none())
    })
}
