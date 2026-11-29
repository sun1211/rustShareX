//! `cargo xtask i18n`: translation catalog checks of convention §16 (card R1-08).
//!
//! Original: none. Ported from: `$TS tools/check-i18n.mjs` (every key used has an English string, no unused keys,
//! placeholders agree across languages). Catalogs are `crates/<crate>/i18n/<lang>.ftl`; keys are found by scanning
//! the non-test source of the crate. Parsing is plain line work: the xtask has no regex dependency.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::i18n_import::feature_catalogs;
use sx_l10n::{Input, LANGUAGES, validate};

/// The calls whose first argument is a translation key.
const KEY_CALLS: &[&str] = &[
    "message(\"",
    "tr(\"",
    "tr_or(\"",
    "tr_args(\"",
    "CommandMeta::new(\"",
];

/// What one `.ftl` file defines.
#[derive(Default)]
struct Catalog {
    /// Fluent id to its placeholders (`$name`).
    ids: BTreeMap<String, BTreeSet<String>>,
    /// Fluent id to the ids it references (`{ other-id }`).
    refs: BTreeMap<String, BTreeSet<String>>,
    /// Ids defined more than once.
    duplicates: Vec<String>,
    /// Key prefixes built at run time (`# dynamic: prefix`); ids under them are not reported unused.
    dynamic: Vec<String>,
}

