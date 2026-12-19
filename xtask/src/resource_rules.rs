//! `cargo xtask resource-rules`: the guardrails that keep the resource fixes in place (plan v6 card X2).
//!
//! Original: none. Five source checks, read with `syn` like `ui-rule`: (1) `no-file-uri` no `file://` URI is built for egui, (2) `no-bare-repaint` no `request_repaint()` without a delay, (3) `no-stored-context` no stored or cloned
//! `egui::Context`, (4) `idle-audit` no constant wait under one second in code that runs while the app is idle, (5)
//! `no-large-vec-clone` no pixel buffer copied with `.to_vec()` in the capture and tasks features.
//!
//! A check that is red on today's repository starts in warn mode (`Mode::Warn`): it prints every offender and does not fail
//! the run. Each offender sits in `xtask/resource-allow.toml` with a reason and the card that removes it; that card deletes
//! its entries and flips its check to `Mode::Enforce` in the same commit. An entry that matches nothing fails the run, so
//! a fix cannot leave its entry behind.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;

/// Where the allow-list lives, relative to the scanned root.
const ALLOW_FILE: &str = "xtask/resource-allow.toml";
/// The folders of the repository that hold production code.
const SOURCE_ROOTS: &[&str] = &["apps", "crates", "features", "libs"];
/// A wait shorter than this many milliseconds counts as polling.
const IDLE_LIMIT_MS: f64 = 1000.0;

/// Whether a check only prints its offenders or also fails the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Prints every offender, exits 0.
    Warn,
    /// An offender that is not in the allow-list fails the run.
    Enforce,
}

/// The checks and their mode. (3) and (4) have no offender left after cards B1 and C1, so they enforce from the start; (1)
/// flipped with card L1, (2) with card C2 and (5) with card L2.
const CHECKS: [(&str, Mode); 5] = [
    ("no-file-uri", Mode::Enforce),
    ("no-bare-repaint", Mode::Enforce),
    ("no-stored-context", Mode::Enforce),
    ("idle-audit", Mode::Enforce),
    ("no-large-vec-clone", Mode::Enforce),
];

/// One site a check objects to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offender {
    /// The check's name.
    pub(crate) check: &'static str,
    /// Path of the file, relative to the root, with `/`.
    pub(crate) file: String,
    /// 1-based line.
    pub(crate) line: usize,
    /// The trimmed source line (what an allow entry's pattern is looked for in).
    pub(crate) text: String,
}

/// One reasoned exception of `xtask/resource-allow.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Allow {
    /// The check it excuses.
    pub(crate) check: String,
    /// The file it excuses, as the check reports it.
    pub(crate) path: String,
    /// A piece of the offending line.
    pub(crate) pattern: String,
    /// Why the site is allowed.
    pub(crate) reason: String,
    /// The card that deletes the entry (`none` when the site stays).
    pub(crate) card: String,
}

/// What a run found.
#[derive(Debug, Default)]
pub(crate) struct Report {
    /// The lines to print, `file:line: [check] …` for a site.
    pub(crate) lines: Vec<String>,
    /// How many findings fail the run.
    pub(crate) failures: usize,
    /// The one-line summary printed last.
    pub(crate) summary: String,
}

/// The message of each check, shown next to its offender.
fn message(check: &str) -> &'static str {
    // One sentence per check: what is wrong and which card fixes it
    match check {
        "no-file-uri" => {
            "a `file://` URI is built or handed to egui, so the picture is decoded at full size: use a thumbnail (card L1)"
        }
        "no-bare-repaint" => {
            "`request_repaint()` without a reason or delay: use a reasoned repaint (card C2)"
        }
        "no-stored-context" => "an `egui::Context` is stored or cloned: hold a `UiWaker` instead (card B1)",
        "idle-audit" => {
            "a constant wait under 1 s in code that can run while idle: block on the event, or allow it with a reason (card C1)"
        }
        "no-large-vec-clone" => "a pixel buffer is copied with `.to_vec()`: share it instead (card L2)",
        _ => "unknown check",
    }
}

