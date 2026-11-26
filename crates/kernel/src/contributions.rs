//! Contribution tables: values features register at install time, keyed by type (architect §14, P5).

use crate::command::InstallError;
use std::any::{Any, TypeId};
use std::collections::HashMap;

struct Item {
    feature: &'static str,
    key: String,
    value: Box<dyn Any + Send + Sync>,
}

#[derive(Default)]
struct Table {
    type_name: &'static str,
    items: Vec<Item>,
}

/// Everything features contributed. Filled while features install, read-only afterwards.
#[derive(Default)]
pub struct Contributions {
    tables: HashMap<TypeId, Table>,
}

impl Contributions {
    /// Adds `value` of type `T` under `key`. Used by the installer only, so the tables are frozen after start-up.
    pub(crate) fn add<T: Send + Sync + 'static>(
        &mut self,
        feature: &'static str,
        key: String,
        value: T,
    ) -> Result<(), InstallError> {
        let table = self.tables.entry(TypeId::of::<T>()).or_insert_with(|| Table {
            type_name: std::any::type_name::<T>(),
            items: Vec::new(),
        });
        // One key means one contribution per type; the second registrant is the one that fails.
        if let Some(first) = table.items.iter().find(|i| i.key == key) {
            return Err(InstallError::DuplicateContribution {
                kind: table.type_name,
                key,
                first: first.feature.to_owned(),
                second: feature.to_owned(),
            });
        }
        table.items.push(Item {
            feature,
            key,
            value: Box::new(value),
        });
        Ok(())
    }

    /// All contributions of type `T` as `(key, feature, value)`, in install order.
    pub fn all<T: Send + Sync + 'static>(&self) -> Vec<(&str, &'static str, &T)> {
        // A type nobody contributed has no table.
        let Some(table) = self.tables.get(&TypeId::of::<T>()) else {
            return Vec::new();
        };
        table
            .items
            .iter()
            .filter_map(|i| {
                i.value
                    .downcast_ref::<T>()
                    .map(|v| (i.key.as_str(), i.feature, v))
            })
            .collect()
    }

    /// The contribution of type `T` registered under `key`.
    pub fn get<T: Send + Sync + 'static>(&self, key: &str) -> Option<&T> {
        self.all::<T>()
            .into_iter()
            .find(|(k, _, _)| *k == key)
            .map(|(_, _, v)| v)
    }
}
