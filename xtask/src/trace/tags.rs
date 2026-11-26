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

/// Scans every `.rs` file below `root` (fixtures, target and spikes are skipped by the shared walker).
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
        // Check each line for test items and tags.
        for line in text.lines() {
            let trimmed = line.trim_start();
            // Count test items for `port-count`.
            if trimmed.starts_with("#[test]") || trimmed.starts_with("#[test_case") {
                tests += 1;
            }
            // Only doc/line comments that say `Covers:` carry tags.
            if !trimmed.starts_with("//") || !trimmed.contains("Covers:") {
                continue;
            }
            // Record each tagged id of the line.
            for (id, is_range) in bracket_ids(trimmed) {
                // A range tag claims many ids and earns none.
                if is_range {
                    scan.ranges.push(format!("{rel}: [{id}]"));
                    continue;
                }
                let entry = scan.tags.entry(id.clone()).or_default();
                // Pick the list of the file side.
                let list = match side {
                    Side::Unit => &mut entry.unit,
                    Side::E2e => &mut entry.e2e,
                    Side::Visual => &mut entry.visual,
                };
                // One file counts once per id.
                if !list.contains(&rel) {
                    list.push(rel.clone());
                }
                ids_here.push(id);
            }
        }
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