/// Whether `path` (relative, with `/`) is production code: not a test, a fake, a fixture, an example, a bench, tooling or
/// the end-to-end test infrastructure.
fn is_production(path: &str) -> bool {
    // Only the source roots of the workspace are scanned
    if !SOURCE_ROOTS
        .iter()
        .any(|root| path.starts_with(&format!("{root}/")))
    {
        // Outside the source roots: not production code
        return false;
    }
    // Folders that never hold production code
    let folders = [
        "/tests/",
        "/benches/",
        "/examples/",
        "/fake/",
        "/contract/",
        "/testing/",
        "/fixtures/",
    ];
    // A folder of tests, fakes, contracts or fixtures
    if folders.iter().any(|folder| path.contains(folder)) {
        // Not production code
        return false;
    }
    // Whole crates and files that exist only for tests and the e2e build
    let crates = ["crates/e2e-client/", "crates/test-support/", "crates/control/"];
    // A crate that exists only for tests or the e2e build
    if crates.iter().any(|prefix| path.starts_with(prefix)) {
        // Not production code
        return false;
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    // `tests.rs`, `x_tests.rs`, `tests_r111.rs`, `test_server.rs`, and the e2e driver of the app
    let is_test_file = name == "tests.rs"
        || name.ends_with("_tests.rs")
        || name.starts_with("tests_")
        || name.starts_with("test_")
        || (path.starts_with("apps/desktop/src/") && name.starts_with("e2e"));
    !is_test_file
}

/// Whether the attributes mark a test item (`#[test]` or `#[cfg(test)]`).
fn is_test_item(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        // `#[test]`
        if attr.path().is_ident("test") {
            return true;
        }
        // `#[cfg(test)]` exactly (`cfg(not(test))` is production code)
        attr.path().is_ident("cfg")
            && attr
                .meta
                .require_list()
                .is_ok_and(|list| list.tokens.to_string().trim() == "test")
    })
}

/// The numeric value of a literal-only expression (`250`, `1000.0`, `FRAME_MS / 1000.0`), looking up constants of the file.
fn eval_number(expr: &syn::Expr, consts: &BTreeMap<String, f64>) -> Option<f64> {
    // A literal number
    if let syn::Expr::Lit(lit) = expr {
        if let syn::Lit::Int(int) = &lit.lit {
            return int.base10_parse::<f64>().ok();
        }
        // A float literal gives its value
        if let syn::Lit::Float(float) = &lit.lit {
            // The float's value
            return float.base10_parse::<f64>().ok();
        }
        // A string, a char or a bool is not a number
        return None;
    }
    // Brackets and casts do not change the value
    if let syn::Expr::Paren(inner) = expr {
        return eval_number(&inner.expr, consts);
    }
    // A group of tokens around an expression has the expression's value
    if let syn::Expr::Group(inner) = expr {
        // The inner expression's value
        return eval_number(&inner.expr, consts);
    }
    // A cast keeps the value for this purpose
    if let syn::Expr::Cast(cast) = expr {
        // The cast expression's value
        return eval_number(&cast.expr, consts);
    }
    // A constant of the same file
    if let syn::Expr::Path(path) = expr {
        return path
            .path
            .get_ident()
            .and_then(|ident| consts.get(&ident.to_string()).copied());
    }
    // The four arithmetic operators
    if let syn::Expr::Binary(binary) = expr {
        let left = eval_number(&binary.left, consts)?;
        let right = eval_number(&binary.right, consts)?;
        // Addition
        if matches!(binary.op, syn::BinOp::Add(_)) {
            // The sum
            return Some(left + right);
        }
        // Subtraction
        if matches!(binary.op, syn::BinOp::Sub(_)) {
            // The difference
            return Some(left - right);
        }
        // Multiplication
        if matches!(binary.op, syn::BinOp::Mul(_)) {
            // The product
            return Some(left * right);
        }
        // A division by zero has no value
        if matches!(binary.op, syn::BinOp::Div(_)) && right != 0.0 {
            return Some(left / right);
        }
        // Any other operator is not arithmetic
        return None;
    }
    None
}

