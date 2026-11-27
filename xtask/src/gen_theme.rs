//! `cargo xtask gen-theme [--check]`: writes the two generated files of the UI kit, `theme/generated.rs` (design tokens
//! from `docs/design/v2/sharex-design.html`) and `icons/generated.rs` (one `Icon` variant per `assets/icons/*.svg`).
//!
//! Original: none. Ported from: `$TS packages/ui-dom/test/theme.test.tsx` (the tokens are the single source of truth,
//! the generated files must never drift from them). The generators are std-only and shared with the crate's own tests.

use std::path::Path;

/// The token generator, compiled here from the crate's own file so the two can never differ.
#[path = "../../crates/ui-kit/src/theme/generator.rs"]
#[allow(dead_code)]
mod theme_generator;

/// The icon generator, shared the same way.
#[path = "../../crates/ui-kit/src/icons/generator.rs"]
#[allow(dead_code)]
mod icon_generator;

/// The design file the tokens are read from.
const DESIGN: &str = "docs/design/v2/sharex-design.html";
/// The generated token file.
const THEME_OUTPUT: &str = "crates/ui-kit/src/theme/generated.rs";
/// The folder of bundled SVG icons.
const ICON_DIR: &str = "crates/ui-kit/assets/icons";
/// The generated icon file.
const ICON_OUTPUT: &str = "crates/ui-kit/src/icons/generated.rs";

/// Runs the command: `--check` compares, otherwise the files are written.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    // 1. Generate both files in memory from their inputs
    let html = std::fs::read_to_string(DESIGN).map_err(|error| format!("cannot read {DESIGN}: {error}"))?;
    let stems = icon_generator::icon_stems(Path::new(ICON_DIR));
    let outputs = [
        (THEME_OUTPUT, theme_generator::generate(&html)),
        (ICON_OUTPUT, icon_generator::generate(&stems)),
    ];
    let check = args.iter().any(|arg| arg == "--check");
    let mut stale: Vec<&str> = Vec::new();
    // 2. Compare (check) or write each file
    for (path, text) in &outputs {
        // Check mode only reports the files that differ from a fresh generation
        if check {
            let current = std::fs::read_to_string(path).unwrap_or_default();
            // A stale file is the failure the check exists for
            if current != *text {
                stale.push(path);
            }
            continue;
        }
        std::fs::write(path, text).map_err(|error| format!("cannot write {path}: {error}"))?;
        println!("xtask gen-theme: wrote {path}");
    }
    // 3. Report the stale files in check mode
    if !stale.is_empty() {
        return Err(format!(
            "{} out of date: run `cargo xtask gen-theme`",
            stale.join(", ")
        ));
    }
    // Nothing is written in check mode
    if check {
        println!("xtask gen-theme --check: both generated files are up to date");
    }
    Ok(())
}
