//! The Destinations menu data: one radio list per uploader kind, read from and written to the default task settings.
//!
//! Original: `TaskSettings.*Destination`. Ported from: `$TS features/app-menu/destinations.ts`. The uploader catalog is
//! an input (the libraries layering keeps this crate independent of the uploader registry).

use crate::model::{DestinationItem, DestinationList};

/// The uploader kinds that have a destination list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DestinationKind {
    /// Image uploaders.
    Image,
    /// Text uploaders.
    Text,
    /// File uploaders.
    File,
    /// URL shorteners.
    Shortener,
    /// URL sharing services.
    Sharing,
}

impl DestinationKind {
    /// Every kind in menu order.
    pub const ALL: [DestinationKind; 5] = [
        DestinationKind::Image,
        DestinationKind::Text,
        DestinationKind::File,
        DestinationKind::Shortener,
        DestinationKind::Sharing,
    ];

    /// The category id used in item ids.
    pub const fn name(self) -> &'static str {
        // One name per kind
        match self {
            DestinationKind::Image => "image",
            DestinationKind::Text => "text",
            DestinationKind::File => "file",
            DestinationKind::Shortener => "shortener",
            DestinationKind::Sharing => "sharing",
        }
    }
}

/// One uploader of the catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    /// Its kind.
    pub kind: DestinationKind,
    /// The stored name.
    pub name: String,
    /// The display label.
    pub label: String,
}

/// The destination names of the default task settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DestinationDefaults {
    /// `ImageDestination`.
    pub image: String,
    /// `TextDestination`.
    pub text: String,
    /// `FileDestination`.
    pub file: String,
    /// `URLShortenerDestination`.
    pub shortener: String,
    /// `URLSharingServiceDestination`.
    pub sharing: String,
}

impl DestinationDefaults {
    /// The stored name of one kind.
    fn get(&self, kind: DestinationKind) -> &str {
        // The field that holds the chosen destination of each kind
        match kind {
            DestinationKind::Image => &self.image,
            DestinationKind::Text => &self.text,
            DestinationKind::File => &self.file,
            DestinationKind::Shortener => &self.shortener,
            DestinationKind::Sharing => &self.sharing,
        }
    }

    /// Replace the stored name of one kind.
    fn set(&mut self, kind: DestinationKind, name: &str) {
        // The field that holds the chosen destination of each kind
        match kind {
            DestinationKind::Image => self.image = name.to_owned(),
            DestinationKind::Text => self.text = name.to_owned(),
            DestinationKind::File => self.file = name.to_owned(),
            DestinationKind::Shortener => self.shortener = name.to_owned(),
            DestinationKind::Sharing => self.sharing = name.to_owned(),
        }
    }
}

/// The lists shown under Destinations; `selected` marks the destination named in the default task settings.
pub fn build_destination_lists(
    catalog: &[CatalogEntry],
    defaults: &DestinationDefaults,
) -> Vec<DestinationList> {
    DestinationKind::ALL
        .iter()
        .map(|kind| DestinationList {
            category: kind.name().to_owned(),
            label: format!("menu.destinations.{}", kind.name()),
            items: catalog
                .iter()
                .filter(|entry| entry.kind == *kind)
                .map(|entry| DestinationItem {
                    id: entry.name.clone(),
                    label: entry.label.clone(),
                    selected: defaults.get(*kind) == entry.name,
                })
                .collect(),
        })
        .collect()
}

/// The defaults with one kind's destination replaced; an unknown category or name changes nothing.
pub fn with_destination(
    defaults: &DestinationDefaults,
    catalog: &[CatalogEntry],
    category: &str,
    id: &str,
) -> DestinationDefaults {
    // An unknown category is ignored
    let Some(kind) = DestinationKind::ALL
        .iter()
        .copied()
        .find(|kind| kind.name() == category)
    else {
        // Nothing to change
        return defaults.clone();
    };
    // Only names of the catalog may be stored
    if !catalog.iter().any(|entry| entry.kind == kind && entry.name == id) {
        return defaults.clone();
    }
    let mut next = defaults.clone();
    next.set(kind, id);
    next
}
