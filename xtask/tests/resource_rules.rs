//! `cargo xtask resource-rules`: the five guardrail checks of plan v6 card X2 find what they are written for and nothing else.
//!
//! Spec: plan v6 card X2 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md` §5.7): for each check one failing fixture
//! (the offender is named as `file:line`) and one passing fixture; an allow-list entry needs a reason and the card that
//! deletes it; a warn-mode check prints and exits 0, an enforcing one exits 1.
//! Run: `cargo test -p xtask --test resource_rules`.
// The checks are compiled into this test crate straight from their source: `xtask` is a binary crate, so a test cannot link it.
#![allow(
    dead_code,
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

#[path = "../src/resource_rules.rs"]
mod resource_rules;

/// The cases, in a module whose name holds `resource_rules` so `cargo test -p xtask resource_rules` runs them.
mod resource_rules_cases {
    use super::resource_rules::{Mode, scan_source, scan_tree, scan_tree_with};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// The `(check, line)` pairs found in `src` when it lives at `path`.
    fn found(path: &str, src: &str) -> Vec<(&'static str, usize)> {
        scan_source(path, src)
            .unwrap()
            .into_iter()
            .map(|o| (o.check, o.line))
            .collect()
    }

    /// A fresh folder holding the given files (path, text), the root of one `scan_tree` run.
    fn tree(files: &[(&str, &str)]) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "sx-rules-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        // Each file is written under the root with its folders
        for (path, text) in files {
            let full = root.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        root
    }

    /// Covers: [X2-1] a `file://` literal, a `format!("file://..")` and a `file_uri(..)` result handed to egui are found; a picture from bytes is not.
    #[test]
    fn no_file_uri_finds_a_file_picture_and_passes_a_thumbnail() {
        let bad = "fn draw(ui: &mut egui::Ui, path: &str) {\n    ui.add(egui::Image::new(file_uri(path)));\n    ui.add(egui::Image::new(\"file:///tmp/a.png\"));\n}\nfn uri(path: &str) -> String {\n    format!(\"file://{path}\")\n}\n";
        assert_eq!(
            found("features/domain/tasks/src/ui/render.rs", bad),
            [("no-file-uri", 2), ("no-file-uri", 3), ("no-file-uri", 6)]
        );
        let good = "fn draw(ui: &mut egui::Ui, uri: String) {\n    ui.add(egui::Image::new(uri));\n    ui.add(egui::Image::new(\"bytes://x\"));\n}\n";
        assert!(found("features/domain/tasks/src/ui/render.rs", good).is_empty());
        // The one place that may build such a URI
        assert!(found("crates/ui-kit/src/thumb.rs", bad).is_empty());
    }

    /// Covers: [X2-2] `request_repaint()` without a delay is found; `request_repaint_after` is not.
    #[test]
    fn no_bare_repaint_finds_the_bare_call_and_passes_the_delayed_one() {
        let bad = "fn wake(ctx: &egui::Context) {\n    ctx.request_repaint();\n}\n";
        assert_eq!(found("crates/shell/src/lib.rs", bad), [("no-bare-repaint", 2)]);
        let good =
            "fn wake(ctx: &egui::Context, d: std::time::Duration) {\n    ctx.request_repaint_after(d);\n}\n";
        assert!(found("crates/shell/src/lib.rs", good).is_empty());
        // The repaint contract's own file
        assert!(found("crates/ui-kit/src/repaint.rs", bad).is_empty());
    }

    /// Covers: [X2-3] a stored context (a field, a clone of `ctx`) is found outside the kit; a borrowed one is not.
    #[test]
    fn no_stored_context_finds_a_field_and_a_clone_and_passes_a_borrow() {
        let bad = "struct App {\n    ctx: egui::Context,\n}\nfn keep(ctx: &egui::Context) {\n    let held = ctx.clone();\n}\n";
        assert_eq!(
            found("apps/desktop/src/app.rs", bad),
            [("no-stored-context", 2), ("no-stored-context", 5)]
        );
        let good = "struct App {\n    waker: Waker,\n}\nfn draw(ctx: &egui::Context) {\n    ctx.input(|i| i.time);\n}\n";
        assert!(found("apps/desktop/src/app.rs", good).is_empty());
        // The kit may hold one
        assert!(found("crates/ui-kit/src/waker.rs", bad).is_empty());
    }

    /// Covers: [X2-4] a constant wait under one second is found (literal, or a constant of the same file); longer waits,
    /// waits that are variables, and test code are not.
    #[test]
    fn idle_audit_finds_a_short_constant_wait_and_passes_the_rest() {
        let bad = "const POLL: std::time::Duration = std::time::Duration::from_millis(250);\nfn a() {\n    std::thread::sleep(std::time::Duration::from_millis(20));\n}\nfn b(rx: Rx) {\n    let _ = rx.recv_timeout(POLL);\n}\n";
        assert_eq!(
            found("crates/platform/src/native/x.rs", bad),
            [("idle-audit", 3), ("idle-audit", 6)]
        );
        let good = "fn a(wait: std::time::Duration, rx: Rx) {\n    std::thread::sleep(std::time::Duration::from_secs(2));\n    std::thread::sleep(wait);\n    let _ = rx.recv_timeout(std::time::Duration::from_secs(5));\n}\n#[cfg(test)]\nmod tests {\n    fn t() {\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n";
        assert!(found("crates/platform/src/native/x.rs", good).is_empty());
        // Test files and the fakes are not production code
        assert!(found("crates/platform/tests/x.rs", bad).is_empty());
        assert!(found("crates/platform/src/fake/x.rs", bad).is_empty());
    }

