//! Reads the F, FS and S ids with their `$TS` owner cards from the inventory, the flow tables and the design index.
//!
//! Original: none. Ported from: `$TS tools/check-trace.mjs` (id sources), `gen_trace.py`.

use std::path::Path;

/// Which document an id comes from; decides its test requirements.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Function id of the inventory (`F-…`).
    Function,
    /// Flow scenario id (`FS-…`).
    Scenario,
    /// Screen id of the design index (`S-…`).
    Screen,
    /// Requirement of plan v8 (`F-RL-…`).
    Studio,
}

/// One traceable id with the `$TS` cards that own it.
#[derive(Clone, Debug)]
pub struct Item {
    /// The id text, e.g. `F-RGN-07`.
    pub id: String,
    /// Source kind.
    pub kind: Kind,
    /// `$TS` owner cards (unit and E2E columns); the plan v8 cards for a Studio requirement.
    pub owners: Vec<String>,
}

/// Extracts every `P<n>-<nn>[a-z]` card id of a text, expanding nothing.
pub fn card_ids(text: &str) -> Vec<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    // Hand-rolled scan: `P`, 1-2 digits, `-`, 1-3 digits, optional lowercase letter, on a word boundary.
    while i < bytes.len() {
        // A candidate starts at a `P` that is not inside a longer word.
        let boundary = i == 0 || !bytes.get(i - 1).is_some_and(|c| c.is_alphanumeric());
        // A candidate must start at a word boundary on a `P`.
        if boundary && bytes.get(i) == Some(&'P') {
            let mut j = i + 1;
            let digits = |j: &mut usize| {
                let start = *j;
                // Consume the digit run.
                while bytes.get(*j).is_some_and(char::is_ascii_digit) {
                    *j += 1;
                }
                *j - start
            };
            let first = digits(&mut j);
            // Both number groups must be present, separated by a dash.
            if (1..=2).contains(&first) && bytes.get(j) == Some(&'-') {
                j += 1;
                let second = digits(&mut j);
                // An optional lowercase suffix such as `P1-05b`.
                if bytes.get(j).is_some_and(char::is_ascii_lowercase) {
                    j += 1;
                }
                // The id must end at a boundary.
                let ends = !bytes.get(j).is_some_and(|c| c.is_alphanumeric());
                // Both groups present and the id ends on a boundary.
                if (1..=3).contains(&second) && ends {
                    out.push(bytes[i..j].iter().collect());
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// Splits a markdown table row into trimmed cells (without the empty edge cells).
pub fn cells(line: &str) -> Vec<&str> {
    let trimmed = line.trim();
    // Only table rows have a leading pipe.
    if !trimmed.starts_with('|') {
        return Vec::new();
    }
    trimmed.trim_matches('|').split('|').map(str::trim).collect()
}

/// True for the id shapes a row may start with.
fn id_matches(cell: &str, kind: Kind) -> bool {
    let plain = cell.trim_matches('`');
    // Each kind has its own prefix and a numeric tail (screens end in a number too).
    let prefix_ok = match kind {
        Kind::Function | Kind::Studio => plain.starts_with("F-"),
        Kind::Scenario => plain.starts_with("FS-"),
        Kind::Screen => plain.starts_with("S-"),
    };
    // Screens may end in a letter (`S-SET-01a`); a range row ends in digits after `..`.
    prefix_ok && plain.chars().last().is_some_and(|c| c.is_ascii_alphanumeric()) && !plain.contains(' ')
}

/// Expands `F-PIPE-04..25` into `F-PIPE-04 … F-PIPE-25`, keeping the zero padding; other ids stand alone.
pub fn expand(id: &str) -> Vec<String> {
    // No `..` means a single id.
    let Some((head, last)) = id.split_once("..") else {
        return vec![id.to_owned()];
    };
    // Split the first id into its prefix and numeric tail.
    let split = head.rfind('-').map_or(0, |i| i + 1);
    let (prefix, first) = head.split_at(split);
    // A non-numeric range cannot be expanded.
    let (Ok(lo), Ok(hi)) = (first.parse::<u32>(), last.parse::<u32>()) else {
        return vec![id.to_owned()];
    };
    // Keep the width of the first number so `04` stays `04`.
    (lo..=hi)
        .map(|n| format!("{prefix}{n:0width$}", width = first.len()))
        .collect()
}

/// Parses rows of one markdown file whose first cell is an id of `kind`; `owner_cols` lists the owner cells.
fn parse_file(path: &Path, kind: Kind, owner_cols: &[usize]) -> Result<Vec<Item>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut items = Vec::new();
    // One table row per id.
    for line in text.lines() {
        let row = cells(line);
        // Rows without a first cell are skipped.
        let Some(first) = row.first() else { continue };
        // Header, separator and prose rows do not start with an id.
        if !id_matches(first, kind) {
            continue;
        }
        let mut owners = Vec::new();
        // Collect the `$TS` cards of the owner columns, dropping repeats.
        for col in owner_cols {
            for card in card_ids(row.get(*col).copied().unwrap_or("")) {
                // Owner cards are listed once each.
                if !owners.contains(&card) {
                    owners.push(card);
                }
            }
        }
        // Inventory sections F-DST and F-T put the `$TS` card after the source columns, so a
        // row with no card in its owner columns is searched in the cells to their right.
        if owners.is_empty() && kind == Kind::Function {
            let from = owner_cols.iter().max().map_or(1, |c| c + 1);
            // Each later cell may name a card.
            for cell in row.iter().skip(from) {
                // Add each card once.
                for card in card_ids(cell) {
                    // Skip repeats.
                    if !owners.contains(&card) {
                        owners.push(card);
                    }
                }
            }
        }
        // A range row (`F-PIPE-04..25`) stands for every id of the range.
        for id in expand(first.trim_matches('`')) {
            items.push(Item {
                id,
                kind,
                owners: owners.clone(),
            });
        }
    }
    Ok(items)
}

/// Every item of the repository docs: inventory (F), `docs/flow/*.md` (FS), the design index (S) and plan v8 (F-RL).
pub fn load(root: &Path) -> Result<Vec<Item>, String> {
    let mut items = parse_file(
        &root.join("docs/review/sharex-functionality-inventory.md"),
        Kind::Function,
        &[3],
    )?;
    let mut flows: Vec<_> = std::fs::read_dir(root.join("docs/flow"))
        .map_err(|e| format!("docs/flow: {e}"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    // A stable order keeps the generated matrix diff-free.
    flows.sort();
    // Scenario tables list the unit owners in column 2 and the E2E owner in column 3.
    for flow in flows {
        items.extend(parse_file(&flow, Kind::Scenario, &[2, 3])?);
    }
    // The design index lists owners in columns 3 (build) and 4 (E2E).
    items.extend(parse_file(
        &root.join("docs/design/README.md"),
        Kind::Screen,
        &[3, 4],
    )?);
    items.extend(super::studio::load(root));
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_ids_finds_cards_and_ignores_prose() {
        // Criterion: ids with suffixes are found; `P3` words and `ZP1-02` are not ids.
        assert_eq!(card_ids("P1-33, P1-05b · P8-00"), ["P1-33", "P1-05b", "P8-00"]);
        assert!(card_ids("ZP1-02 and P12 and PNG-1").is_empty());
    }

    #[test]
    fn ranges_expand_with_padding() {
        // Criterion: `F-PIPE-04..06` yields three padded ids; a plain id is unchanged.
        assert_eq!(expand("F-PIPE-04..06"), ["F-PIPE-04", "F-PIPE-05", "F-PIPE-06"]);
        assert_eq!(expand("S-SET-01a"), ["S-SET-01a"]);
    }

    #[test]
    fn rows_become_items_with_owner_cards() {
        // Criterion: a flow row yields the id and the cards of both owner columns.
        let dir = std::env::temp_dir().join(format!("xtask-ids-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("flow.md");
        std::fs::write(
            &file,
            "| ID | d | u | e |\n|---|---|---|---|\n| FS-01-01 | text | P1-22, P3-03 | P3-27 |\n",
        )
        .unwrap();
        let items = parse_file(&file, Kind::Scenario, &[2, 3]).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].owners, ["P1-22", "P3-03", "P3-27"]);
    }

    #[test]
    fn inventory_rows_with_the_card_right_of_the_sources_keep_their_owner() {
        // Criterion: F-DST and F-T rows carry the `$TS` card in a later column than the other F rows.
        let dir = std::env::temp_dir().join(format!("xtask-ids-late-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("inventory.md");
        std::fs::write(
            &file,
            "| F-DST-001 | Image | `image:Imgur` | `Imgur` | 10 §4 | P5-06 | live |\n| F-T-04 | Picker | magnifier | 15 §3 | P7-04 |\n| F-AAA-01 | t | x | P1-01 | |\n",
        )
        .unwrap();
        let items = parse_file(&file, Kind::Function, &[3]).unwrap();
        assert_eq!(items[0].owners, ["P5-06"]);
        assert_eq!(items[1].owners, ["P7-04"]);
        assert_eq!(items[2].owners, ["P1-01"]);
    }
}
