//! `cargo xtask ui-rule`: no inline decisions in egui drawing code (convention §8, card R0-06).
//!
//! Original: none. Ported from: `$TS eslint.render.config.js` (the "no inline conditions in JSX" rule).
//! A drawing function is any `fn` with a `&mut Ui`, `&mut egui::Ui` or `&egui::Context` parameter; closures inside
//! it follow the same rule because the visitor walks the whole body.

use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::comments::collect_files;

/// Roots scanned when no path is given.
const SCAN_ROOTS: &[&str] = &["features", "crates/shell", "crates/ui-kit"];
/// Marker comment that exempts the function below it (it names the ADR that allows the decision).
const EXEMPTION_MARKER: &str = "allow_ui_decision = \"ADR-";
/// How many lines above a `fn` the exemption marker may sit.
const MARKER_WINDOW: usize = 3;

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Violation {
    /// File label.
    pub(crate) file: String,
    /// 1-based line.
    pub(crate) line: usize,
    /// Enclosing drawing function.
    pub(crate) function: String,
    /// Explanation.
    pub(crate) message: String,
}

/// Whether the type is `&mut Ui`, `&mut egui::Ui` or `&egui::Context` (by the last path segment).
fn is_drawing_type(ty: &syn::Type) -> bool {
    // Only references count: `&mut Ui` and `&Context`, never an owned value.
    let syn::Type::Reference(reference) = ty else {
        return false;
    };
    // The pointee must be a plain path type such as `Ui` or `egui::Ui`
    let syn::Type::Path(path) = &*reference.elem else {
        return false;
    };
    let last = path.path.segments.last().map(|segment| segment.ident.to_string());
    matches!(last.as_deref(), Some("Ui" | "Context"))
}

/// Whether the type is a reference to a `Painter`.
fn is_painter_type(ty: &syn::Type) -> bool {
    // Only references count: `&Painter`, never an owned painter
    let syn::Type::Reference(reference) = ty else {
        return false;
    };
    // The pointee must be a plain path type
    let syn::Type::Path(path) = &*reference.elem else {
        return false;
    };
    path.path
        .segments
        .last()
        .is_some_and(|segment| segment.ident == "Painter")
}

/// Walks one drawing function body and reports decisions.
struct Decisions<'a> {
    file: &'a str,
    function: &'a str,
    out: Vec<Violation>,
}

impl Decisions<'_> {
    /// Records a finding at the span's line.
    fn push(&mut self, line: usize, message: &str) {
        self.out.push(Violation {
            file: self.file.to_owned(),
            line,
            function: self.function.to_owned(),
            message: message.to_owned(),
        });
    }

    /// Whether an expression used as an argument is a decision (`if`, `match`, `&&`, `||`).
    fn check_argument(&mut self, arg: &syn::Expr) {
        let line = arg.span().start().line;
        // A conditional or match value passed straight to a widget call.
        if matches!(arg, syn::Expr::If(_) | syn::Expr::Match(_)) {
            self.push(
                line,
                "conditional expression as a call argument: use a get_*/is_* helper",
            );
        // `a && b` / `a || b` as an argument is a decision about enabling or showing.
        } else if let syn::Expr::Binary(binary) = arg
            && matches!(binary.op, syn::BinOp::And(_) | syn::BinOp::Or(_))
        {
            self.push(
                line,
                "boolean decision as a call argument: use an is_*/can_* helper",
            );
        // Wrappers such as `&if …` and `(if …)` hide the same decision.
        } else if let syn::Expr::Reference(inner) = arg {
            self.check_argument(&inner.expr);
        } else if let syn::Expr::Paren(inner) = arg {
            self.check_argument(&inner.expr);
        }
    }
}

impl<'ast> Visit<'ast> for Decisions<'_> {
    fn visit_expr_if(&mut self, expr: &'ast syn::ExprIf) {
        // A branch with more than one statement is a decision holding drawing code: move it into render_*.
        if expr.then_branch.stmts.len() > 1 {
            self.push(
                expr.if_token.span().start().line,
                "if arm has more than one statement: use a render_* helper",
            );
        }
        syn::visit::visit_expr_if(self, expr);
    }

    fn visit_expr_match(&mut self, expr: &'ast syn::ExprMatch) {
        // Check every arm of the match for multi-statement bodies
        for arm in &expr.arms {
            // Only block bodies can hold several statements; expression arms are a single step.
            if let syn::Expr::Block(block) = &*arm.body
                && block.block.stmts.len() > 1
            {
                self.push(
                    arm.body.span().start().line,
                    "match arm has more than one statement: use a render_* helper",
                );
            }
        }
        syn::visit::visit_expr_match(self, expr);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        // Constructor calls such as `RichText::new(if …)` carry decisions in their arguments.
        for arg in &call.args {
            self.check_argument(arg);
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        // Widget calls are mostly method calls on `ui`: `ui.add_enabled(cond, …)`.
        for arg in &call.args {
            self.check_argument(arg);
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_item_fn(&mut self, _: &'ast syn::ItemFn) {
        // Nested functions are judged by their own parameters, not as part of this one.
    }
}

/// Finds drawing functions and runs `Decisions` on each.
struct Finder<'a> {
    file: &'a str,
    source_lines: Vec<&'a str>,
    out: Vec<Violation>,
}

impl Finder<'_> {
    /// Whether the marker comment sits within the window above the function.
    fn is_exempt_by_marker(&self, fn_line: usize) -> bool {
        let first = fn_line.saturating_sub(MARKER_WINDOW).max(1);
        (first..fn_line).any(|n| {
            self.source_lines
                .get(n - 1)
                .is_some_and(|line| line.contains(EXEMPTION_MARKER))
        })
    }

    /// Checks one function signature and body.
    fn check(&mut self, sig: &syn::Signature, block: &syn::Block) {
        let types: Vec<&syn::Type> = sig
            .inputs
            .iter()
            // Receivers (`self`) have no type to inspect; typed parameters are kept
            .filter_map(|input| match input {
                syn::FnArg::Typed(typed) => Some(&*typed.ty),
                syn::FnArg::Receiver(_) => None,
            })
            .collect();
        // Not a drawing function: no `&mut Ui` / `&Context` parameter.
        if !types.iter().any(|ty| is_drawing_type(ty)) {
            return;
        }
        // Painter functions draw overlays and rulers, not a widget tree (convention 8.3).
        if types.iter().any(|ty| is_painter_type(ty)) {
            return;
        }
        // An ADR marker above the function opts it out of the rule.
        if self.is_exempt_by_marker(sig.fn_token.span().start().line) {
            return;
        }
        let name = sig.ident.to_string();
        let mut decisions = Decisions {
            file: self.file,
            function: &name,
            out: Vec::new(),
        };
        decisions.visit_block(block);
        self.out.extend(decisions.out);
    }
}

