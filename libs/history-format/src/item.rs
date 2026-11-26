//! The history data model: one stored item, its tags and the Favorite rule.
//!
//! Original: `HistoryLib/Models/HistoryItem`. Ported from: `$TS domain/models` `HistoryItem`, `interfaces/history-store.ts`.

/// The tag whose presence (value null) marks an item as a favorite.
pub const FAVORITE_TAG: &str = "Favorite";

/// Ordered tags; a tag may have no value (`None`), which is how Favorite is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags(Vec<(String, Option<String>)>);

impl Tags {
    /// An empty tag set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a tag; an existing key keeps its position and takes the new value (dictionary semantics).
    pub fn insert(&mut self, key: impl Into<String>, value: Option<String>) {
        let key = key.into();
        // An existing key is overwritten in place
        if let Some(slot) = self.0.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.0.push((key, value));
        }
    }

    /// Removes a tag; reports whether it existed.
    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|(k, _)| k != key);
        self.0.len() != before
    }

    /// Whether the key is present (even without a value).
    pub fn contains_key(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    /// The value of a tag: `None` when absent, `Some(None)` when present without a value.
    pub fn get(&self, key: &str) -> Option<Option<&str>> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_deref())
    }

    /// The tags in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_deref()))
    }

    /// The number of tags.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no tags.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<K: Into<String>> FromIterator<(K, Option<String>)> for Tags {
    fn from_iter<I: IntoIterator<Item = (K, Option<String>)>>(iter: I) -> Self {
        let mut tags = Self::new();
        // Collecting goes through `insert` so duplicate keys collapse
        for (key, value) in iter {
            tags.insert(key, value);
        }
        tags
    }
}

/// One history entry; empty strings are never stored (`None` instead), as in the original.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryItem {
    /// File name.
    pub file_name: Option<String>,
    /// Full path of the saved file.
    pub file_path: Option<String>,
    /// The `DateTime.ToString("o")` text, kept verbatim.
    pub date_time: Option<String>,
    /// Data type: Image, Text, URL, File…
    pub item_type: Option<String>,
    /// Upload host.
    pub host: Option<String>,
    /// Result URL.
    pub url: Option<String>,
    /// Thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    pub deletion_url: Option<String>,
    /// Shortened URL.
    pub shortened_url: Option<String>,
    /// Tags (WindowTitle, ProcessName, Favorite…).
    pub tags: Option<Tags>,
}

impl HistoryItem {
    /// Original: `HistoryItem.Favorite` getter: the Favorite key is present.
    pub fn favorite(&self) -> bool {
        self.tags.as_ref().is_some_and(|t| t.contains_key(FAVORITE_TAG))
    }

    /// Original: `HistoryItem.Favorite` setter: adds the key with no value, or removes it.
    pub fn set_favorite(&mut self, favorite: bool) {
        let tags = self.tags.get_or_insert_with(Tags::new);
        // Turning it on stores a valueless tag; off removes the key
        if favorite {
            tags.insert(FAVORITE_TAG, None);
        } else {
            tags.remove(FAVORITE_TAG);
        }
    }
}

/// A stored row: the item plus its database id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryRecord {
    /// Database id.
    pub id: i64,
    /// The item.
    pub item: HistoryItem,
}

impl std::borrow::Borrow<HistoryItem> for HistoryRecord {
    fn borrow(&self) -> &HistoryItem {
        &self.item
    }
}

/// Maps an empty string to `None` (the original never stores empty strings).
pub(crate) fn non_empty(value: Option<&str>) -> Option<String> {
    value.filter(|v| !v.is_empty()).map(str::to_owned)
}
