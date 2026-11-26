//! `cargo xtask port-count --card <id>`: `$TS` case count of a card's **Port from** tests vs Rust tagged tests
//! (test-migration.md §2 rule 3).
//!
//! Original: none. Ported from: nothing; new in the Rust plan.

use std::path::{Path, PathBuf};
use std::process::Command;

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
    // Count the cases of every chosen file.
    for file in chosen {
        let cases = git(&root, &["show", &format!("{rev}:{file}")]).map_or(0, |t| count_cases(&t));
        println!("  $TS {file}: {cases}");
        ts_total += cases;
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
    fn only_full_ts_paths_are_resolved() {
        // Criterion: abbreviated `…` paths and `$ORIG` paths are skipped.
        let text = "`$TS packages/core/src/a/` + tests; `$TS …/b/`; `$ORIG X/y`";
        assert_eq!(ts_paths(text), ["packages/core/src/a"]);
    }
}
