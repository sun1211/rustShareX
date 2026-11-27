//! Generator for `generated.rs`: one `Icon` variant per SVG in `assets/icons` (copied from `docs/design/v2/icons`).
//! Stand-in for the icon half of `cargo xtask gen-theme`; `SX_UPDATE_THEME=1` rewrites the file.

use std::fmt::Write as _;
use std::path::Path;

/// `arrow-down-to-line` to `ArrowDownToLine`; a leading digit gets an `I` prefix (`3d` is not an identifier).
pub(crate) fn variant_name(file_stem: &str) -> String {
    let mut name = String::new();
    // Each hyphen-separated word is capitalised
    for word in file_stem.split('-') {
        let mut chars = word.chars();
        // Empty words (double hyphens) add nothing
        if let Some(first) = chars.next() {
            name.push(first.to_ascii_uppercase());
            name.push_str(chars.as_str());
        }
    }
    // Identifiers cannot start with a digit
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, 'I');
    }
    name
}

/// The SVG file stems of a directory, sorted.
pub(crate) fn icon_stems(dir: &Path) -> Vec<String> {
    let mut stems: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                // Only `.svg` files (the folder also holds the licence)
                .filter(|p| p.extension().is_some_and(|x| x == "svg"))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .collect()
        })
        .unwrap_or_default();
    stems.sort();
    stems
}

/// The whole text of `generated.rs`.
pub(crate) fn generate(stems: &[String]) -> String {
    let mut out = String::new();
    out.push_str("//! @generated from `assets/icons/*.svg` by `icons::generator`. Do not edit by hand:\n");
    out.push_str("//! regenerate with `SX_UPDATE_THEME=1 cargo test -p sx-ui-kit generated_icons`.\n\n");
    out.push_str("/// Every bundled Lucide icon, named like the SVG file.\n");
    out.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\npub enum Icon {\n");
    // One variant per file
    for stem in stems {
        let _ = writeln!(out, "    /// `{stem}.svg`.\n    {},", variant_name(stem));
    }
    out.push_str("}\n\nimpl Icon {\n    /// Every icon, in file-name order.\n    pub const ALL: &'static [Icon] = &[\n");
    // The same list as a table
    for stem in stems {
        let _ = writeln!(out, "        Icon::{},", variant_name(stem));
    }
    out.push_str("    ];\n\n    /// The Lucide name (`arrow-down-to-line`).\n    pub fn name(self) -> &'static str {\n        match self {\n");
    // One name per variant
    for stem in stems {
        let _ = writeln!(out, "            Icon::{} => \"{stem}\",", variant_name(stem));
    }
    out.push_str("        }\n    }\n\n    /// The SVG source, stroked with `currentColor`.\n    pub fn svg(self) -> &'static str {\n        match self {\n");
    // One embedded file per variant
    for stem in stems {
        let _ = writeln!(
            out,
            "            Icon::{} => include_str!(\"../../assets/icons/{stem}.svg\"),",
            variant_name(stem)
        );
    }
    out.push_str("        }\n    }\n}\n");
    out
}