/// The milliseconds of a `Duration::from_*(..)` call or a duration constant of the file; `None` when it is not a constant.
fn eval_duration_ms(
    expr: &syn::Expr,
    numbers: &BTreeMap<String, f64>,
    durations: &BTreeMap<String, f64>,
) -> Option<f64> {
    // Brackets do not change the value
    if let syn::Expr::Paren(inner) = expr {
        return eval_duration_ms(&inner.expr, numbers, durations);
    }
    // A duration constant of the same file
    if let syn::Expr::Path(path) = expr {
        return path
            .path
            .get_ident()
            .and_then(|ident| durations.get(&ident.to_string()).copied());
    }
    // `Duration::from_millis(250)` and its siblings
    if let syn::Expr::Call(call) = expr {
        // Anything but a path call (a closure, a method) is not a duration literal
        let syn::Expr::Path(callee) = &*call.func else {
            return None;
        };
        let name = callee.path.segments.last()?.ident.to_string();
        let value = eval_number(call.args.first()?, numbers)?;
        // The constructor's name decides the unit
        return match name.as_str() {
            "from_millis" => Some(value),
            "from_micros" => Some(value / 1_000.0),
            "from_nanos" => Some(value / 1_000_000.0),
            "from_secs" | "from_secs_f32" | "from_secs_f64" => Some(value * 1_000.0),
            _ => None,
        };
    }
    None
}

/// The constants of one file, split into plain numbers and durations (in milliseconds).
struct Consts {
    /// `const FRAME_MS: f64 = 33.0;`
    numbers: BTreeMap<String, f64>,
    /// `const POLL: Duration = Duration::from_millis(250);`
    durations: BTreeMap<String, f64>,
}

impl Consts {
    /// Reads the `const` items of the file (top level and inside impls); a constant that refers to another is resolved in
    /// later passes.
    fn of(file: &syn::File) -> Self {
        let mut items: Vec<(&syn::Ident, &syn::Expr)> = Vec::new();
        // Top-level constants and statics
        for item in &file.items {
            // A top-level `const`
            if let syn::Item::Const(constant) = item {
                items.push((&constant.ident, &constant.expr));
            }
            // A top-level `static`
            if let syn::Item::Static(constant) = item {
                items.push((&constant.ident, &constant.expr));
            }
            // Associated constants of impls
            if let syn::Item::Impl(block) = item {
                // The items of an impl block
                for inner in &block.items {
                    // An associated constant
                    if let syn::ImplItem::Const(constant) = inner {
                        items.push((&constant.ident, &constant.expr));
                    }
                }
            }
        }
        let mut consts = Consts {
            numbers: BTreeMap::new(),
            durations: BTreeMap::new(),
        };
        // Four passes are enough for the chains of constants the code has (a constant defined from another)
        for _ in 0..4 {
            for (ident, expr) in &items {
                let name = ident.to_string();
                // A constant is either a number or a duration; the first reading that works is kept
                if let Some(ms) = eval_duration_ms(expr, &consts.numbers, &consts.durations) {
                    consts.durations.insert(name, ms);
                } else if let Some(value) = eval_number(expr, &consts.numbers) {
                    consts.numbers.insert(name, value);
                }
            }
        }
        consts
    }
}

/// Whether a type holds an `egui::Context` by value, looking through `Option<..>`, `Arc<..>` and tuples (a reference is a
/// borrow, not a holder).
fn type_holds_context(ty: &syn::Type) -> bool {
    // A tuple holds what its parts hold
    if let syn::Type::Tuple(tuple) = ty {
        return tuple.elems.iter().any(type_holds_context);
    }
    // Anything but a path type (a reference, a slice, a pointer) holds no context
    let syn::Type::Path(path) = ty else {
        // Not a holder
        return false;
    };
    // The type itself, or a type argument of a wrapper
    path.path.segments.iter().any(|segment| {
        // The context type itself
        if segment.ident == "Context" {
            // Holds a context
            return true;
        }
        // A path without type arguments has nothing inside it
        let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
            // Nothing inside
            return false;
        };
        args.args
            .iter()
            .any(|arg| matches!(arg, syn::GenericArgument::Type(inner) if type_holds_context(inner)))
    })
}

