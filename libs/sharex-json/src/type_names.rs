//! `$type` handling for polymorphic objects (effects).
//!
//! The original binder (`KnownTypesSerializationBinder`) writes the bare .NET class name with no assembly
//! (`"$type": "BrightnessImageEffect"`) and resolves it against a known-types list. The registry maps those names to
//! core ids and back; unknown names are kept verbatim so a rewrite never loses an effect.
//!
//! Ported from: `$TS packages/core/src/formats/sharex-json/type-names.ts`.

use std::collections::HashMap;

/// Two-way map between .NET type names and core ids.
#[derive(Clone, Debug, Default)]
pub struct TypeNameRegistry {
    forward: HashMap<String, String>,
    backward: HashMap<String, String>,
}

impl TypeNameRegistry {
    /// Builds the registry from `(dotnet name, core id)` pairs; a repeated name keeps its last pair.
    pub fn new<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut registry = Self::default();
        // Fill both directions
        for (name, id) in pairs {
            registry.forward.insert(name.to_owned(), id.to_owned());
            registry.backward.insert(id.to_owned(), name.to_owned());
        }
        registry
    }

    /// The core id of a .NET type name; `None` for unknown names (keep them raw).
    pub fn to_core_id(&self, dotnet_name: &str) -> Option<&str> {
        self.forward.get(dotnet_name).map(String::as_str)
    }

    /// The .NET type name of a core id.
    pub fn to_dotnet_name(&self, core_id: &str) -> Option<&str> {
        self.backward.get(core_id).map(String::as_str)
    }
}

/// Strips an assembly qualifier (`"Ns.Type, Assembly"` → `"Type"`) for files written by other builds.
pub fn bare_type_name(type_name: &str) -> &str {
    // Drop the ", Assembly" part, then the namespace
    let no_assembly = type_name.split(',').next().unwrap_or(type_name);
    let after_namespace = no_assembly.rsplit_once('.').map_or(no_assembly, |(_, name)| name);
    after_namespace.trim()
}
