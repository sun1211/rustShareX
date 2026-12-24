//! `cargo xtask trace`: which F/FS/S ids are covered by which Rust tests (R0-05, testing.md §6).
//!
//! Original: none. Ported from: `$TS tools/check-trace.mjs` and `tools/trace/lib.mjs`.

mod ids;
pub mod ports;
mod studio;
mod tags;

pub use ports::{Card, load_cards, load_statuses};

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ids::{Item, Kind};
use tags::{Coverage, Scan};

/// D11 out-of-scope ids are exempt by plan decision.
const PRE_EXEMPT: &[&str] = &["F-CAP-18", "F-INT-11", "F-INT-12", "F-UI-21"];

/// Inventory ids that are internal mechanisms: unit tests only (inventory header).
const UNIT_ONLY: &[&str] = &[
    "F-SET-05",
    "F-SET-07",
    "F-SET-12",
    "F-CU-05",
    "F-CU-07",
    "F-L10N-02",
    "F-HIST-12",
];

/// One evaluated id.
struct Row {
    id: String,
    cards: Vec<String>,
    unit: usize,
    e2e: usize,
    visual: usize,
    missing: Vec<&'static str>,
    exempt: bool,
    enforced: bool,
}

/// Value of `--name <value>`.
fn value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// Loads the exemption table; entries without a reason and an approver are errors.
fn exemptions(root: &Path) -> Result<(BTreeSet<String>, Vec<String>), String> {
    let path = root.join("xtask/trace-exemptions.toml");
    // A missing file means nothing is exempt.
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok((BTreeSet::new(), Vec::new()));
    };
    let doc: toml::Table = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut valid = BTreeSet::new();
    let mut errors = Vec::new();
    // Each [[exemption]] table is validated on its own.
    for entry in doc
        .get("exemption")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let text_of = |key: &str| {
            entry
                .get(key)
                .and_then(toml::Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let id = text_of("id");
        // No reason or no approver is itself a failure.
        if text_of("reason").is_empty() || text_of("approver").is_empty() {
            errors.push(format!("exemption {id} needs a reason and an approver"));
        } else {
            valid.insert(id);
        }
    }
    Ok((valid, errors))
}

/// What kinds of tests an id demands for the chosen side.
fn needs(item: &Item, side: &str) -> (bool, bool, bool) {
    // A Studio requirement asks for one test on any side, checked in `evaluate`.
    if item.kind == Kind::Studio {
        return (false, false, false);
    }
    // Which test sides the id demands for the chosen side.
    let both = side == "both";
    let unit = item.kind != Kind::Screen && (side == "unit" || both);
    let unit_only = UNIT_ONLY.contains(&item.id.as_str());
    let e2e = (item.kind != Kind::Function || !unit_only) && (side == "e2e" || both);
    let visual = item.kind == Kind::Screen && (side == "e2e" || both);
    (unit, e2e, visual)
}

/// Everything `evaluate` reads.
struct Ctx {
    items: Vec<Item>,
    owner_map: BTreeMap<String, Vec<String>>,
    statuses: BTreeMap<String, String>,
    scan: Scan,
    exempt: BTreeSet<String>,
}

/// Evaluates every item against the scan; `enforce_for` picks which ids must be covered.
fn evaluate(ctx: &Ctx, mode: &str, card: Option<&str>, side: &str) -> Vec<Row> {
    let Ctx {
        items,
        owner_map,
        statuses,
        scan,
        exempt,
    } = ctx;
    let empty = Coverage::default();
    let mut rows = Vec::new();
    // Evaluate every id of the docs.
    for item in items {
        // Rust cards owning the id through the Ports map; a Studio requirement names its cards directly.
        let mut cards: Vec<String> = match item.kind {
            Kind::Studio => item.owners.clone(),
            Kind::Function | Kind::Scenario | Kind::Screen => item
                .owners
                .iter()
                .flat_map(|ts| owner_map.get(ts).cloned().unwrap_or_default())
                .collect(),
        };
        cards.sort();
        cards.dedup();
        // --card limits the report to ids of that card.
        if card.is_some_and(|c| !cards.iter().any(|x| x == c)) {
            continue;
        }
        let done = |c: &String| statuses.get(c).is_some_and(|s| s == "done");
        // An id is enforced once every owner is done (the card under test counts as done).
        let enforced = !cards.is_empty()
            // The enforcement rule depends on the run mode.
            && match mode {
                // Several Studio cards share a requirement; each of them needs a test from its own day on.
                "card" if item.kind == Kind::Studio => true,
                "enforce" if item.kind == Kind::Studio => cards.iter().any(done),
                "card" => cards.iter().all(|c| done(c) || Some(c.as_str()) == card),
                "enforce" => cards.iter().all(done),
                _ => false,
            };
        let (need_unit, need_e2e, need_visual) = needs(item, side);
        let have = scan.tags.get(&item.id).unwrap_or(&empty);
        let skipped = PRE_EXEMPT.contains(&item.id.as_str()) || exempt.contains(&item.id);
        let mut missing = Vec::new();
        // Each demanded side without a tagged file is a gap.
        if need_unit && have.unit.is_empty() {
            missing.push("unit");
        }
        // A demanded E2E side without a tagged file is a gap.
        if need_e2e && have.e2e.is_empty() {
            missing.push("e2e");
        }
        // A demanded visual side without a tagged file is a gap.
        if need_visual && have.visual.is_empty() {
            missing.push("visual");
        }
        // A Studio requirement needs one tagged test of any kind (its plan row says which).
        if item.kind == Kind::Studio && have.unit.is_empty() && have.e2e.is_empty() && have.visual.is_empty()
        {
            missing.push("test");
        }
        rows.push(Row {
            id: item.id.clone(),
            cards,
            unit: have.unit.len(),
            e2e: have.e2e.len(),
            visual: have.visual.len(),
            // Exempt ids never show gaps.
            missing: if skipped { Vec::new() } else { missing },
            exempt: skipped,
            enforced,
        });
    }
    rows
}