/// Runs the check over every crate; `Err` lists every problem.
pub fn run(_args: &[String]) -> Result<(), String> {
    let mut problems = Vec::new();
    let mut crates_checked = 0usize;
    let mut keys_checked = 0usize;
    let mut dirs: Vec<PathBuf> = fs::read_dir("crates")
        .map_err(|e| format!("cannot read crates/: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    dirs.sort();
    // One crate at a time: its source keys against its own catalogs.
    for dir in dirs {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let keys = used_keys(&dir.join("src"));
        let i18n_dir = dir.join("i18n");
        // A crate with neither keys nor catalogs is out of scope.
        if keys.is_empty() && !i18n_dir.is_dir() {
            continue;
        }
        crates_checked += 1;
        keys_checked += keys.len();
        check_crate(&name, &keys, &i18n_dir, &mut problems);
    }
    // The language rules of `$TS` over every catalog folder of crates and features.
    validate_languages(&mut problems);
    // Report all problems at once so one run shows everything to fix.
    if problems.is_empty() {
        println!("xtask i18n: ok ({crates_checked} crate(s), {keys_checked} key(s))");
        Ok(())
    } else {
        Err(format!(
            "i18n: {} problem(s)\n  {}",
            problems.len(),
            problems.join("\n  ")
        ))
    }
}

/// Checks the keys of one crate against its English catalog and compares the other languages with it.
fn check_crate(name: &str, keys: &BTreeSet<String>, dir: &Path, problems: &mut Vec<String>) {
    let en_path = dir.join("en.ftl");
    // No English catalog: nothing else can be checked.
    let Some(en) = read_catalog(&en_path) else {
        problems.push(format!(
            "{name}: {} is missing but the crate uses translation keys",
            en_path.display()
        ));
        // Stop after reporting the missing file.
        return;
    };
    // Duplicate ids make one string silently win.
    for id in &en.duplicates {
        problems.push(format!("{name}: duplicate id `{id}` in en.ftl"));
    }
    // Every key the code asks for must exist in English.
    for key in keys {
        // An unknown key means the UI would show the raw key.
        if !en.ids.contains_key(&key.replace('.', "-")) {
            problems.push(format!(
                "{name}: key `{key}` has no string in en.ftl (id `{}`)",
                key.replace('.', "-")
            ));
        }
    }
    // Every string must be used, unless a dynamic prefix covers it.
    let used: BTreeSet<String> = keys.iter().map(|k| k.replace('.', "-")).collect();
    // Each English string against the keys in use.
    for id in en.ids.keys() {
        let dynamic = en.dynamic.iter().any(|p| id.starts_with(&p.replace('.', "-")));
        // A dynamic prefix excuses keys built at run time.
        if !used.contains(id) && !dynamic {
            problems.push(format!("{name}: `{id}` in en.ftl is not used by any key"));
        }
    }
    // A reference to another message must resolve.
    for (id, targets) in &en.refs {
        for target in targets {
            // A reference to a missing message renders as an error.
            if !en.ids.contains_key(target) {
                problems.push(format!("{name}: `{id}` references unknown message `{target}`"));
            }
        }
    }
    compare_languages(name, dir, &en, problems);
}

/// Other languages may translate fewer ids but must not add ids or change the placeholders.
fn compare_languages(name: &str, dir: &Path, en: &Catalog, problems: &mut Vec<String>) {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ftl") && p.file_name().is_some_and(|f| f != "en.ftl"))
        .collect();
    files.sort();
    // One language file at a time.
    for file in files {
        // A file that vanished or cannot be read is skipped.
        let Some(other) = read_catalog(&file) else {
            continue;
        };
        let label = file
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Repeated ids inside one language file.
        for id in &other.duplicates {
            problems.push(format!("{name}: duplicate id `{id}` in {label}"));
        }
        // Each translated id must exist in English with the same placeholders.
        for (id, placeholders) in &other.ids {
            // Unknown id, changed placeholders, or fine.
            match en.ids.get(id) {
                None => problems.push(format!("{name}: `{id}` in {label} does not exist in en.ftl")),
                Some(expected) if expected != placeholders => problems.push(format!(
                    "{name}: `{id}` in {label} has placeholders {placeholders:?}, English has {expected:?}"
                )),
                Some(_) => {}
            }
        }
    }
}

/// Reads and parses a catalog; `None` when the file does not exist.
fn read_catalog(path: &Path) -> Option<Catalog> {
    let text = fs::read_to_string(path).ok()?;
    Some(parse_catalog(&text))
}

/// Parses the ids, placeholders, references and `# dynamic:` markers of an `.ftl` text.
fn parse_catalog(text: &str) -> Catalog {
    let mut catalog = Catalog::default();
    let mut current: Option<String> = None;
    // Lines at column 0 start a message; indented lines continue the previous one.
    for line in text.lines() {
        // The marker names a key prefix built at run time.
        if let Some(rest) = line.trim().strip_prefix("# dynamic:") {
            catalog.dynamic.push(rest.trim().to_owned());
        }
        let starts_message = line.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        // Only a column-0 identifier starts a message.
        if starts_message && let Some((id, body)) = line.split_once('=') {
            let id = id.trim().to_owned();
            // A repeated id is reported once per repeat.
            if catalog.ids.contains_key(&id) {
                catalog.duplicates.push(id.clone());
            }
            catalog.ids.entry(id.clone()).or_default();
            current = Some(id);
            scan_body(&mut catalog, current.as_deref(), body);
        } else if line.starts_with(' ') || line.starts_with('\t') {
            scan_body(&mut catalog, current.as_deref(), line);
        } else {
            // Comments and blank lines end the message.
            current = None;
        }
    }
    catalog
}

/// Collects `$placeholders` and `{ id }` references from one body line.
fn scan_body(catalog: &mut Catalog, id: Option<&str>, body: &str) {
    // Placeables before any message id belong to nothing.
    let Some(id) = id else { return };
    let mut rest = body;
    // Each `{ … }` is a placeable: `$var`, or another message id.
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        // An unclosed brace ends the scan of this line.
        let Some(close) = after.find('}') else { break };
        let inner = after[..close].trim();
        // Selectors (`$n ->`) still start with the variable.
        let head = inner.split_whitespace().next().unwrap_or("");
        // Variables are placeholders; other names are message references.
        if let Some(var) = head.strip_prefix('$') {
            catalog
                .ids
                .entry(id.to_owned())
                .or_default()
                .insert(var.to_owned());
        } else if !head.is_empty() && !head.starts_with('"') && !head.starts_with('-') {
            catalog
                .refs
                .entry(id.to_owned())
                .or_default()
                .insert(head.to_owned());
        }
        rest = &after[close + 1..];
    }
}

/// Keys used by the non-test Rust source under `dir`.
fn used_keys(dir: &Path) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let mut stack = vec![dir.to_path_buf()];
    // Walk the source tree without recursion.
    while let Some(path) = stack.pop() {
        // An unreadable directory is skipped.
        let Ok(entries) = fs::read_dir(&path) else {
            continue;
        };
        // Visit every directory entry.
        for entry in entries.filter_map(Result::ok) {
            let p = entry.path();
            // Directories are queued, Rust files are scanned.
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs")
                && let Ok(text) = fs::read_to_string(&p)
            {
                keys.extend(keys_in(&text));
            }
        }
    }
    keys
}

