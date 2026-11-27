//! `cargo xtask status`: regenerates the rows of `docs/plan/migrations_rust/STATUS.md` from the phase files (card R0-05).
//!
//! Original: none. Ported from: the one-off generator that produced the first table.

use std::path::PathBuf;

use crate::trace::{Card, load_cards};

/// The generated cells of a row (ID … Ports); Status, Owner and Notes are kept from the old row.
fn generated(card: &Card) -> String {
    // Render the generated cells; `—` stands for an empty field.
    let or_dash = |text: &str| {
        // An empty field is shown as an em dash.
        if text.is_empty() {
            "—".to_owned()
        } else {
            text.to_owned()
        }
    };
    format!(
        "| {} | {} | {} | {} | {} | {} | {} |",
        card.id,
        card.title,
        card.lane,
        card.size,
        card.fit,
        or_dash(&card.depends),
        or_dash(&card.ports)
    )
}

/// Rewrites STATUS.md text: known rows get fresh generated cells, new cards are appended after their phase.
pub fn regenerate(text: &str, cards: &[Card]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    // Process cards in phase-file order.
    for card in cards {
        let prefix = format!("| {} |", card.id);
        // An existing row keeps its last three cells (status, owner, notes).
        if let Some(line) = lines.iter_mut().find(|l| l.starts_with(&prefix)) {
            let cells: Vec<&str> = line.split('|').collect();
            let tail: Vec<&str> = cells.iter().skip(8).copied().collect();
            *line = format!("{}{}", generated(card), tail.join("|"));
            continue;
        }
        // A new card is inserted after the last row of its phase (or at the end of the table).
        let phase = format!("| {}-", card.id.split('-').next().unwrap_or(""));
        let at = lines
            .iter()
            .rposition(|l| l.starts_with(&phase))
            .map_or(lines.len(), |i| i + 1);
        lines.insert(at, format!("{} todo |  |  |", generated(card)));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Entry point: rewrites the file, or with `--check` fails when it is out of date.
pub fn run(args: &[String]) -> Result<(), String> {
    let root = args
        .iter()
        .position(|a| a == "--root")
        .and_then(|i| args.get(i + 1))
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    let path = root.join(crate::trace::ports::PLAN_DIR).join("STATUS.md");
    let old = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = regenerate(&old, &load_cards(&root)?);
    // --check is the CI form: it never writes.
    if args.iter().any(|a| a == "--check") {
        return if new == old {
            println!("xtask status: up to date");
            Ok(())
        } else {
            Err("STATUS.md is out of date; run `cargo xtask status`".into())
        };
    }
    std::fs::write(&path, &new).map_err(|e| e.to_string())?;
    println!("xtask status: {} cards", load_cards(&root)?.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, size: &str) -> Card {
        Card {
            id: id.into(),
            title: "T".into(),
            lane: "CORE".into(),
            size: size.into(),
            fit: "any".into(),
            ports: "P1-01".into(),
            ..Card::default()
        }
    }

    #[test]
    fn existing_rows_keep_status_owner_and_notes() {
        // Criterion: the size is refreshed from the card while `done | me | note` survives.
        let old = "| R1-01 | T | CORE | S | any | — | P1-01 | done | me | note |\n";
        let new = regenerate(old, &[card("R1-01", "L")]);
        assert_eq!(
            new,
            "| R1-01 | T | CORE | L | any | — | P1-01 | done | me | note |\n"
        );
    }

    #[test]
    fn new_cards_are_inserted_after_their_phase_as_todo() {
        // Criterion: R1-02 lands after R1-01 and before R2-01.
        let old = "| R1-01 | T | CORE | S | any | — | P1-01 | done | me | |\n| R2-01 | T | CORE | S | any | — | P1-01 | todo |  |  |\n";
        let new = regenerate(old, &[card("R1-01", "S"), card("R1-02", "S"), card("R2-01", "S")]);
        let ids: Vec<&str> = new
            .lines()
            .filter_map(|l| l.split('|').nth(1))
            .map(str::trim)
            .collect();
        assert_eq!(ids, ["R1-01", "R1-02", "R2-01"]);
    }
}