    /// Covers: [X2-5] a pixel buffer copied with `.to_vec()` is found in the capture and tasks features only.
    #[test]
    fn no_large_vec_clone_finds_a_pixel_copy_in_capture_and_tasks_only() {
        let bad = "fn copy(frame: &Frame) -> Vec<u8> {\n    frame.data.to_vec()\n}\n";
        assert_eq!(
            found("features/domain/capture/src/flow.rs", bad),
            [("no-large-vec-clone", 2)]
        );
        assert_eq!(
            found("features/domain/tasks/src/pipeline/store.rs", bad),
            [("no-large-vec-clone", 2)]
        );
        // Another feature, and a copy of text, are fine
        assert!(found("features/domain/upload/src/engine.rs", bad).is_empty());
        let text = "fn copy(text: &str) -> Vec<u8> {\n    text.as_bytes().to_vec()\n}\n";
        assert!(found("features/domain/capture/src/flow.rs", text).is_empty());
    }

    /// Covers: [X2-allow] an allow entry with a reason and a card removes an offender; one without a reason is an error;
    /// one that matches nothing is an error (its card has to delete it).
    #[test]
    fn an_allow_entry_needs_a_reason_and_must_match_something() {
        let code = "fn a() {\n    std::thread::sleep(std::time::Duration::from_millis(40));\n}\n";
        let allow = "[[allow]]\ncheck = \"idle-audit\"\npath = \"crates/platform/src/native/x.rs\"\npattern = \"from_millis(40)\"\nreason = \"one-shot wait\"\ncard = \"none\"\n";
        let root = tree(&[
            ("crates/platform/src/native/x.rs", code),
            ("xtask/resource-allow.toml", allow),
        ]);
        let report = scan_tree(&root).unwrap();
        assert_eq!(report.failures, 0, "{:?}", report.lines);
        // Without the reason the file is refused
        let no_reason = allow.replace("reason = \"one-shot wait\"\n", "");
        let root = tree(&[
            ("crates/platform/src/native/x.rs", code),
            ("xtask/resource-allow.toml", &no_reason),
        ]);
        assert!(scan_tree(&root).is_err());
        // An entry for code that is no longer there fails the run
        let root = tree(&[
            ("crates/platform/src/native/x.rs", "fn a() {}\n"),
            ("xtask/resource-allow.toml", allow),
        ]);
        let report = scan_tree(&root).unwrap();
        assert_eq!(report.failures, 1, "{:?}", report.lines);
        assert!(
            report.lines.iter().any(|l| l.contains("matches nothing")),
            "{:?}",
            report.lines
        );
    }

    /// Covers: [X2-modes] a warn-mode check prints its offender with `file:line` and the run still passes; an enforcing check
    /// fails the run and names the offender. (Every check of the repository enforces now, so the warn mode is given here.)
    #[test]
    fn a_warn_mode_check_prints_and_exits_zero_and_an_enforcing_one_exits_one() {
        // `no-bare-repaint` made to warn, as the checks were before their cards landed
        let warn = tree(&[(
            "crates/shell/src/lib.rs",
            "fn wake(ctx: &egui::Context) {\n    ctx.request_repaint();\n}\n",
        )]);
        let report = scan_tree_with(&warn, &[("no-bare-repaint", Mode::Warn)]).unwrap();
        assert_eq!(report.failures, 0, "{:?}", report.lines);
        assert!(
            report
                .lines
                .iter()
                .any(|l| l.starts_with("crates/shell/src/lib.rs:2:")
                    && l.contains("[no-bare-repaint]")
                    && l.contains("(warn)")),
            "{:?}",
            report.lines
        );
        // The same file with the check enforcing fails the run and names the offender
        let report = scan_tree(&warn).unwrap();
        assert_eq!(report.failures, 1, "{:?}", report.lines);
        assert!(
            report
                .lines
                .iter()
                .any(|l| l.starts_with("crates/shell/src/lib.rs:2:") && l.contains("[no-bare-repaint]")),
            "{:?}",
            report.lines
        );
        // `idle-audit` enforces too
        let hard = tree(&[(
            "crates/platform/src/native/x.rs",
            "fn a() {\n    std::thread::sleep(std::time::Duration::from_millis(20));\n}\n",
        )]);
        let report = scan_tree(&hard).unwrap();
        assert_eq!(report.failures, 1, "{:?}", report.lines);
        assert!(
            report
                .lines
                .iter()
                .any(|l| l.starts_with("crates/platform/src/native/x.rs:2:") && l.contains("[idle-audit]")),
            "{:?}",
            report.lines
        );
    }
}