/// Whether the receiver is a pixel buffer by its name: a field or variable called `data`, `pixels`, `rgba`, `buffer` or `bytes`.
fn is_pixel_buffer(receiver: &syn::Expr) -> bool {
    const NAMES: [&str; 5] = ["data", "pixels", "rgba", "buffer", "bytes"];
    // A field: `frame.data`
    if let syn::Expr::Field(field) = receiver {
        return matches!(&field.member, syn::Member::Named(name) if NAMES.contains(&name.to_string().as_str()));
    }
    // A variable: `bytes`
    if let syn::Expr::Path(path) = receiver {
        return path
            .path
            .get_ident()
            .is_some_and(|ident| NAMES.contains(&ident.to_string().as_str()));
    }
    false
}

/// Whether the receiver is a variable that holds a context by the repository's naming (`ctx`, `egui_ctx`, `context`).
fn is_context_name(receiver: &syn::Expr) -> bool {
    // Anything but a bare variable is not a context by name
    let syn::Expr::Path(path) = receiver else {
        // Not a context name
        return false;
    };
    path.path
        .get_ident()
        .is_some_and(|ident| ["ctx", "egui_ctx", "context"].contains(&ident.to_string().as_str()))
}

/// The visitor that finds the offenders of one file.
struct Scanner<'a> {
    /// The file's path as reported.
    file: &'a str,
    /// The file's lines.
    lines: Vec<&'a str>,
    /// The constants of the file.
    consts: Consts,
    /// Which checks apply to this path.
    file_uri_scope: bool,
    /// Which checks apply to this path.
    repaint_scope: bool,
    /// Which checks apply to this path (and the file talks about egui at all).
    context_scope: bool,
    /// Which checks apply to this path.
    vec_scope: bool,
    /// What was found.
    out: Vec<Offender>,
}

impl Scanner<'_> {
    /// Records an offender of `check` at `line`.
    fn push(&mut self, check: &'static str, line: usize) {
        let text = self
            .lines
            .get(line.saturating_sub(1))
            .map_or(String::new(), |l| l.trim().to_owned());
        self.out.push(Offender {
            check,
            file: self.file.to_owned(),
            line,
            text,
        });
    }

    /// The source text of the lines a node covers.
    fn source_of(&self, span: proc_macro2::Span) -> String {
        let first = span.start().line.saturating_sub(1);
        // A node that ends before it starts (a span the parser could not join) is read as its first line
        let last = span.end().line.saturating_sub(1).max(first);
        self.lines
            .get(first..=last.min(self.lines.len().saturating_sub(1)))
            .unwrap_or(&[])
            .join("\n")
    }

    /// (4): the argument of a wait is a constant under the limit.
    fn check_wait(&mut self, arg: &syn::Expr, line: usize) {
        // A variable or a computed duration is not a constant: nothing to say about it
        if let Some(ms) = eval_duration_ms(arg, &self.consts.numbers, &self.consts.durations)
            && ms < IDLE_LIMIT_MS
        {
            self.push("idle-audit", line);
        }
    }
}

