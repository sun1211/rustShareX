//! Scans Rust sources for `/// Covers: [ID]…` tags and classifies each as unit, E2E or visual.
//!
//! Original: none. Ported from: `$TS tools/trace/lib.mjs` (`scanTests`, `findRangeTags`).

use std::collections::BTreeMap;
use std::path::Path;

use crate::comments::collect_files;

/// Test kind of a tagged file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// Anything outside the E2E folder.
    Unit,
    /// Under `apps/desktop/tests/e2e/`.
    E2e,
    /// Under `apps/desktop/tests/e2e/visual/` or named `visual_*.rs`.
    Visual,
}

/// Files that carry a tag, per side.
#[derive(Default, Clone, Debug)]
pub struct Coverage {
    /// Unit-test files.
    pub unit: Vec<String>,
    /// E2E-test files.
    pub e2e: Vec<String>,
    /// Visual-test files.
    pub visual: Vec<String>,
}

/// Result of a scan: coverage per id and the offending range tags.
#[derive(Default, Debug)]
pub struct Scan {
    /// Coverage per id.
    pub tags: BTreeMap<String, Coverage>,
    /// `file: [F-X-01..05]` entries; ranges earn no coverage and are refused.
    pub ranges: Vec<String>,
    /// Number of `#[test]` items per file that carries at least one tag.
    pub test_counts: BTreeMap<String, usize>,
    /// Ids tagged in each file.
    pub file_ids: BTreeMap<String, Vec<String>>,
}

/// Classifies a repo-relative path.
pub fn side_of(rel: &str) -> Side {
    // The visual suites live in their own sub-folder or carry a `visual_` prefix.
    if rel.contains("/tests/e2e/visual/") || rel.rsplit('/').next().is_some_and(|n| n.starts_with("visual_"))
    {
        Side::Visual
    // Everything else under tests/e2e is E2E.
    } else if rel.contains("apps/desktop/tests/e2e/") {
        Side::E2e
    } else {
        Side::Unit
    }
}

/// Bracketed ids of one line, with a flag for range forms (`[F-ED-05..24]`).
fn bracket_ids(line: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut rest = line;
    // Walk every `[...]` group of the line.
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        // An unclosed bracket ends the scan of the line.
        let Some(close) = after.find(']') else { break };
        let body = &after[..close];
        let is_id = (body.starts_with("F-") || body.starts_with("FS-") || body.starts_with("S-"))
            && body
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
        // Only well-formed id characters count; prose in brackets is skipped.
        if is_id {
            out.push((body.to_owned(), body.contains("..")));
        }
        rest = &after[close + 1..];
    }
    out
}

/// Ids read from `Covers:` comments that wait for the item they document.
#[derive(Default)]
struct Pending {
    /// Exact ids queued since the last item.
    ids: Vec<String>,
    /// An `#[ignore]` attribute was seen since the last item: the test does not run, so it covers nothing.
    ignored: bool,
}

/// Records the queued ids of one item for `rel`, unless the item is ignored; always empties the queue.
fn commit(scan: &mut Scan, rel: &str, side: Side, pending: &mut Pending, ids_here: &mut Vec<String>) {
    let queued = std::mem::take(&mut pending.ids);
    let ignored = std::mem::take(&mut pending.ignored);
    // An ignored test never runs, so a panic! stub or a placeholder body must not count as coverage.
    if ignored {
        return;
    }
    // Record each queued id under the side of the file.
    for id in queued {
        let entry = scan.tags.entry(id.clone()).or_default();
        // Pick the list of the file side.
        let list = match side {
            Side::Unit => &mut entry.unit,
            Side::E2e => &mut entry.e2e,
            Side::Visual => &mut entry.visual,
        };
        // One file counts once per id.
        if !list.iter().any(|f| f == rel) {
            list.push(rel.to_owned());
        }
        ids_here.push(id);
    }
}

