//! `cargo xtask settings-readers`: every settings path a page shows has a reader (v4/03 FR-70, §7 rule 3).
//!
//! Original: none. A control on the Task settings or Application settings pages that nothing reads is a dummy: the user
//! changes it, the document stores it, and the app behaves as before. This gate takes every settings path the two page
//! tables show and asks for a reader in the non-test code: the document name as a string (`"ImageJPEGQuality"`) or the
//! snake_case field (`image_jpeg_quality`). The table files themselves and the generated settings structs do not count.
//! The paths that are deliberately unread are listed with a reason in `xtask/settings-readers.allow`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::comments::collect_files;

/// The page tables: the Task settings pages and the Application settings pages.
const PAGE_FILES: &[&str] = &[
    "features/domain/workflows/src/task/defs.rs",
    "features/core/settings/src/ui/pages.rs",
];
/// Where the readers are looked for.
const SOURCE_ROOTS: &[&str] = &["apps", "crates", "features", "libs"];
/// The allow-list: one path per line, `Path  # reason`.
const ALLOW_FILE: &str = "xtask/settings-readers.allow";
/// File names that never count as a reader: the tables themselves and the generated structs.
const NOT_READERS: &[&str] = &["defs.rs", "pages.rs", "generated.rs"];

/// The builders that carry a settings path, and which argument holds it (`Some(..)` wrapped when the flag is set).
const BUILDERS: &[(&str, usize, bool)] = &[
    ("check", 1, false),
    ("number", 1, false),
    ("text", 1, false),
    ("job", 1, false),
    ("select", 1, false),
    ("select_of", 1, false),
    ("select_labelled", 1, false),
    ("custom", 2, true),
    ("control", 1, true),
];

/// A path a page shows: its document name and where the page table says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    /// The settings path as the page writes it.
    pub(crate) path: String,
    /// The page file.
    pub(crate) file: String,
    /// 1-based line of the control.
    pub(crate) line: usize,
}

/// The string literal of an expression, looking through one `Some(..)`.
fn literal_of(expr: &syn::Expr, wrapped: bool) -> Option<String> {
    // The wrapper first: `Some("Key")` carries the literal in its one argument
    if wrapped {
        // Not a call at all: `None` or a variable
        let syn::Expr::Call(call) = expr else {
            return None;
        };
        // A call of something that is no plain name
        let syn::Expr::Path(func) = &*call.func else {
            return None;
        };
        // Only `Some` wraps a path
        if !func.path.is_ident("Some") {
            return None;
        }
        // The literal is the one argument
        return call.args.first().and_then(|inner| literal_of(inner, false));
    }
    // A plain string literal; anything else (a parameter, a constant) is not a path this gate can name
    if let syn::Expr::Lit(lit) = expr
        && let syn::Lit::Str(text) = &lit.lit
    {
        // The literal's text is the path
        return Some(text.value());
    }
    None
}

/// Collects the paths the builders of a page table name.
struct PageVisitor<'a> {
    file: &'a str,
    found: Vec<Shown>,
}

impl<'ast> Visit<'ast> for PageVisitor<'_> {
    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        // A builder call is `name(id, path, ..)`
        if let syn::Expr::Path(func) = &*call.func {
            let name = func.path.segments.last().map(|s| s.ident.to_string());
            let row = BUILDERS
                .iter()
                .find(|(builder, _, _)| Some(*builder) == name.as_deref());
            // The path argument is a literal for every control of the tables
            if let Some((_, index, wrapped)) = row
                && let Some(path) = call.args.iter().nth(*index).and_then(|a| literal_of(a, *wrapped))
            {
                self.found.push(Shown {
                    path,
                    file: self.file.to_owned(),
                    line: call.span().start().line,
                });
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        // The page tables list their controls and cards in `vec![..]`, which the parser leaves as tokens
        if mac.path.is_ident("vec")
            && let Ok(items) = mac
                .parse_body_with(syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated)
        {
            // Each item is an expression like any other
            for item in &items {
                self.visit_expr(item);
            }
        }
    }
}

/// The settings paths one page-table source shows.
pub(crate) fn shown_paths(file: &str, src: &str) -> Result<Vec<Shown>, String> {
    let ast = syn::parse_file(src).map_err(|error| format!("{file}: {error}"))?;
    let mut visitor = PageVisitor {
        file,
        found: Vec::new(),
    };
    visitor.visit_file(&ast);
    Ok(visitor.found)
}

/// What the non-test code mentions: string literals, and the fields it reads or builds.
#[derive(Debug, Default)]
pub(crate) struct Mentions {
    /// Every string literal.
    pub(crate) strings: BTreeSet<String>,
    /// Every field name used in an access, an initialiser or a pattern.
    pub(crate) fields: BTreeSet<String>,
}