/// Renders `docs/testing-matrix.md`.
fn render_matrix(rows: &[Row]) -> String {
    let mut out = String::from(
        "# Test matrix\n\nGenerated by `cargo xtask trace --write-matrix`. Do not edit by hand.\n\n\
         | ID | Rust cards | Unit | E2E | Visual | Gap |\n|---|---|---|---|---|---|\n",
    );
    // One row per id.
    for r in rows {
        // Exempt ids are labelled instead of listing gaps.
        let gap = if r.exempt {
            "exempt".to_owned()
        } else {
            r.missing.join(", ")
        };
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            r.id,
            if r.cards.is_empty() {
                "—".into()
            } else {
                r.cards.join(", ")
            },
            r.unit,
            r.e2e,
            r.visual,
            gap
        ));
    }
    out
}

/// `--check-ports`: every `$TS` card is owned by a Rust card or listed in module-map §4.
fn check_ports(root: &Path, cards: &[Card], items: &[Item]) -> Result<(), String> {
    let owner_map = ports::ownership(cards);
    let dropped: BTreeSet<String> = ports::dropped(root).into_iter().collect();
    let ts = ports::ts_cards(root)?;
    let mut errors = Vec::new();
    // A `$TS` card with neither an owner nor a drop reason would silently lose its tests.
    for card in &ts {
        // Neither owned nor dropped means lost tests.
        if !owner_map.contains_key(card) && !dropped.contains(card) {
            errors.push(format!(
                "$TS card {card} is neither in a Ports line nor in module-map §4"
            ));
        }
    }
    // Ids owned only by dropped cards carry no Rust owner; report them as information.
    let unowned = items
        .iter()
        .filter(|i| {
            i.kind != Kind::Studio
                && !i.owners.is_empty()
                && i.owners.iter().all(|o| !owner_map.contains_key(o))
        })
        .count();
    println!(
        "ports: {} $TS cards, {} owned, {} dropped, {unowned} ids without a Rust owner",
        ts.len(),
        owner_map.len(),
        dropped.len()
    );
    // Report all ownership errors at once.
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n  "))
    }
}

/// Tagged test count of the Rust files that cover ids owned by `card` (for `port-count`).
pub fn owned_rust_tests(root: &Path, card: &str) -> Result<(usize, Vec<(String, usize)>), String> {
    let cards = load_cards(root)?;
    let owner_map = ports::ownership(&cards);
    let scan = tags::scan(root)?;
    // Ids owned by the card through its Ports line.
    let owned: BTreeSet<String> = ids::load(root)?
        .into_iter()
        .filter(|i| {
            i.owners
                .iter()
                .any(|ts| owner_map.get(ts).is_some_and(|v| v.iter().any(|c| c == card)))
        })
        .map(|i| i.id)
        .collect();
    let mut files = Vec::new();
    // A file counts when it carries a tag of an owned id.
    for (file, tagged) in &scan.file_ids {
        // Count only files that tag an id of the card.
        if tagged.iter().any(|t| owned.contains(t)) {
            files.push((file.clone(), scan.test_counts.get(file).copied().unwrap_or(0)));
        }
    }
    Ok((files.iter().map(|(_, n)| n).sum(), files))
}