impl<'ast> Visit<'ast> for Scanner<'_> {
    // Test code is not production code: its items are not visited
    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if !is_test_item(&node.attrs) {
            syn::visit::visit_item_mod(self, node);
        }
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        if !is_test_item(&node.attrs) {
            syn::visit::visit_item_fn(self, node);
        }
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if !is_test_item(&node.attrs) {
            syn::visit::visit_item_impl(self, node);
        }
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if !is_test_item(&node.attrs) {
            syn::visit::visit_impl_item_fn(self, node);
        }
    }

    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        if !is_test_item(&node.attrs) {
            syn::visit::visit_item_struct(self, node);
        }
    }

    // (3) a field that holds a context
    fn visit_field(&mut self, field: &'ast syn::Field) {
        // A field that holds a context, in a file that is not the kit's
        if self.context_scope && type_holds_context(&field.ty) {
            self.push("no-stored-context", field.span().start().line);
        }
        syn::visit::visit_field(self, field);
    }

    // (1) a literal that starts a `file://` URI builds one
    fn visit_lit_str(&mut self, lit: &'ast syn::LitStr) {
        if self.file_uri_scope && lit.value().starts_with("file://") {
            self.push("no-file-uri", lit.span().start().line);
        }
    }

    // (1) `format!("file://{path}")`: its format string is a token of the macro, not a parsed literal
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let is_format = mac
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "format");
        // `format!("file://…")` builds a file URI
        if self.file_uri_scope && is_format && mac.tokens.to_string().trim_start().starts_with("\"file://") {
            self.push("no-file-uri", mac.span().start().line);
        }
        syn::visit::visit_macro(self, mac);
    }

    // (1) a picture from a file URI, (4) `thread::sleep` and `park_timeout`
    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        // Only calls of a path (`Image::new(..)`, `thread::sleep(..)`) are looked at
        if let syn::Expr::Path(callee) = &*call.func {
            let names: Vec<String> = callee.path.segments.iter().map(|s| s.ident.to_string()).collect();
            // The last and the second-to-last segment of the path
            let last = names.last().map(String::as_str);
            let before = names
                .len()
                .checked_sub(2)
                .and_then(|i| names.get(i))
                .map(String::as_str);
            let line = callee
                .path
                .segments
                .last()
                .map_or(0, |s| s.ident.span().start().line);
            // `Image::new(..)` and `Image::from_uri(..)` take the picture's source
            if self.file_uri_scope && before == Some("Image") && matches!(last, Some("new" | "from_uri")) {
                // A `file_uri(..)` result in the call (a `file://` literal is found as a literal)
                if self.source_of(call.span()).contains("file_uri(") {
                    self.push("no-file-uri", line);
                }
            }
            // `thread::sleep(d)` and `thread::park_timeout(d)`
            let is_wait = (last == Some("sleep") && before == Some("thread")) || last == Some("park_timeout");
            // A wait function: its first argument is the duration
            if is_wait && let Some(arg) = call.args.first() {
                self.check_wait(arg, line);
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    // (2) a bare repaint, (3) a clone of the context, (4) `recv_timeout`, (5) a pixel copy
    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let name = call.method.to_string();
        let line = call.method.span().start().line;
        // Each method name has at most one check
        match name.as_str() {
            "request_repaint" if call.args.is_empty() && self.repaint_scope => {
                self.push("no-bare-repaint", line)
            }
            "clone" if call.args.is_empty() && self.context_scope && is_context_name(&call.receiver) => {
                self.push("no-stored-context", line);
            }
            "recv_timeout" => {
                // The argument of `recv_timeout` is the duration
                if let Some(arg) = call.args.first() {
                    self.check_wait(arg, line);
                }
            }
            "to_vec" if call.args.is_empty() && self.vec_scope && is_pixel_buffer(&call.receiver) => {
                self.push("no-large-vec-clone", line);
            }
            _ => {}
        }
        syn::visit::visit_expr_method_call(self, call);
    }
}

