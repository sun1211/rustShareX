//! Reads the plan v8 (Studio recording, ADR 0025) requirement ids with their cards and card states.
//!
//! Original: none. New: a requirement `RL-REC-01` is tagged in tests as `F-RL-REC-01`.

use std::collections::BTreeMap;
use std::path::Path;

use super::ids::{Item, Kind, cells, expand};

/// Folder of plan v8.
const PLAN_DIR: &str = "docs/plan/v8";

/// The requirement ids named in a card's `Req` line, with ranges (`RL-LK-01..04`) expanded.
fn requirement_ids(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
        .filter(|word| word.starts_with("RL-"))
        .flat_map(|word| expand(word.trim_end_matches('.')))
        .collect()
}

/// Requirement id → cards that list it in their `Req` line.
fn owners(plan: &str) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut card = String::new();
    // A card runs from its `#### <id> · <title>` heading to the next one.
    for line in plan.lines() {
        // A heading names the card of the lines below it.
        if let Some(heading) = line.strip_prefix("#### ") {
            card = heading.split(" · ").next().unwrap_or("").trim().to_owned();
        }
        // Only the `Req` bullet assigns requirements to the card.
        if let Some(text) = line.strip_prefix("- **Req:**") {
            // Each named requirement gets the card as an owner.
            for id in requirement_ids(text) {
                map.entry(id).or_default().push(card.clone());
            }
        }
    }
    map
}

/// Every requirement of the plan as a traceable item; a repository without the plan has none.
pub fn load(root: &Path) -> Vec<Item> {
    let read = |name: &str| std::fs::read_to_string(root.join(PLAN_DIR).join(name)).unwrap_or_default();
    let owners = owners(&read("PLAN.md"));
    read("REQUIREMENTS.md")
        .lines()
        .filter_map(|line| cells(line).first().map(|cell| (*cell).to_owned()))
        .filter(|id| id.starts_with("RL-"))
        .map(|id| Item {
            owners: owners.get(&id).cloned().unwrap_or_default(),
            id: format!("F-{id}"),
            kind: Kind::Studio,
        })
        .collect()
}

/// State of each card from the ledger, in the words of `STATUS.md` (`DONE` is `done`).
pub fn load_statuses(root: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(root.join(PLAN_DIR).join("TASKS.md")).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let row = cells(line);
            // Columns: id, title, req, depends on, files, state.
            Some(((*row.first()?).to_owned(), row.get(5)?.to_ascii_lowercase()))
        })
        .collect()
}
