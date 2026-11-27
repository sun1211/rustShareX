//! `cargo xtask port-count --card <id>`: `$TS` case count of a card's **Port from** tests vs Rust tagged tests
//! (test-migration.md §2 rule 3).
//!
//! Original: none. Ported from: nothing; new in the Rust plan.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::comments::collect_files;
use crate::trace::{load_cards, owned_rust_tests};

/// Runs `git <args>` in `root`; `None` when git fails (unknown path or revision).
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").current_dir(root).args(args).output().ok()?;
    // A non-zero exit means the path does not exist at that revision.
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Counts test cases in `$TS` source text: lines that open an `it(`, `test(` or `.each` case.
pub fn count_cases(text: &str) -> usize {
    text.lines()
        .map(str::trim_start)
        .filter(|l| {
            [
                "it(",
                "it.each",
                "test(",
                "test.each",
                "it.skip(",
                "it.only(",
                "test.skip(",
            ]
            .iter()
            .any(|p| l.starts_with(p))
        })
        .count()
}

/// True for `$TS` test files.
fn is_test_file(path: &str) -> bool {
    [".test.ts", ".test.tsx", ".test.mjs", ".spec.ts"]
        .iter()
        .any(|s| path.ends_with(s))
}

/// Backticked `$TS <path>` entries without an ellipsis (abbreviated paths cannot be resolved).
fn ts_paths(port_from: &str) -> Vec<String> {
    port_from
        .split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|code| code.strip_prefix("$TS "))
        .filter(|p| !p.contains('…'))
        .map(|p| p.trim().trim_end_matches('/').to_owned())
        .collect()
}

/// The key of one `$TS` case: the test file's stem and its 1-based position among the file's case openers.
fn case_key(file: &str, n: usize) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    format!("{}#{n}", name.split('.').next().unwrap_or(name))
}

/// Case keys named by `/// Ports: <card> <stem>#<n> ...` lines of the Rust sources, with the files that carry them.
fn tagged_ports(root: &Path, card: &str) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut files = Vec::new();
    collect_files(root, &mut files)?;
    let marker = format!("Ports: {card} ");
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // Read each Rust source once.
    for file in files {
        let rel = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        // The checker's own sources mention the syntax in docs and tests.
        if rel.starts_with("xtask/") {
            continue;
        }
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{rel}: {e}"))?;
        // Only comment lines carry the tag.
        for line in text.lines().map(str::trim_start).filter(|l| l.starts_with("//")) {
            // Lines without the marker are not tags.
            let Some(at) = line.find(&marker) else { continue };
            // Every `stem#n` word after the card id is one case.
            for key in line[at + marker.len()..]
                .split_whitespace()
                .filter(|w| w.contains('#'))
            {
                found.entry(key.to_owned()).or_default().push(rel.clone());
            }
        }
    }
    Ok(found)
}

/// Cases the handoff lists as `| stem#n | dropped ... |` or `| stem#n | deferred ... |`, with the first word of the status.
fn handoff_rows(root: &Path, card: &str) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(root.join(format!("docs/plan/migrations_rust/handoffs/{card}.md")))
        .unwrap_or_default();
    let mut rows = BTreeMap::new();
    // A table row has the key in its first cell and the status in its second.
    for line in text.lines().filter(|l| l.starts_with('|')) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // Cells: leading empty, key, status, ...
        if let (Some(key), Some(status)) = (cells.get(1), cells.get(2))
            && key.contains('#')
            && !key.contains(' ')
        {
            let word = status.split_whitespace().next().unwrap_or("").to_owned();
            // Ported cases are listed in the handoff too, but their proof is the tag.
            if word == "dropped" || word == "deferred" {
                rows.insert((*key).to_owned(), word);
            }
        }
    }
    rows
}

/// Checks that every `$TS` case is ported (tagged), dropped or deferred (handoff row), each exactly once.
/// Returns the three counts, or the list of problems.
fn reconcile(
    expected: &BTreeSet<String>,
    tags: &BTreeMap<String, Vec<String>>,
    rows: &BTreeMap<String, String>,
) -> Result<(usize, usize, usize), String> {
    let mut problems = Vec::new();
    // Each expected case needs exactly one home.
    for key in expected {
        let tagged = tags.get(key).map_or(0, Vec::len);
        let listed = usize::from(rows.contains_key(key));
        // Zero homes: a gap; two or more: a contradiction.
        if tagged + listed == 0 {
            problems.push(format!("{key}: not ported, dropped or deferred"));
        } else if tagged + listed > 1 {
            problems.push(format!("{key}: claimed {} times", tagged + listed));
        }
    }
    // A tag or row for a case the `$TS` files do not have is a typo.
    for key in tags.keys().chain(rows.keys()) {
        // Unknown keys are reported once.
        if !expected.contains(key) {
            problems.push(format!("{key}: no such `$TS` case"));
        }
    }
    // Any problem fails the check.
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let count = |word: &str| rows.values().filter(|w| *w == word).count();
    Ok((tags.len(), count("dropped"), count("deferred")))
}