/// Entry point of `cargo xtask trace [...]`.
pub fn run(args: &[String]) -> Result<(), String> {
    let root = PathBuf::from(value(args, "--root").unwrap_or("."));
    let cards = load_cards(&root)?;
    let items = ids::load(&root)?;
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // --check-ports is a separate mode that only validates ownership.
    if has("--check-ports") {
        let counts = |k: Kind| items.iter().filter(|i| i.kind == k).count();
        println!(
            "ids: {} F, {} FS, {} S",
            counts(Kind::Function),
            counts(Kind::Scenario),
            counts(Kind::Screen)
        );
        // --check-ports is a separate mode.
        return check_ports(&root, &cards, &items);
    }
    let card = value(args, "--card");
    // --card wins over --enforce; the default is report.
    let mode = if card.is_some() {
        "card"
    } else if has("--enforce") {
        "enforce"
    } else {
        "report"
    };
    let side = value(args, "--side").unwrap_or("unit");
    let owner_map = ports::ownership(&cards);
    let mut statuses = load_statuses(&root);
    statuses.extend(studio::load_statuses(&root));
    let scan = tags::scan(&root)?;
    let (exempt, mut errors) = exemptions(&root)?;
    let ctx = Ctx {
        items,
        owner_map,
        statuses,
        scan,
        exempt,
    };
    let rows = evaluate(&ctx, mode, card, side);
    // The matrix always lists both sides so it does not depend on the run mode.
    if has("--write-matrix") {
        let all = evaluate(&ctx, "report", None, "both");
        std::fs::write(root.join("docs/testing-matrix.md"), render_matrix(&all))
            .map_err(|e| e.to_string())?;
    }
    // Range tags earn nothing and are refused outright.
    errors.extend(
        ctx.scan
            .ranges
            .iter()
            .map(|r| format!("range tag {r}; tag exact ids instead")),
    );
    // A Studio tag without a requirement row is a typo that would otherwise pass unseen.
    errors.extend(
        ctx.scan
            .tags
            .keys()
            .filter(|id| id.starts_with("F-RL-") && !ctx.items.iter().any(|i| &i.id == *id))
            .map(|id| format!("unknown id {id}")),
    );
    let gaps: Vec<&Row> = rows
        .iter()
        .filter(|r| !r.missing.is_empty() && (mode == "report" || r.enforced))
        .collect();
    println!(
        "trace ({mode}, {side}): {} ids checked, {} with gaps",
        rows.len(),
        gaps.len()
    );
    // Report mode lists gaps only on request; the other modes always list them.
    if mode != "report" || has("--verbose") {
        // List each gap with its owning cards.
        for g in &gaps {
            println!(
                "  {} ({}): missing {}",
                g.id,
                g.cards.join("+"),
                g.missing.join("+")
            );
        }
    }
    let failing = mode != "report" && !gaps.is_empty();
    // Only enforcing modes or invalid input fail the run.
    if failing || !errors.is_empty() {
        errors.extend(
            gaps.iter()
                .map(|g| format!("{} missing {}", g.id, g.missing.join("+"))),
        );
        // Join all messages into one error.
        return Err(errors.join("\n  "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a one-card repository: card R1-01 owns `$TS` P1-01, which owns F-AAA-01 (and FS-01-01).
    fn repo(tag: &str, status: &str, test_path: &str, test_body: &str) -> PathBuf {
        // Write the manifest, status table, inventory, flow and design files of a tiny repo.
        let root = std::env::temp_dir().join(format!("xtask-trace-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        // The card file: one card owning `$TS` P1-01.
        write(
            "docs/plan/migrations_rust/phase-R1-x.md",
            "### R1-01 · Thing\n- **Lane:** CORE · **Size:** S · **Fit:** any\n- **Depends on:** — · **Unblocks:** x\n- **Ports:** P1-01\n",
        );
        write(
            "docs/plan/migrations_rust/STATUS.md",
            &format!("| R1-01 | Thing | CORE | S | any | — | P1-01 | {status} | a | |\n"),
        );
        write(
            "docs/review/sharex-functionality-inventory.md",
            "| F-AAA-01 | t | 01 §1 | P1-01 | |\n| F-SET-05 | t | 01 | P1-01 | |\n",
        );
        write("docs/flow/01-x.md", "| FS-01-01 | d | P1-01 | P1-01 |\n");
        write("docs/design/README.md", "");
        write(test_path, test_body);
        root
    }

    fn args(root: &Path, extra: &[&str]) -> Vec<String> {
        let mut v = vec!["--root".to_owned(), root.display().to_string()];
        v.extend(extra.iter().map(|s| (*s).to_owned()));
        v
    }

    #[test]
    fn enforce_fails_on_a_done_card_without_tests_and_passes_with_them() {
        // Criterion: a done card whose ids carry no tag fails --enforce; tagging them makes it pass.
        let bad = repo("bad", "done", "crates/x/src/lib.rs", "");
        let err = run(&args(&bad, &["--enforce"])).unwrap_err();
        assert!(err.contains("F-AAA-01 missing unit"), "{err}");
        let tagged = "/// Covers: [F-AAA-01] [F-SET-05] [FS-01-01]\n#[test]\nfn t() {}\n";
        let good = repo("good", "done", "crates/x/src/lib.rs", tagged);
        assert!(run(&args(&good, &["--enforce"])).is_ok());
    }

    #[test]
    fn report_mode_does_not_fail_and_todo_cards_are_not_enforced() {
        // Criterion: gaps of a todo card are reported only.
        let root = repo("todo", "todo", "crates/x/src/lib.rs", "");
        assert!(run(&args(&root, &[])).is_ok());
        assert!(run(&args(&root, &["--enforce"])).is_ok());
    }

    #[test]
    fn e2e_tag_counts_for_the_e2e_side() {
        // Criterion (R0-05 acceptance): a tag under apps/desktop/tests/e2e satisfies the e2e side only.
        let tagged = "/// Covers: [F-AAA-01] [F-SET-05] [FS-01-01]\n#[test]\nfn t() {}\n";
        let root = repo("e2e", "done", "apps/desktop/tests/e2e/a.rs", tagged);
        assert!(run(&args(&root, &["--enforce", "--side", "e2e"])).is_ok());
        let err = run(&args(&root, &["--enforce", "--side", "unit"])).unwrap_err();
        assert!(err.contains("missing unit"), "{err}");
    }

    #[test]
    fn range_tags_are_refused() {
        // Criterion: `[F-AAA-01..03]` earns no coverage and fails the run.
        let root = repo(
            "range",
            "todo",
            "crates/x/src/lib.rs",
            "/// Covers: [F-AAA-01..03]\n",
        );
        assert!(run(&args(&root, &[])).unwrap_err().contains("range tag"));
    }

    #[test]
    fn card_mode_limits_to_the_card() {
        // Criterion: --card R1-01 enforces its ids even while the card is not yet marked done.
        let root = repo("card", "in-progress", "crates/x/src/lib.rs", "");
        assert!(run(&args(&root, &["--card", "R1-01"])).is_err());
        assert!(run(&args(&root, &["--card", "R9-99"])).is_ok());
    }

    /// Builds a repository whose plan v8 has one requirement owned by card K-01, plus one tagged test.
    fn studio_repo(tag: &str, state: &str, test_id: &str) -> PathBuf {
        // The tiny migration repository first, then the three plan v8 files.
        let body = format!("/// Covers: [{test_id}]\n#[test]\nfn t() {{}}\n");
        let root = repo(tag, "todo", "libs/x/tests/a.rs", &body);
        let plan = root.join("docs/plan/v8");
        std::fs::create_dir_all(&plan).unwrap();
        std::fs::write(
            plan.join("REQUIREMENTS.md"),
            "| RL-REC-01 | text | s | FUNC | E |\n",
        )
        .unwrap();
        std::fs::write(
            plan.join("PLAN.md"),
            "#### K-01 · Thing\n- **Req:** RL-REC-01 (part), RL-REC-02..03 · G-01\n#### U-01 · Later\n- **Req:** RL-REC-01\n",
        )
        .unwrap();
        std::fs::write(
            plan.join("TASKS.md"),
            format!("| K-01 | Thing | RL-REC-01 | — | libs/x | {state} | 1 | | | | |\n"),
        )
        .unwrap();
        root
    }

    #[test]
    fn studio_requirement_is_checked_for_its_card_and_enforced_once_done() {
        // Criterion (v8 T-P03-1): a test tagged F-RL-REC-01 covers requirement RL-REC-01 of card K-01.
        let good = studio_repo("rl-good", "DONE", "F-RL-REC-01");
        assert!(run(&args(&good, &["--card", "K-01"])).is_ok());
        assert!(run(&args(&good, &["--enforce"])).is_ok());
        // Without the tag the same card fails, and so does the enforcement of a done card.
        let bad = studio_repo("rl-bad", "DONE", "F-AAA-01");
        let err = run(&args(&bad, &["--card", "K-01"])).unwrap_err();
        assert!(err.contains("F-RL-REC-01 missing test"), "{err}");
        assert!(run(&args(&bad, &["--enforce"])).is_err());
        // Card U-01 also owns the requirement and is still open: K-01 needs its test all the same.
        // A card that is not done is not enforced.
        let open = studio_repo("rl-open", "NOT STARTED", "F-AAA-01");
        assert!(run(&args(&open, &["--enforce"])).is_ok());
    }

    #[test]
    fn unknown_studio_id_is_refused() {
        // Criterion: a tag in the Studio namespace that names no requirement is a typo, not coverage.
        let root = studio_repo("rl-typo", "NOT STARTED", "F-RL-REC-99");
        let err = run(&args(&root, &["--enforce"])).unwrap_err();
        assert!(err.contains("unknown id F-RL-REC-99"), "{err}");
    }
}