/// Whether an attribute list marks test-only code (`#[cfg(test)]`, `#[test]`).
fn is_test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        // `#[test]`, or a `cfg(..)` that mentions `test`
        attr.path().is_ident("test")
            || (attr.path().is_ident("cfg") && attr.to_token_stream_text().contains("test"))
    })
}

/// A tiny helper: the attribute's tokens as text.
trait AttrText {
    /// The tokens after the path, as text.
    fn to_token_stream_text(&self) -> String;
}

impl AttrText for syn::Attribute {
    fn to_token_stream_text(&self) -> String {
        match &self.meta {
            syn::Meta::List(list) => list.tokens.to_string(),
            syn::Meta::Path(_) | syn::Meta::NameValue(_) => String::new(),
        }
    }
}

/// Walks one source and records what it mentions, skipping test-only items.
struct MentionVisitor<'a> {
    out: &'a mut Mentions,
}

impl MentionVisitor<'_> {
    /// Records the literals and identifiers of a macro's tokens (`json!({ "Key": .. })`, `format!`).
    fn tokens(&mut self, stream: TokenStream) {
        // Each token tree is one piece; groups hold more
        for tree in stream {
            // A group holds more tokens, a literal may be text, an identifier may be a field
            match tree {
                TokenTree::Group(group) => self.tokens(group.stream()),
                TokenTree::Literal(literal) => {
                    // Only a string literal parses as one
                    if let Ok(text) = syn::parse_str::<syn::LitStr>(&literal.to_string()) {
                        self.out.strings.insert(text.value());
                    }
                }
                TokenTree::Ident(ident) => {
                    self.out.fields.insert(ident.to_string());
                }
                TokenTree::Punct(_) => {}
            }
        }
    }
}