impl<'ast> Visit<'ast> for Finder<'_> {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.check(&item.sig, &item.block);
        syn::visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.check(&item.sig, &item.block);
        syn::visit::visit_impl_item_fn(self, item);
    }
}

/// Checks one source text; `file` only labels violations.
pub(crate) fn check_source(file: &str, src: &str) -> Result<Vec<Violation>, String> {
    // Parse first: a file that does not parse is an error, never a silent pass
    let syntax = syn::parse_file(src).map_err(|error| format!("{file}: cannot parse: {error}"))?;
    let mut finder = Finder {
        file,
        source_lines: src.lines().collect(),
        out: Vec::new(),
    };
    finder.visit_file(&syntax);
    let mut out = finder.out;
    out.sort_by_key(|v| v.line);
    Ok(out)
}

/// Whether a path belongs to the UI scope (a feature `ui` module, the shell or the ui-kit).
fn in_ui_scope(path: &Path) -> bool {
    let text = path.to_string_lossy().replace('\\', "/");
    text.contains("/src/ui/") || text.contains("crates/shell/") || text.contains("crates/ui-kit/")
}

/// Entry point: `ui-rule [paths…]`; without paths the UI scope of the repository is scanned.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    // Explicit paths are checked as given (self-tests and editors); otherwise scan the scope roots.
    if args.is_empty() {
        // Scan each UI root that exists (a missing root just has no UI code yet)
        for root in SCAN_ROOTS {
            let root = Path::new(root);
            // Skip roots that are not directories
            if root.is_dir() {
                collect_files(root, &mut files)?;
            }
        }
        files.retain(|file| in_ui_scope(file));
    } else {
        // Explicit paths are files or directories
        for arg in args {
            collect_files(Path::new(arg), &mut files)?;
        }
    }
    files.sort();

    let mut violations = Vec::new();
    // Read and check each file; a read or parse error aborts the run
    for file in &files {
        let src = std::fs::read_to_string(file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        violations.extend(check_source(&file.display().to_string(), &src)?);
    }
    // Print each finding in the `file:line:` form editors make clickable.
    for v in &violations {
        println!(
            "{}:{}: [ui-rule] in `{}`: {}",
            v.file, v.line, v.function, v.message
        );
    }
    // Success prints a one-line summary; failure returns the count for the exit code
    if violations.is_empty() {
        println!("xtask ui-rule: ok ({} files)", files.len());
        Ok(())
    } else {
        Err(format!("{} ui-rule violation(s)", violations.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Messages of every violation found in a fixture.
    fn messages(name: &str, src: &str) -> Vec<String> {
        check_source(name, src)
            .unwrap()
            .into_iter()
            .map(|v| v.message)
            .collect()
    }

    #[test]
    fn convention_8_2_bad_example_fails() {
        // Spec: convention §8.2 ❌ — the `if` inside `ui.label(...)` is a decision in an argument.
        let found = messages("bad", include_str!("../tests/fixtures/ui_rule/bad_task_row.rs"));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("conditional expression"), "{found:?}");
    }

    #[test]
    fn convention_8_2_good_example_passes() {
        // Spec: convention §8.2 ✅ — every decision is in a named helper.
        let found = messages("good", include_str!("../tests/fixtures/ui_rule/good_task_row.rs"));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn multi_statement_arms_fail() {
        // One `if` arm and one `match` arm with two statements each; the single-call arm is fine.
        let found = messages(
            "m",
            include_str!("../tests/fixtures/ui_rule/multi_statement_arm_fail.rs"),
        );
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn boolean_and_nested_arguments_fail() {
        // `&&` argument, `if` nested in `format!`'s sibling call, and a `match` argument.
        let found = messages(
            "b",
            include_str!("../tests/fixtures/ui_rule/boolean_argument_fail.rs"),
        );
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn exemptions_pass() {
        // Non-drawing fn, ADR marker, Painter function and a single early return are all allowed.
        let found = messages("e", include_str!("../tests/fixtures/ui_rule/exempt_pass.rs"));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn invalid_source_is_an_error() {
        // Failure path: unparsable input must not pass silently.
        assert!(check_source("x.rs", "fn (").is_err());
    }

    #[test]
    fn scope_matches_ui_modules_only() {
        // Boundary: `src/ui/` of a feature, the shell and the ui-kit are in scope; a library is not.
        assert!(in_ui_scope(Path::new("features/core/tasks/src/ui/rows.rs")));
        assert!(in_ui_scope(Path::new("crates/shell/src/lib.rs")));
        assert!(!in_ui_scope(Path::new("libs/effects/src/lib.rs")));
    }
}
