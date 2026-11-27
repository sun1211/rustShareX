//! Rust cards, their **Ports** lines and the `$TS` → Rust ownership map.
//!
//! Original: none. Ported from: `$TS tools/trace/lib.mjs` (`loadCards`, `loadStatuses`).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use super::ids::card_ids;

/// One Rust card read from a `phase-R*.md` file.
#[derive(Clone, Debug, Default)]
pub struct Card {
    /// Card id, e.g. `R0-05`.
    pub id: String,
    /// Heading text after the dot.
    pub title: String,
    /// Lane, size and fit text of the first bullet.
    pub lane: String,
    /// Size letter.
    pub size: String,
    /// Fit text.
    pub fit: String,
    /// Depends-on text as written.
    pub depends: String,
    /// Ports text as written (without `Also uses`).
    pub ports: String,
    /// `$TS` cards the card owns.
    pub port_cards: Vec<String>,
    /// Raw `Port from` text (the line of the card, if any).
    pub port_from: String,
}

/// True for `R<n>-<nn>` card ids.
fn is_rust_card(text: &str) -> bool {
    let mut parts = text.splitn(2, '-');
    let phase = parts.next().unwrap_or("");
    let number = parts.next().unwrap_or("");
    // `R` followed by one digit, then a dash and two digits (with an optional letter suffix).
    phase.len() == 2
        && phase.starts_with('R')
        && phase.chars().nth(1).is_some_and(|c| c.is_ascii_digit())
        && number.len() >= 2
        && number.chars().take(2).all(|c| c.is_ascii_digit())
}

/// Value of the bullet field `**name:**` within one line, up to the next ` · **` field.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!("**{name}:**");
    let start = line.find(&marker)? + marker.len();
    let rest = line.get(start..)?;
    // Fields of one bullet are separated by a middle dot and the next bold label.
    let end = rest.find(" · **").unwrap_or(rest.len());
    Some(rest.get(..end)?.trim())
}

/// Folder holding the phase files, `STATUS.md` and `module-map.md` (moved from `docs/plan`).
pub const PLAN_DIR: &str = "docs/plan/migrations_rust";

/// Parses all cards of the phase files under `<root>/`[`PLAN_DIR`].
pub fn load_cards(root: &Path) -> Result<Vec<Card>, String> {
    let dir = root.join(PLAN_DIR);
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("phase-R") && n.ends_with(".md"))
        })
        .collect();
    // Phase order R0..R9 is the filename order.
    files.sort();
    let mut cards = Vec::new();
    // Cards are parsed file by file.
    for file in files {
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut current: Option<Card> = None;
        // A card runs from its `### ` heading to the next heading.
        for line in text.lines() {
            // A new heading closes the previous card.
            if let Some(heading) = line.strip_prefix("### ") {
                cards.extend(current.take());
                let (id, title) = heading.split_once(" · ").unwrap_or((heading, ""));
                // Only `R…` headings are cards; other `###` sections are prose.
                if is_rust_card(id) {
                    current = Some(Card {
                        id: id.to_owned(),
                        title: title.trim().to_owned(),
                        ..Card::default()
                    });
                }
                continue;
            }
            // Lines before the first card heading belong to no card.
            let Some(card) = current.as_mut() else { continue };
            // Cards are written either one field per bullet or several fields on one bullet,
            // so every field is looked up on every bullet.
            if !line.starts_with("- **") {
                continue;
            }
            // Lane of the card.
            if let Some(v) = field(line, "Lane") {
                card.lane = v.to_owned();
            }
            // Size of the card.
            if let Some(v) = field(line, "Size") {
                card.size = v.to_owned();
            }
            // Fit of the card.
            if let Some(v) = field(line, "Fit") {
                card.fit = v.to_owned();
            }
            // Dependencies as written.
            if let Some(v) = field(line, "Depends on") {
                card.depends = v.to_owned();
            }
            // The owned `$TS` cards precede `Also uses` and `Port from`.
            if let Some(v) = field(line, "Ports") {
                card.ports = v.to_owned();
                card.port_cards = card_ids(v);
            }
            // `Port from` may follow `Ports` on the same bullet or sit on its own bullet.
            if let Some(v) = line.split("**Port from:**").nth(1) {
                card.port_from = v.trim().to_owned();
            }
        }
        cards.extend(current.take());
    }
    Ok(cards)
}