/// Keys in one source file: comments and everything from the first `#[cfg(test)]` on are ignored.
fn keys_in(text: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    // One source line at a time.
    for line in text.lines() {
        let trimmed = line.trim_start();
        // Test modules sit at the end of the file by convention.
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }
        // Doc and line comments mention keys as examples.
        if trimmed.starts_with("//") {
            continue;
        }
        // Look for each key-taking call on the line.
        for call in KEY_CALLS {
            let mut rest = line;
            // A line may hold several calls.
            while let Some(at) = rest.find(call) {
                let after = &rest[at + call.len()..];
                // `from_str("x")` ends in `tr("`: a call must not continue an identifier
                let continues_identifier = rest[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                let key: String = after
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
                    .collect();
                // Only a literal that closes right after the key is a key.
                if !continues_identifier && !key.is_empty() && after[key.len()..].starts_with('"') {
                    keys.insert(key);
                }
                rest = after;
            }
        }
    }
    keys
}

/// Message id to its full text (continuation lines joined) of an `.ftl` text.
fn ftl_texts(text: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<String> = None;
    // Column-0 identifiers start a message; indented lines continue it.
    for line in text.lines() {
        let starts = line.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        // A new message opens here.
        if starts && let Some((id, body)) = line.split_once('=') {
            let id = id.trim().to_owned();
            out.insert(id.clone(), body.trim().to_owned());
            current = Some(id);
        } else if (line.starts_with(' ') || line.starts_with('\t'))
            && let Some(id) = &current
        {
            // A continuation line extends the open message.
            if let Some(text) = out.get_mut(id) {
                text.push('\n');
                text.push_str(line.trim());
            }
        } else {
            // Comments and blank lines close the message.
            current = None;
        }
    }
    out
}

/// Runs the `$TS` validation (R9-08, F-L10N-02) on every language file next to an `en.ftl`.
fn validate_languages(problems: &mut Vec<String>) {
    let codes: Vec<&str> = LANGUAGES
        .iter()
        .map(|(_, c, _)| *c)
        .filter(|c| *c != "en")
        .collect();
    // One catalog folder at a time; English is the source.
    for feature in feature_catalogs() {
        // A folder whose English file vanished is skipped.
        let Ok(en_text) = fs::read_to_string(feature.dir.join("en.ftl")) else {
            continue;
        };
        let source = ftl_texts(&en_text);
        let mut catalogs = BTreeMap::new();
        // Only files named after a language of the table are catalogs (`task.ftl` and friends are not).
        for code in &codes {
            // A language without a file simply has no catalog.
            if let Ok(text) = fs::read_to_string(feature.dir.join(format!("{code}.ftl"))) {
                catalogs.insert((*code).to_owned(), ftl_texts(&text));
            }
        }
        let issues = validate(&Input {
            source: &source,
            catalogs: &catalogs,
            approvals: &[],
            languages: Some(&codes),
            // Fluent falls back to English for a missing id (ADR 0012).
            report_missing: false,
        });
        // The folder name keeps the message readable.
        for issue in issues {
            problems.push(format!("{}: {}", feature.dir.display(), issue.message));
        }
    }
}