/// Finds the offenders of the five checks in one source text; `file` is its path relative to the root (it decides which
/// checks apply, and whether the file is production code at all).
pub(crate) fn scan_source(file: &str, src: &str) -> Result<Vec<Offender>, String> {
    // Tests, fakes and tooling are not scanned
    if !is_production(file) {
        return Ok(Vec::new());
    }
    // A file that does not parse is an error, never a silent pass
    let syntax = syn::parse_file(src).map_err(|error| format!("{file}: cannot parse: {error}"))?;
    let mut scanner = Scanner {
        file,
        lines: src.lines().collect(),
        consts: Consts::of(&syntax),
        // Pictures reach egui from the feature `ui` modules, the shell, the kit and the app; the one place that may build a
        // file URI is the kit's thumbnail module. Upload libraries that handle `file://` URLs are not drawing code.
        file_uri_scope: file != "crates/ui-kit/src/thumb.rs"
            && (file.contains("/src/ui/")
                || file.starts_with("crates/shell/")
                || file.starts_with("crates/ui-kit/")
                || file.starts_with("apps/")),
        repaint_scope: file != "crates/ui-kit/src/repaint.rs",
        // The kit and the future UI host may hold a context; a file that never names egui has none to hold
        context_scope: !file.starts_with("crates/ui-kit/")
            && !file.starts_with("crates/ui-host/")
            && src.contains("egui"),
        vec_scope: file.starts_with("features/domain/capture/src/")
            || file.starts_with("features/domain/tasks/src/"),
        out: Vec::new(),
    };
    scanner.visit_file(&syntax);
    let mut out = scanner.out;
    out.sort_by_key(|offender| offender.line);
    Ok(out)
}