/// Status of each Rust card from `STATUS.md` (cell 8); missing cards are `todo`.
pub fn load_statuses(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let text = std::fs::read_to_string(root.join(PLAN_DIR).join("STATUS.md")).unwrap_or_default();
    // Each status row starts with a card id in its first cell.
    for line in text.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // Keep only rows whose first cell is a Rust card id.
        if cells.get(1).is_some_and(|c| is_rust_card(c)) {
            out.insert(
                cells[1].to_owned(),
                cells.get(8).copied().unwrap_or("").to_owned(),
            );
        }
    }
    out
}

/// `$TS` card → Rust cards that own it.
pub fn ownership(cards: &[Card]) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // Every Port entry of every card adds the card to the owners of that `$TS` card.
    for card in cards {
        for ts in &card.port_cards {
            map.entry(ts.clone()).or_default().push(card.id.clone());
        }
    }
    map
}

/// Expands `P8-00 … P8-09` style ranges and single ids of module-map §4 into card ids.
pub fn dropped(root: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(root.join(PLAN_DIR).join("module-map.md")).unwrap_or_default();
    let section = text.split("## 4.").nth(1).unwrap_or("");
    let section = section.split("\n## ").next().unwrap_or("");
    let mut out = Vec::new();
    // Each table row: first cell lists cards or a range, second cell the reason.
    for line in section.lines().filter(|l| l.starts_with("| P")) {
        let first = line.split('|').nth(1).unwrap_or("");
        let ids = card_ids(first);
        // A range has an ellipsis between exactly two ids of one phase.
        if first.contains('…') && ids.len() == 2 {
            let (a, b) = (&ids[0], &ids[1]);
            let prefix = a.split('-').next().unwrap_or("");
            let lo: u32 = a.split('-').nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
            let hi: u32 = b.split('-').nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
            out.extend((lo..=hi).map(|n| format!("{prefix}-{n:02}")));
        } else {
            out.extend(ids);
        }
    }
    out
}

/// Every `$TS` card id of the pinned tree (`git show <pin>:docs/plan/01-master-parity/phase-*.md`).
pub fn ts_cards(root: &Path) -> Result<Vec<String>, String> {
    let pin = std::fs::read_to_string(root.join("xtask/orig-pin.toml")).unwrap_or_default();
    // The `$TS` commit is the pinned short hash used everywhere else.
    let rev = if pin.contains("6f1119d1") {
        "6f1119d1"
    } else {
        "main"
    };
    let git = |args: &[&str]| -> Result<String, String> {
        let out = Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .map_err(|e| format!("git: {e}"))?;
        // A failed git call (unknown rev, no repo) is reported verbatim.
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let tree = format!("{rev}:docs/plan/01-master-parity");
    let listing = git(&["ls-tree", "--name-only", &tree])?;
    let mut ids = Vec::new();
    // Only the phase files hold card headings.
    for name in listing
        .lines()
        .filter(|n| n.starts_with("phase-") && n.ends_with(".md"))
    {
        let text = git(&["show", &format!("{tree}/{name}")])?;
        // Card headings look like `### P3-14 · Title`.
        for line in text.lines().filter_map(|l| l.strip_prefix("### ")) {
            // The first id of the heading names the card.
            if let Some(id) = card_ids(line.split(" · ").next().unwrap_or("")).first() {
                ids.push(id.clone());
            }
        }
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_card_ids_are_recognised() {
        // Criterion: `R0-05` and `R9-18` are cards; `P0-05` and `R10` are not.
        assert!(is_rust_card("R0-05") && is_rust_card("R9-18"));
        assert!(!is_rust_card("P0-05") && !is_rust_card("R10") && !is_rust_card("Rx-01"));
    }

    #[test]
    fn field_stops_at_the_next_label() {
        // Criterion: `Ports` value excludes the `Also uses` field that follows.
        let line = "- **Ports:** P1-09 · **Also uses:** P2-29";
        assert_eq!(field(line, "Ports"), Some("P1-09"));
    }
}