/// Scans every `.rs` file below `root` (fixtures, target and spikes are skipped by the shared walker).
///
/// A tag on an `#[ignore]`d test earns no coverage: that test does not run in `cargo test` or `cargo xtask e2e`.
pub fn scan(root: &Path) -> Result<Scan, String> {
    let mut files = Vec::new();
    collect_files(root, &mut files)?;
    let mut scan = Scan::default();
    // Scan each Rust file once.
    for file in files {
        let rel = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        // The checker's own sources mention the tag syntax in docs and tests.
        if rel.starts_with("xtask/") {
            continue;
        }
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{rel}: {e}"))?;
        let side = side_of(&rel);
        let mut tests = 0;
        let mut ids_here = Vec::new();
        let mut pending = Pending::default();
        // Check each line for test items, attributes and tags.
        for line in text.lines() {
            let trimmed = line.trim_start();
            // Count test items for `port-count` (ignored ones too: only coverage is discounted).
            if trimmed.starts_with("#[test]") || trimmed.starts_with("#[test_case") {
                tests += 1;
            }
            // Comment lines sit above the item; only `Covers:` ones carry tags.
            if trimmed.starts_with("//") {
                // Queue the ids until the item below the comment shows whether it is ignored.
                for (id, is_range) in bracket_ids(trimmed)
                    .into_iter()
                    .filter(|_| trimmed.contains("Covers:"))
                {
                    // A range tag claims many ids and earns none; it is refused even on an ignored test.
                    if is_range {
                        scan.ranges.push(format!("{rel}: [{id}]"));
                    } else {
                        pending.ids.push(id);
                    }
                }
                continue;
            }
            // Attributes sit between the comment and the item.
            if trimmed.starts_with("#[") {
                // `#[ignore]` and `#[ignore = "reason"]` mark the item below as not running.
                pending.ignored |= trimmed.starts_with("#[ignore");
                // A plain attribute keeps waiting for its item; a one-line item (`#[test] fn t() {}`) ends here.
                if !trimmed.contains("fn ") {
                    continue;
                }
            }
            // Any other line is the item (or code) the queued tags belong to.
            commit(&mut scan, &rel, side, &mut pending, &mut ids_here);
        }
        // Tags at the very end of a file belong to no item and count as before.
        commit(&mut scan, &rel, side, &mut pending, &mut ids_here);
        // Remember per-file counts only for files that carry tags.
        if !ids_here.is_empty() {
            scan.test_counts.insert(rel.clone(), tests);
            scan.file_ids.insert(rel, ids_here);
        }
    }
    Ok(scan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2e_folder_counts_as_e2e_and_visual_as_visual() {
        // Criterion (R0-05 acceptance): a file under apps/desktop/tests/e2e is E2E for its tag.
        assert_eq!(side_of("apps/desktop/tests/e2e/capture.rs"), Side::E2e);
        assert_eq!(side_of("apps/desktop/tests/e2e/visual/shell.rs"), Side::Visual);
        assert_eq!(side_of("features/capture/src/lib.rs"), Side::Unit);
    }

    /// Writes `text` as `rel` below a fresh temp root and scans it.
    fn scan_text(tag: &str, rel: &str, text: &str) -> Scan {
        // One folder per test so parallel tests never see each other's files
        let root = std::env::temp_dir().join(format!("xtask-tags-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let scan = scan(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        scan
    }

    /// The ids that earned coverage, sorted.
    fn covered(scan: &Scan) -> Vec<&str> {
        scan.tags.keys().map(String::as_str).collect()
    }

    #[test]
    fn an_ignored_test_earns_no_coverage() {
        // Criterion (Stage A3): a `Covers:` tag on an `#[ignore]`d test does not count, whatever its body is.
        let text = "/// Covers: [F-AAA-01]\n#[test]\n#[ignore = \"needs a hook\"]\nfn t() {\n    panic!(\"not ported yet\");\n}\n";
        let scan = scan_text("ignored", "apps/desktop/tests/e2e/a.rs", text);
        assert!(covered(&scan).is_empty(), "{:?}", covered(&scan));
    }

    #[test]
    fn a_running_test_still_earns_coverage() {
        // Criterion: the same test without `#[ignore]` keeps earning its E2E coverage.
        let text = "/// Covers: [F-AAA-01]\n#[test]\nfn t() {}\n";
        let scan = scan_text("running", "apps/desktop/tests/e2e/a.rs", text);
        assert_eq!(covered(&scan), ["F-AAA-01"]);
        assert_eq!(scan.tags["F-AAA-01"].e2e.len(), 1);
    }

    #[test]
    fn ignore_is_found_before_test_and_across_a_wrapped_reason() {
        // Criterion: attribute order and a reason wrapped over lines do not hide the `#[ignore]`.
        let text =
            "/// Covers: [F-AAA-01]\n#[ignore = \"a long reason \\\n    that wraps\"]\n#[test]\nfn t() {}\n";
        let scan = scan_text("wrapped", "apps/desktop/tests/e2e/a.rs", text);
        assert!(covered(&scan).is_empty(), "{:?}", covered(&scan));
    }

    #[test]
    fn an_ignored_test_does_not_hide_its_neighbours() {
        // Criterion: only the ignored test loses its tags; the tests before and after keep theirs, even one-liners.
        let text = "/// Covers: [F-AAA-01]\n#[test] fn first() {}\n\n/// Covers: [F-AAA-02]\n#[test]\n#[ignore]\nfn second() {}\n\n/// Covers: [F-AAA-03]\n#[test]\nfn third() {}\n";
        let scan = scan_text("neighbours", "crates/x/src/lib.rs", text);
        assert_eq!(covered(&scan), ["F-AAA-01", "F-AAA-03"]);
    }

    #[test]
    fn tags_outside_a_test_item_still_count() {
        // Criterion: a file header or a comment above ordinary code keeps counting as before.
        let text = "//! Covers: [F-AAA-01]\n\nuse std::fmt;\n\n// Covers: [F-AAA-02]\nconst X: u8 = 1;\n";
        let scan = scan_text("header", "crates/x/src/lib.rs", text);
        assert_eq!(covered(&scan), ["F-AAA-01", "F-AAA-02"]);
    }

    #[test]
    fn ignored_tests_are_still_counted_as_tests() {
        // Criterion: `port-count` keeps counting every `#[test]` item; only coverage is discounted.
        let text = "/// Covers: [F-AAA-01]\n#[test]\nfn a() {}\n\n/// Covers: [F-AAA-02]\n#[test]\n#[ignore]\nfn b() {}\n";
        let scan = scan_text("counts", "crates/x/src/lib.rs", text);
        assert_eq!(scan.test_counts["crates/x/src/lib.rs"], 2);
    }

    #[test]
    fn brackets_yield_ids_and_flag_ranges() {
        // Criterion: single ids and ranges are told apart; prose brackets are ignored.
        let found = bracket_ids("/// Covers: [F-RGN-07] [FS-05-01..04] [note] [S-SHELL-04]");
        assert_eq!(
            found,
            [
                ("F-RGN-07".into(), false),
                ("FS-05-01..04".into(), true),
                ("S-SHELL-04".into(), false)
            ]
        );
    }
}