/// Entry point.
pub fn run(args: &[String]) -> Result<(), String> {
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let root = PathBuf::from(value("--root").unwrap_or_else(|| ".".into()));
    let rev = value("--rev").unwrap_or_else(|| "6f1119d1".into());
    let id = value("--card").ok_or("usage: cargo xtask port-count --card <id>")?;
    let cards = load_cards(&root)?;
    let card = cards
        .iter()
        .find(|c| c.id == id)
        .ok_or(format!("unknown card {id}"))?;
    let mut ts_total = 0;
    let paths = ts_paths(&card.port_from);
    // All test files of the pinned `$TS` tree, listed once.
    let tree = git(&root, &["ls-tree", "-r", "--name-only", &rev]).unwrap_or_default();
    let tests: Vec<&str> = tree.lines().filter(|f| is_test_file(f)).collect();
    let mut chosen: Vec<&str> = Vec::new();
    // A path claims the tests below it and the tests named after its last segment (`test/**/<name>.test.ts`).
    for path in &paths {
        let name = path.rsplit('/').next().unwrap_or(path);
        let stem = name.split('.').next().unwrap_or(name);
        // Test every listed `$TS` test file against this path.
        for file in &tests {
            let below = file.starts_with(&format!("{path}/")) || *file == path.as_str();
            let named = file.rsplit('/').next().and_then(|n| n.split('.').next()) == Some(stem)
                || (file.contains("/test/") && file.contains(&format!("/{stem}/")));
            // Add each matching file once.
            if (below || named) && !chosen.contains(file) {
                chosen.push(file);
            }
        }
    }
    let mut expected = BTreeSet::new();
    // Count the cases of every chosen file.
    for file in chosen {
        let cases = git(&root, &["show", &format!("{rev}:{file}")]).map_or(0, |t| count_cases(&t));
        println!("  $TS {file}: {cases}");
        ts_total += cases;
        expected.extend((1..=cases).map(|n| case_key(file, n)));
    }
    let (rust_total, files) = owned_rust_tests(&root, &id)?;
    // Print one line per Rust file that carries a tag of the card.
    for (file, count) in &files {
        println!("  Rust {file}: {count}");
    }
    println!(
        "port-count {id}: $TS cases {ts_total} ({} resolvable paths) -> Rust tagged tests {rust_total}",
        paths.len()
    );
    let tags = tagged_ports(&root, &id)?;
    let rows = handoff_rows(&root, &id);
    // Cards that do not use `Ports:` tags or handoff rows keep the plain count above.
    if tags.is_empty() && rows.is_empty() {
        return Ok(());
    }
    let (ported, dropped, deferred) = reconcile(&expected, &tags, &rows)?;
    println!(
        "port-count {id}: ported {ported} + dropped {dropped} + deferred {deferred} = {ts_total} $TS cases"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_it_and_test_openers_only() {
        // Criterion: only case openers count; `describe` and `expect` lines do not.
        let text = "describe('x', () => {\n  it('a', () => {})\n  test.each([1])('b', () => {})\n  expect(it('no'))\n});\n";
        assert_eq!(count_cases(text), 2);
    }

    #[test]
    fn every_case_needs_exactly_one_home() {
        // Criterion: a gap, a double claim and an unknown key are all refused; a clean split is counted.
        let expected: BTreeSet<String> = ["a#1", "a#2", "a#3"].iter().map(|s| (*s).to_owned()).collect();
        let tags = BTreeMap::from([("a#1".to_owned(), vec!["f.rs".to_owned()])]);
        let rows = BTreeMap::from([
            ("a#2".to_owned(), "dropped".to_owned()),
            ("a#3".to_owned(), "deferred".to_owned()),
        ]);
        assert_eq!(reconcile(&expected, &tags, &rows), Ok((1, 1, 1)));
        // Edge: a#3 missing, a#2 claimed twice, z#9 unknown.
        let bad_rows = BTreeMap::from([
            ("a#2".to_owned(), "dropped".to_owned()),
            ("z#9".to_owned(), "dropped".to_owned()),
        ]);
        let bad_tags = BTreeMap::from([
            ("a#1".to_owned(), vec![]),
            ("a#2".to_owned(), vec!["f.rs".to_owned()]),
        ]);
        let err = reconcile(&expected, &bad_tags, &bad_rows).unwrap_err();
        assert!(
            err.contains("a#3: not ported") && err.contains("a#2: claimed 2") && err.contains("z#9: no such"),
            "{err}"
        );
    }

    #[test]
    fn only_full_ts_paths_are_resolved() {
        // Criterion: abbreviated `…` paths and `$ORIG` paths are skipped.
        let text = "`$TS packages/core/src/a/` + tests; `$TS …/b/`; `$ORIG X/y`";
        assert_eq!(ts_paths(text), ["packages/core/src/a"]);
    }
}
