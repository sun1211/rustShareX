//! `FakeAppMenus`: the menu bar and the Dock menu kept in memory (R-19).

use super::lock;
use crate::app_menus::{AppMenuEntry, AppMenus, check_entries};
use crate::error::PlatformResult;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct State {
    application: Vec<AppMenuEntry>,
    dock: Vec<AppMenuEntry>,
    // How many times each menu was replaced
    application_sets: u32,
    dock_sets: u32,
}

/// Remembers the menus it was given, after the checks the real ones make.
#[derive(Clone, Default)]
pub struct FakeAppMenus {
    state: Arc<Mutex<State>>,
}

impl FakeAppMenus {
    /// No menus yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The menu bar set last.
    pub fn application(&self) -> Vec<AppMenuEntry> {
        lock(&self.state).application.clone()
    }

    /// The Dock menu set last.
    pub fn dock(&self) -> Vec<AppMenuEntry> {
        lock(&self.state).dock.clone()
    }

    /// How many times the menu bar was replaced.
    pub fn application_sets(&self) -> u32 {
        lock(&self.state).application_sets
    }

    /// How many times the Dock menu was replaced.
    pub fn dock_sets(&self) -> u32 {
        lock(&self.state).dock_sets
    }

    /// The id of the first row with `label`, in the menu bar and then the Dock menu: what a test sends back as a click.
    pub fn id_of(&self, label: &str) -> Option<String> {
        let state = lock(&self.state);
        find_id(&state.application, label).or_else(|| find_id(&state.dock, label))
    }
}

/// The id of the first row labelled `label` in `entries`, depth first.
fn find_id(entries: &[AppMenuEntry], label: &str) -> Option<String> {
    // Visit each entry in order
    entries.iter().find_map(|entry| match entry {
        AppMenuEntry::Item { id, label: text, .. } if text == label => Some(id.clone()),
        AppMenuEntry::Submenu { items, .. } => find_id(items, label),
        // Other rows (and rows with another label) hold no match
        AppMenuEntry::Item { .. } | AppMenuEntry::Standard { .. } | AppMenuEntry::Separator => None,
    })
}

impl AppMenus for FakeAppMenus {
    fn set_application_menu(&self, entries: Vec<AppMenuEntry>) -> PlatformResult<()> {
        // The same refusal as the real menu: the old one stays
        check_entries(&entries)?;
        let mut state = lock(&self.state);
        state.application = entries;
        state.application_sets += 1;
        Ok(())
    }

    fn set_dock_menu(&self, entries: Vec<AppMenuEntry>) -> PlatformResult<()> {
        // The same refusal as the menu bar: the old menu stays
        check_entries(&entries)?;
        let mut state = lock(&self.state);
        state.dock = entries;
        state.dock_sets += 1;
        Ok(())
    }
}