impl<'ast> Visit<'ast> for MentionVisitor<'_> {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        // A test module is not a reader
        if !is_test_only(&item.attrs) {
            syn::visit::visit_item_mod(self, item);
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        // A test function is not a reader
        if !is_test_only(&item.attrs) {
            syn::visit::visit_item_fn(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        // A test-only method is not a reader
        if !is_test_only(&item.attrs) {
            syn::visit::visit_impl_item_fn(self, item);
        }
    }

    fn visit_lit_str(&mut self, lit: &'ast syn::LitStr) {
        self.out.strings.insert(lit.value());
    }

    fn visit_member(&mut self, member: &'ast syn::Member) {
        // A named field of an access, an initialiser or a pattern
        if let syn::Member::Named(ident) = member {
            self.out.fields.insert(ident.to_string());
        }
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        self.tokens(mac.tokens.clone());
    }
}

/// Adds what one non-test source mentions.
pub(crate) fn add_mentions(file: &str, src: &str, out: &mut Mentions) -> Result<(), String> {
    let ast = syn::parse_file(src).map_err(|error| format!("{file}: {error}"))?;
    MentionVisitor { out }.visit_file(&ast);
    Ok(())
}

/// `PascalCase`/`camelCase`/`URLValue` as the generator names the field (`ImageJPEGQuality` → `image_jpeg_quality`).
fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    // A word breaks before an upper-case letter that follows a lower-case letter or a digit, or that ends an acronym
    for (index, &c) in chars.iter().enumerate() {
        let prev = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        let next = chars.get(index + 1).copied();
        let breaks = c.is_ascii_uppercase()
            && prev.is_some_and(|p| {
                p.is_ascii_lowercase()
                    || p.is_ascii_digit()
                    || (p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()))
            });
        // One underscore at a break
        if breaks {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// The key with its first letter in upper case (`dropSize` → `DropSize`), the way the document names it.
fn pascal_case(key: &str) -> String {
    let mut chars = key.chars();
    // An empty key stays empty
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// The last segment of a dotted settings path (`CaptureSettings.ScreenRecordFPS` → `ScreenRecordFPS`).
fn key_of(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

/// Whether the non-test code reads a path: its document name as a string, or its snake_case field.
fn is_read(path: &str, mentions: &Mentions) -> bool {
    let key = key_of(path);
    // The application pages write the key camelCase, the document PascalCase
    let document = pascal_case(key);
    mentions.strings.contains(path)
        || mentions.strings.contains(key)
        || mentions.strings.contains(&document)
        || mentions.fields.contains(&snake_case(key))
}

/// The allow-list: path → reason. A line without a reason is an error.
pub(crate) fn parse_allow(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    // One entry per line; blank lines and whole-line comments are skipped
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        // Blank lines and whole-line comments carry no entry
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (path, reason) = line.split_once('#').unwrap_or((line, ""));
        // A reason is the point of the list
        if reason.trim().is_empty() {
            return Err(format!(
                "{ALLOW_FILE}:{}: `{}` has no reason after `#`",
                index + 1,
                path.trim()
            ));
        }
        out.insert(path.trim().to_owned(), reason.trim().to_owned());
    }
    Ok(out)
}

/// The findings of one run: shown paths nobody reads, and allow-list entries that no longer apply.
pub(crate) fn findings(
    shown: &[Shown],
    mentions: &Mentions,
    allow: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut out = Vec::new();
    // A shown path needs a reader or an allow-list entry
    for item in shown {
        // Read, or deliberately unread
        if is_read(&item.path, mentions) || allow.contains_key(&item.path) {
            continue;
        }
        out.push(format!(
            "{}:{}: [settings-readers] `{}` is shown on a page but nothing outside the page tables and tests reads it; \
             read it where it takes effect, or list it in {ALLOW_FILE} with a reason",
            item.file, item.line, item.path
        ));
    }
    // A stale entry hides a gap that was closed (or a path that is gone)
    for path in allow.keys() {
        let shown_here = shown.iter().find(|s| &s.path == path);
        // Not on any page any more
        if shown_here.is_none() {
            out.push(format!(
                "{ALLOW_FILE}: `{path}` is not shown on any page; remove the entry"
            ));
        } else if is_read(path, mentions) {
            // Read now: the entry is out of date
            out.push(format!(
                "{ALLOW_FILE}: `{path}` has a reader now; remove the entry"
            ));
        }
    }
    out
}

/// Whether a source file may count as a reader.
fn counts_as_reader(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let text = path.to_string_lossy();
    // The tables and the generated structs declare, they do not read
    if NOT_READERS.contains(&name.as_str()) {
        return false;
    }
    // Tests are not readers
    if text.contains("/tests/")
        || text.contains("/benches/")
        || stem.starts_with("tests")
        || stem.ends_with("_tests")
    {
        // Test code is not a reader
        return false;
    }
    true
}

/// `cargo xtask settings-readers`.
pub(crate) fn run(_args: &[String]) -> Result<(), String> {
    // 1. The paths the pages show
    let mut shown = Vec::new();
    // Each page table is read and parsed
    for file in PAGE_FILES {
        let src = std::fs::read_to_string(file).map_err(|error| format!("cannot read {file}: {error}"))?;
        shown.extend(shown_paths(file, &src)?);
    }
    // 2. What the non-test code mentions
    let mut files: Vec<PathBuf> = Vec::new();
    // Every source root is walked
    for root in SOURCE_ROOTS {
        collect_files(Path::new(root), &mut files)?;
    }
    files.sort();
    let mut mentions = Mentions::default();
    let mut scanned = 0usize;
    // Only the readers' files are parsed
    for file in files.iter().filter(|f| counts_as_reader(f)) {
        let src = std::fs::read_to_string(file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        add_mentions(&file.display().to_string(), &src, &mut mentions)?;
        scanned += 1;
    }
    // 3. The allow-list, then the findings
    let allow_text = std::fs::read_to_string(ALLOW_FILE).unwrap_or_default();
    let allow = parse_allow(&allow_text)?;
    let found = findings(&shown, &mentions, &allow);
    // Print each finding in the `file:line:` form editors make clickable
    for line in &found {
        println!("{line}");
    }
    // Success prints a one-line summary; failure returns the count for the exit code
    if found.is_empty() {
        println!(
            "xtask settings-readers: ok ({} paths, {scanned} files, {} allowed)",
            shown.len(),
            allow.len()
        );
        Ok(())
    } else {
        Err(format!("{} settings-readers finding(s)", found.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page table with two checks, a number, a select, a custom editor and an action.
    const PAGE: &str = r#"
        fn pages() {
            card("c", vec![
                check("t-a", "AlphaFlag"),
                number("t-b", "BetaCount", 0.0, 9.0),
                select_of("t-c", "GammaMode", &["X"]),
                custom("t-d", "editor", Some("DeltaList")),
                action("t-e", "open.something"),
                note("t-f"),
            ]);
        }
    "#;

    fn mentions(strings: &[&str], fields: &[&str]) -> Mentions {
        Mentions {
            strings: strings.iter().map(|s| (*s).to_owned()).collect(),
            fields: fields.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn the_paths_a_page_shows_are_found_and_actions_are_not_paths() {
        // Spec: v4/03 FR-70: "every settings path shown on a Task settings or Application settings page".
        let found: Vec<String> = shown_paths("p.rs", PAGE)
            .unwrap()
            .into_iter()
            .map(|s| s.path)
            .collect();
        assert_eq!(found, ["AlphaFlag", "BetaCount", "GammaMode", "DeltaList"]);
    }

    #[test]
    fn a_path_nobody_reads_is_reported_with_its_line() {
        // Spec: a path with no non-test reader fails the gate and names the page and line.
        let shown = shown_paths("p.rs", PAGE).unwrap();
        let found = findings(&shown, &mentions(&[], &[]), &BTreeMap::new());
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(
            found[0].starts_with("p.rs:4: [settings-readers] `AlphaFlag`"),
            "{found:?}"
        );
    }

    #[test]
    fn the_document_name_or_the_snake_case_field_is_a_reader() {
        // Spec: "the document name or the snake_case field".
        let shown = shown_paths("p.rs", PAGE).unwrap();
        let read = mentions(&["AlphaFlag", "DeltaList"], &["beta_count", "gamma_mode"]);
        assert!(findings(&shown, &read, &BTreeMap::new()).is_empty());
        // A field of another name is not a reader
        let other = mentions(&[], &["beta", "gamma_modes"]);
        assert_eq!(findings(&shown, &other, &BTreeMap::new()).len(), 4);
    }

    #[test]
    fn an_acronym_stays_one_word_in_the_field_name() {
        // Spec: the generator's naming: `ImageJPEGQuality` → `image_jpeg_quality`, `FTPIndex` → `ftp_index`.
        assert_eq!(snake_case("ImageJPEGQuality"), "image_jpeg_quality");
        assert_eq!(snake_case("FTPIndex"), "ftp_index");
        assert_eq!(snake_case("bufferSizePower"), "buffer_size_power");
    }

    #[test]
    fn a_dotted_path_is_read_by_its_last_segment() {
        let shown = vec![Shown {
            path: "CaptureSettings.ScreenRecordFPS".into(),
            file: "p.rs".into(),
            line: 1,
        }];
        assert!(findings(&shown, &mentions(&["ScreenRecordFPS"], &[]), &BTreeMap::new()).is_empty());
    }

    #[test]
    fn code_in_test_modules_and_test_functions_is_not_a_reader() {
        // Spec: "a non-test reader".
        let src = r#"
            fn live() { let _ = "Live"; }
            #[cfg(test)]
            mod tests { fn t() { let _ = "OnlyInTests"; let x = s.only_field; } }
            #[test]
            fn standalone() { let _ = "AlsoTest"; }
        "#;
        let mut out = Mentions::default();
        add_mentions("a.rs", src, &mut out).unwrap();
        assert!(out.strings.contains("Live"));
        assert!(!out.strings.contains("OnlyInTests") && !out.strings.contains("AlsoTest"));
        assert!(!out.fields.contains("only_field"));
    }

    #[test]
    fn a_key_written_in_a_macro_or_read_as_a_field_counts() {
        // Spec: a key written inside a macro's tokens or read as a field is a mention
        let src = r#"
            fn live(s: &S) -> u32 { let _ = json!({ "FromMacro": 1 }); s.image_quality }
        "#;
        let mut out = Mentions::default();
        add_mentions("a.rs", src, &mut out).unwrap();
        // The macro's literal, then the field
        assert!(out.strings.contains("FromMacro"));
        assert!(out.fields.contains("image_quality"));
    }

    #[test]
    fn the_allow_list_needs_a_reason_and_goes_stale_when_the_gap_closes() {
        // Spec: "an allow-list file holds the §6 items with a reason each".
        assert!(parse_allow("AlphaFlag\n").is_err());
        assert!(parse_allow("AlphaFlag # \n").is_err());
        let allow = parse_allow("# header\n\nAlphaFlag  # setting only in the original too (O-4)\n").unwrap();
        let shown = shown_paths("p.rs", PAGE).unwrap();
        // Allowed and unread: only the other three are reported
        assert_eq!(findings(&shown, &mentions(&[], &[]), &allow).len(), 3);
        // Read now: the entry is stale
        let stale = findings(
            &shown,
            &mentions(&["AlphaFlag", "BetaCount", "GammaMode", "DeltaList"], &[]),
            &allow,
        );
        assert_eq!(stale.len(), 1, "{stale:?}");
        assert!(stale[0].contains("has a reader now"), "{stale:?}");
        // An entry for a path no page shows is stale too
        let gone = parse_allow("Nowhere # was removed\n").unwrap();
        let all_read = mentions(&["AlphaFlag", "BetaCount", "GammaMode", "DeltaList"], &[]);
        assert!(findings(&shown, &all_read, &gone)[0].contains("not shown on any page"));
    }
}