/// Reads the allow-list text: every entry needs a check, a path, a pattern, a reason and a card.
pub(crate) fn parse_allow(text: &str) -> Result<Vec<Allow>, String> {
    let table: toml::Table = text.parse().map_err(|error| format!("{ALLOW_FILE}: {error}"))?;
    let mut entries = Vec::new();
    // No `[[allow]]` table at all is an empty list
    let Some(rows) = table.get("allow").and_then(toml::Value::as_array) else {
        return Ok(entries);
    };
    // Each row is read with the same five required keys
    for (index, row) in rows.iter().enumerate() {
        let field = |key: &str| -> Result<String, String> {
            let value = row
                .get(key)
                .and_then(toml::Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            // An entry without one of the five keys is refused, naming the entry
            if value.is_empty() {
                return Err(format!(
                    "{ALLOW_FILE}: entry {} has no `{key}` (every entry needs a reason and the card that deletes it)",
                    index + 1
                ));
            }
            Ok(value.to_owned())
        };
        let entry = Allow {
            check: field("check")?,
            path: field("path")?,
            pattern: field("pattern")?,
            reason: field("reason")?,
            card: field("card")?,
        };
        // The check must be one of ours
        if !CHECKS.iter().any(|(name, _)| *name == entry.check) {
            return Err(format!(
                "{ALLOW_FILE}: entry {} names an unknown check `{}`",
                index + 1,
                entry.check
            ));
        }
        entries.push(entry);
    }
    Ok(entries)
}

/// Collects the `.rs` files under `dir`, skipping build output and hidden folders.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
    // An unreadable entry is skipped rather than failing the whole scan
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // Folders: descend unless they are build output or hidden
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                walk(&path, out)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

/// Scans the repository at `root` and applies the allow-list, with the modes of [`CHECKS`].
pub(crate) fn scan_tree(root: &Path) -> Result<Report, String> {
    scan_tree_with(root, &CHECKS)
}

/// [`scan_tree`] with the given mode of each check (a test makes one check warn; every check of the repository enforces).
pub(crate) fn scan_tree_with(root: &Path, checks: &[(&str, Mode)]) -> Result<Report, String> {
    let allow_path = root.join(ALLOW_FILE);
    // No allow file is an empty allow-list
    let allow = if allow_path.is_file() {
        let text = std::fs::read_to_string(&allow_path)
            .map_err(|error| format!("cannot read {}: {error}", allow_path.display()))?;
        parse_allow(&text)?
    } else {
        Vec::new()
    };
    let mut files = Vec::new();
    // Each source root that exists
    for dir in SOURCE_ROOTS {
        let path = root.join(dir);
        // Folders: descend unless build output or hidden
        if path.is_dir() {
            walk(&path, &mut files)?;
        }
    }
    files.sort();
    let mut offenders = Vec::new();
    // Read and scan each production file
    for path in &files {
        let relative = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        // Tests, fakes and tooling are not scanned
        if !is_production(&relative) {
            continue;
        }
        let src = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        offenders.extend(scan_source(&relative, &src)?);
    }
    let mut report = Report::default();
    let mut used = vec![false; allow.len()];
    let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    // Each offender is allowed by the first entry that names its check, file and line text
    for offender in &offenders {
        let allowed = allow.iter().position(|entry| {
            entry.check == offender.check
                && entry.path == offender.file
                && offender.text.contains(&entry.pattern)
        });
        let mode = checks
            .iter()
            .find(|(name, _)| *name == offender.check)
            .map_or(Mode::Enforce, |(_, mode)| *mode);
        let count = counts.entry(offender.check).or_default();
        count.0 += 1;
        // An allowed site is counted, and printed only where the check is still in warn mode
        if let Some(index) = allowed {
            used[index] = true;
            count.1 += 1;
            // An allowed site is printed only where the check is still in warn mode
            if mode == Mode::Warn {
                report.lines.push(format!(
                    "{}:{}: [{}] (warn, allowed: {}; card {})",
                    offender.file, offender.line, offender.check, allow[index].reason, allow[index].card
                ));
            }
            continue;
        }
        // A site that is not allowed: a warning in warn mode, a failure otherwise
        match mode {
            Mode::Warn => report.lines.push(format!(
                "{}:{}: [{}] (warn) {}",
                offender.file,
                offender.line,
                offender.check,
                message(offender.check)
            )),
            Mode::Enforce => {
                report.lines.push(format!(
                    "{}:{}: [{}] {}",
                    offender.file,
                    offender.line,
                    offender.check,
                    message(offender.check)
                ));
                report.failures += 1;
            }
        }
    }
    // An entry that excuses nothing is a failure: the card that fixed the site has to delete it
    for (entry, was_used) in allow.iter().zip(&used) {
        // An entry nobody used excuses nothing
        if !was_used {
            report.lines.push(format!(
                "{ALLOW_FILE}: [{}] the entry for {} `{}` matches nothing: delete it (card {})",
                entry.check, entry.path, entry.pattern, entry.card
            ));
            report.failures += 1;
        }
    }
    // The summary: offenders per check with their mode, and the allow-list by the card that deletes each entry
    let mut per_check = Vec::new();
    // One summary entry per check
    for (name, mode) in checks.iter().copied() {
        let (found, allowed) = counts.get(name).copied().unwrap_or_default();
        // The mode as a word
        let mode = if mode == Mode::Warn { "warn" } else { "enforce" };
        per_check.push(format!("{name} {found} ({allowed} allowed, {mode})"));
    }
    let mut by_card: BTreeMap<&str, usize> = BTreeMap::new();
    // The allow-list counted by the card that deletes each entry
    for entry in &allow {
        *by_card.entry(entry.card.as_str()).or_default() += 1;
    }
    let cards: Vec<String> = by_card.iter().map(|(card, n)| format!("{card} {n}")).collect();
    report.summary = format!(
        "{} files; {}; allow-list {} entries ({})",
        files.len(),
        per_check.join(", "),
        allow.len(),
        cards.join(", ")
    );
    Ok(report)
}

/// Entry point: `resource-rules [--root <dir>]`; the repository root by default.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    // `--root <dir>` points the scan at a fixture tree
    let root = match args.iter().position(|arg| arg == "--root") {
        Some(index) => PathBuf::from(args.get(index + 1).ok_or("`--root` needs a folder")?),
        None => PathBuf::from("."),
    };
    let report = scan_tree(&root)?;
    // Each finding on its own line in the `file:line:` form editors make clickable
    for line in &report.lines {
        println!("{line}");
    }
    // Failure returns the count for the exit code; success prints the summary
    if report.failures > 0 {
        Err(format!(
            "{} resource-rules failure(s); {}",
            report.failures, report.summary
        ))
    } else {
        println!("xtask resource-rules: ok ({})", report.summary);
        Ok(())
    }
}
