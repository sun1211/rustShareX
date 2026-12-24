//! `cargo xtask comments`: the step-comment checker of convention §7.1 (card R0-04).
//!
//! Original: none. Ported from: `$TS tools/check-comments.mjs`. A `syn` visitor finds the facts of every function
//! (statements, control flow, regex and unsafe), and the source text supplies the comments `syn` throws away.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use syn::spanned::Spanned;
use syn::visit::Visit;

/// A function needs a comment on each control-flow construct once it has this many statements.
const CONTROL_FLOW_MIN_STATEMENTS: usize = 3;
/// A function needs `ceil(statements / STATEMENTS_PER_COMMENT)` comment lines once it has this many statements.
const DENSITY_MIN_STATEMENTS: usize = 5;
/// One comment line is required per this many statements (convention §7.1 density rule).
const STATEMENTS_PER_COMMENT: usize = 12;
/// A `return` this many lines below a covered construct is explained by that construct's comment.
const RETURN_GUARD_DISTANCE: usize = 2;
/// A `Regex::new` needs a comment at most this many lines above it.
const REGEX_COMMENT_WINDOW: usize = 4;
/// An `unsafe` block needs `SAFETY:` at most this many lines above it.
const SAFETY_WINDOW: usize = 3;
/// Baseline of legacy exceptions; it may only shrink.
const BASELINE_PATH: &str = "xtask/comment-baseline.toml";
/// Directory names never scanned (build output, fixtures with deliberate violations, throwaway spikes).
const SKIPPED_DIRS: &[&str] = &[
    "target",
    ".git",
    "node_modules",
    "fixtures",
    "spikes",
    // A patched copy of a third-party crate is not ours to annotate (`vendor/ui-host-native`, a copy of eframe)
    "vendor",
    "artifacts",
];

/// The rule a violation belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    /// A control-flow construct without a comment.
    ControlFlow,
    /// A regex construction without a comment above it.
    Regex,
    /// An `unsafe` block without `// SAFETY:`.
    Unsafe,
    /// Too few comment lines for the number of statements.
    Density,
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The short name is what the baseline and the output show.
        let name = match self {
            Rule::ControlFlow => "control-flow",
            Rule::Regex => "regex",
            Rule::Unsafe => "unsafe",
            Rule::Density => "density",
        };
        f.write_str(name)
    }
}

/// One finding: where, in which function, which rule and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Violation {
    /// File path as given to the checker.
    pub(crate) file: String,
    /// 1-based line of the construct (or of the function for density).
    pub(crate) line: usize,
    /// Name of the enclosing function.
    pub(crate) function: String,
    /// The rule that failed.
    pub(crate) rule: Rule,
    /// Human-readable explanation.
    pub(crate) message: String,
}

impl Violation {
    /// The baseline key: stable across line moves.
    fn key(&self) -> String {
        format!("{}::{}", self.file, self.function)
    }
}

/// Kind of a control-flow construct, used by the "run of the same kind" rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Construct {
    If,
    Match,
    For,
    While,
    Loop,
    Return,
    LetElse,
}

/// What the source text says about one line.
#[derive(Debug, Clone, Copy, Default)]
struct LineInfo {
    /// The line is only a `//` comment (not a doc comment).
    full_comment: bool,
    /// The line has code followed by a trailing `//` comment.
    trailing_comment: bool,
    /// The line is empty or whitespace.
    blank: bool,
    /// The comment on the line contains `SAFETY:`.
    safety: bool,
}

/// Facts about one function body gathered by the visitor.
#[derive(Default)]
struct Facts {
    statements: usize,
    constructs: Vec<(usize, Construct)>,
    regexes: Vec<usize>,
    unsafes: Vec<usize>,
    /// Set while visiting the `if` of an `else if`: it continues the chain and is not a new step.
    in_else_if: bool,
}

impl<'ast> Visit<'ast> for Facts {
    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        // Every statement counts toward the density thresholds.
        self.statements += 1;
        syn::visit::visit_stmt(self, stmt);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        // `let … else` diverges, so it is a control-flow step.
        if local.init.as_ref().is_some_and(|init| init.diverge.is_some()) {
            self.constructs
                .push((local.let_token.span().start().line, Construct::LetElse));
        }
        syn::visit::visit_local(self, local);
    }

    fn visit_expr_if(&mut self, expr: &'ast syn::ExprIf) {
        // An `else if` continues the chain of the first `if`; only the first one needs the comment.
        if self.in_else_if {
            self.in_else_if = false;
        } else {
            self.constructs
                .push((expr.if_token.span().start().line, Construct::If));
        }
        self.visit_expr(&expr.cond);
        self.visit_block(&expr.then_branch);
        // Mark an `else if` before descending so it is not counted as a new construct.
        if let Some((_, else_expr)) = &expr.else_branch {
            if let syn::Expr::If(_) = &**else_expr {
                self.in_else_if = true;
            }
            self.visit_expr(else_expr);
        }
    }

    fn visit_expr_match(&mut self, expr: &'ast syn::ExprMatch) {
        self.constructs
            .push((expr.match_token.span().start().line, Construct::Match));
        syn::visit::visit_expr_match(self, expr);
    }

    fn visit_expr_for_loop(&mut self, expr: &'ast syn::ExprForLoop) {
        self.constructs
            .push((expr.for_token.span().start().line, Construct::For));
        syn::visit::visit_expr_for_loop(self, expr);
    }

    fn visit_expr_while(&mut self, expr: &'ast syn::ExprWhile) {
        self.constructs
            .push((expr.while_token.span().start().line, Construct::While));
        syn::visit::visit_expr_while(self, expr);
    }

    fn visit_expr_loop(&mut self, expr: &'ast syn::ExprLoop) {
        self.constructs
            .push((expr.loop_token.span().start().line, Construct::Loop));
        syn::visit::visit_expr_loop(self, expr);
    }

    fn visit_expr_return(&mut self, expr: &'ast syn::ExprReturn) {
        // An explicit `return` is an early exit; `?` is a different expression and is not counted.
        self.constructs
            .push((expr.return_token.span().start().line, Construct::Return));
        syn::visit::visit_expr_return(self, expr);
    }

    fn visit_expr_unsafe(&mut self, expr: &'ast syn::ExprUnsafe) {
        self.unsafes.push(expr.unsafe_token.span().start().line);
        syn::visit::visit_expr_unsafe(self, expr);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        // `Regex::new(..)`, `fancy_regex::Regex::new(..)`: any path ending in `Regex::new`.
        if let syn::Expr::Path(path) = &*call.func {
            let segments: Vec<String> = path.path.segments.iter().map(|s| s.ident.to_string()).collect();
            // A path ending in `Regex::new` (also `fancy_regex::Regex::new`) is a regex construction
            if segments.len() >= 2 && segments.ends_with(&["Regex".to_owned(), "new".to_owned()]) {
                self.regexes.push(call.span().start().line);
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        // `regex!(..)` style macros also construct a regex.
        if mac.path.segments.last().is_some_and(|s| s.ident == "regex") {
            self.regexes.push(mac.span().start().line);
        }
        syn::visit::visit_macro(self, mac);
    }

    fn visit_item_fn(&mut self, _: &'ast syn::ItemFn) {
        // Nested functions are analysed on their own, not as part of the outer one.
    }
}

/// Collects every function (free, method, default trait method) with its name, body and facts.
struct FunctionFinder<'a> {
    file: &'a str,
    lines: &'a [LineInfo],
    out: Vec<Violation>,
}

impl FunctionFinder<'_> {
    /// Analyses one function body and appends its violations.
    fn analyse(&mut self, name: &str, block: &syn::Block) {
        let mut facts = Facts::default();
        facts.visit_block(block);
        // Statement count of the whole body; nested closures count, nested fns do not.
        let line_of_fn = block.brace_token.span.open().start().line;
        let end_line = block.brace_token.span.close().end().line;

        // Rule: control flow needs a comment once the function has enough statements.
        if facts.statements >= CONTROL_FLOW_MIN_STATEMENTS {
            self.check_control_flow(name, &facts);
        }
        // Rule: a regex needs a comment in the window above it.
        for &line in &facts.regexes {
            // No comment close enough above the regex: its pattern is unexplained
            if !comment_in_window(self.lines, line, REGEX_COMMENT_WINDOW) {
                self.push(
                    line,
                    name,
                    Rule::Regex,
                    "regex construction needs a comment within 4 lines above".to_owned(),
                );
            }
        }
        // Rule: `unsafe` needs a `SAFETY:` comment in the window above it (or on its line).
        for &line in &facts.unsafes {
            // No `SAFETY:` comment near the unsafe block
            if !safety_in_window(self.lines, line, SAFETY_WINDOW) {
                self.push(
                    line,
                    name,
                    Rule::Unsafe,
                    "unsafe block needs a `// SAFETY:` comment".to_owned(),
                );
            }
        }
        // Rule: density of comment lines in the body.
        if facts.statements >= DENSITY_MIN_STATEMENTS {
            let needed = facts.statements.div_ceil(STATEMENTS_PER_COMMENT);
            let found = count_comments(self.lines, line_of_fn, end_line);
            // Fewer comment lines than the density rule requires
            if found < needed {
                let message = format!(
                    "{} statements need {needed} comment line(s), found {found}",
                    facts.statements
                );
                self.push(line_of_fn, name, Rule::Density, message);
            }
        }
    }

    /// Reports each uncovered control-flow construct of a function, honouring the same-kind run rule.
    fn check_control_flow(&mut self, name: &str, facts: &Facts) {
        let mut constructs = facts.constructs.clone();
        constructs.sort_unstable_by_key(|&(line, _)| line);
        // The last construct that was covered and sits on the line above: a run of one-liners continues it.
        let mut covered: Vec<(usize, Construct)> = Vec::new();
        // Line of the last covered construct of any kind: a guard comment also explains its early `return`.
        let mut last_guard_line: Option<usize> = None;
        // Constructs are sorted by line so a run of one-liners is seen in order
        for (line, kind) in constructs {
            let direct = line_has_comment(self.lines, line);
            // Any covered construct of the same kind on the previous code line continues its run.
            let previous = previous_code_line(self.lines, line);
            let in_run = covered
                .iter()
                .any(|&(prev_line, prev_kind)| prev_kind == kind && Some(prev_line) == previous);
            let explained_guard = kind == Construct::Return
                && last_guard_line
                    .is_some_and(|guard| guard <= line && line - guard <= RETURN_GUARD_DISTANCE);
            // Covered by its own comment, by a run of one-liners, or (for `return`) by the guard just above it.
            if direct || in_run || explained_guard {
                covered.push((line, kind));
                last_guard_line = Some(line);
            } else {
                let message = format!("{kind:?} needs a comment on the line above or at the end of its line");
                self.push(line, name, Rule::ControlFlow, message);
            }
        }
    }

    /// Appends a violation.
    fn push(&mut self, line: usize, function: &str, rule: Rule, message: String) {
        self.out.push(Violation {
            file: self.file.to_owned(),
            line,
            function: function.to_owned(),
            rule,
            message,
        });
    }
}

impl<'ast> Visit<'ast> for FunctionFinder<'_> {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.analyse(&item.sig.ident.to_string(), &item.block);
        // Descend so nested functions are analysed too.
        syn::visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.analyse(&item.sig.ident.to_string(), &item.block);
        syn::visit::visit_impl_item_fn(self, item);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        // A required method has no body and nothing to check.
        if let Some(block) = &item.default {
            self.analyse(&item.sig.ident.to_string(), block);
        }
        syn::visit::visit_trait_item_fn(self, item);
    }
}

/// Classifies each source line as comment, code with a trailing comment, or blank.
fn classify_lines(src: &str) -> Vec<LineInfo> {
    src.lines()
        .map(|line| {
            let trimmed = line.trim();
            // Doc comments (`///`, `//!`) describe items and never count as step comments.
            let is_doc = trimmed.starts_with("///") || trimmed.starts_with("//!");
            let full_comment = trimmed.starts_with("//") && !is_doc;
            // A line that is only a comment has no trailing comment of its own
            let trailing = if trimmed.starts_with("//") {
                None
            } else {
                trailing_comment_start(line)
            };
            // The comment text starts at the first `//` of the line, whichever kind it is.
            let comment_text = line.find("//").map_or("", |at| line.get(at..).unwrap_or(""));
            LineInfo {
                full_comment,
                trailing_comment: trailing.is_some(),
                blank: trimmed.is_empty(),
                safety: (full_comment || trailing.is_some()) && comment_text.contains("SAFETY:"),
            }
        })
        .collect()
}

/// Byte index of a `//` that starts a trailing comment, ignoring `//` inside string literals.
fn trailing_comment_start(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut in_string = false;
    let mut index = 0;
    // Walk the line byte by byte, tracking whether we are inside a string literal
    while index < bytes.len() {
        let byte = bytes.get(index).copied().unwrap_or(0);
        // Toggle string state on an unescaped quote; a backslash skips the next byte.
        if byte == b'\\' && in_string {
            index += 2;
            continue;
        }
        // An unescaped quote opens or closes a string literal
        if byte == b'"' {
            in_string = !in_string;
        }
        // A `//` outside a string starts the comment; a `///` doc comment is not a step comment.
        if !in_string && byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            let is_doc = matches!(bytes.get(index + 2), Some(b'/' | b'!'));
            // A doc comment (`///`, `//!`) is not a step comment, so it reports no start
            return if is_doc { None } else { Some(index) };
        }
        index += 1;
    }
    None
}

/// Whether line `line` (1-based) has a trailing comment or the nearest non-blank line above is a comment.
fn line_has_comment(lines: &[LineInfo], line: usize) -> bool {
    let own = lines
        .get(line.wrapping_sub(1))
        .is_some_and(|l| l.trailing_comment || l.full_comment);
    // Look at the previous non-blank line only: a comment separated by code does not count.
    let above = previous_code_line(lines, line)
        .and_then(|prev| lines.get(prev.wrapping_sub(1)))
        .is_some_and(|l| l.full_comment);
    // Attribute lines between the comment and the item are skipped by `previous_code_line`'s caller rules.
    own || above
}

/// 1-based number of the nearest non-blank line above `line`, if any.
fn previous_code_line(lines: &[LineInfo], line: usize) -> Option<usize> {
    let mut candidate = line.checked_sub(1)?;
    // Walk upward from the line above until a non-blank line is found
    while candidate > 0 {
        // Lines are 1-based, so the slice index is `candidate - 1`
        if lines.get(candidate - 1).is_some_and(|l| !l.blank) {
            // Found: report its 1-based number
            return Some(candidate);
        }
        candidate -= 1;
    }
    None
}

/// Whether any comment sits on `line` or in the `window` lines above it.
fn comment_in_window(lines: &[LineInfo], line: usize, window: usize) -> bool {
    let first = line.saturating_sub(window).max(1);
    (first..=line).any(|n| {
        lines
            .get(n - 1)
            .is_some_and(|l| l.full_comment || l.trailing_comment)
    })
}

/// Whether a `SAFETY:` comment sits on `line` or in the `window` lines above it.
fn safety_in_window(lines: &[LineInfo], line: usize, window: usize) -> bool {
    let first = line.saturating_sub(window).max(1);
    (first..=line).any(|n| lines.get(n - 1).is_some_and(|l| l.safety))
}

/// Number of comment lines (full or trailing) in `first..=last`.
fn count_comments(lines: &[LineInfo], first: usize, last: usize) -> usize {
    (first..=last)
        .filter(|n| {
            lines
                .get(n.wrapping_sub(1))
                .is_some_and(|l| l.full_comment || l.trailing_comment)
        })
        .count()
}

/// Checks one source text; `file` is only used to label violations.
pub(crate) fn check_source(file: &str, src: &str) -> Result<Vec<Violation>, String> {
    // Generated files are exempt (`// @generated` in the first lines).
    if src.lines().take(5).any(|line| line.contains("@generated")) {
        return Ok(Vec::new());
    }
    let syntax = syn::parse_file(src).map_err(|error| format!("{file}: cannot parse: {error}"))?;
    let lines = classify_lines(src);
    let mut finder = FunctionFinder {
        file,
        lines: &lines,
        out: Vec::new(),
    };
    finder.visit_file(&syntax);
    let mut out = finder.out;
    out.sort_by_key(|v| (v.line, v.rule.to_string()));
    Ok(out)
}

/// Collects `.rs` files under `path` (a file is returned as is, even inside a skipped directory).
pub(crate) fn collect_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    // An explicit file is always checked, which is how the self-tests reach the fixtures.
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    let entries =
        std::fs::read_dir(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    // Unreadable directory entries are skipped rather than failing the whole scan
    for entry in entries.flatten() {
        let child = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // Skip build output, fixtures, spikes and hidden folders.
        if child.is_dir() {
            if !SKIPPED_DIRS.contains(&name.as_str()) {
                collect_files(&child, out)?;
            }
        } else if child.extension().is_some_and(|ext| ext == "rs") {
            out.push(child);
        }
    }
    Ok(())
}

/// Reads the baseline keys (every quoted string in the file).
fn read_baseline(path: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| {
            line.split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Writes the baseline in its fixed format.
fn write_baseline(path: &Path, keys: &BTreeSet<String>) -> Result<(), String> {
    let mut text = String::from(
        "# Legacy exceptions to the comment checker (convention 7.1). This list may only shrink.\nentries = [\n",
    );
    // BTreeSet iterates sorted, so the file is deterministic
    for key in keys {
        text.push_str(&format!("    \"{key}\",\n"));
    }
    text.push_str("]\n");
    std::fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Whether any directory component of `path` is one the scan skips.
fn in_skipped_dir(path: &Path) -> bool {
    path.components()
        .any(|part| SKIPPED_DIRS.iter().any(|skipped| part.as_os_str() == *skipped))
}

/// Files staged for commit (added, copied or modified).
fn staged_files() -> Result<Vec<PathBuf>, String> {
    let output = Command::new("git")
        .args(["diff", "--cached", "--name-only", "--diff-filter=ACM"])
        .output()
        .map_err(|error| format!("cannot start git: {error}"))?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(PathBuf::from)
        .collect())
}

/// The edited file named by the Claude Code hook JSON on stdin, if any.
fn hook_file(stdin_text: &str) -> Option<PathBuf> {
    let value: serde_json::Value = serde_json::from_str(stdin_text).ok()?;
    // PostToolUse gives `tool_input.file_path`; accept a bare `file_path` too.
    let path = value
        .pointer("/tool_input/file_path")
        .or_else(|| value.get("file_path"))?;
    path.as_str().map(PathBuf::from)
}

/// Entry point: `comments [--staged | --hook] [--update-baseline] [paths…]`.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let mut staged = false;
    let mut hook = false;
    let mut update_baseline = false;
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut no_baseline = false;
    // Parse every argument: flags toggle modes, anything else is a path to check
    for arg in args {
        // Each known flag sets its mode; unknown `--` options are errors, not silently ignored
        match arg.as_str() {
            "--staged" => staged = true,
            "--hook" => hook = true,
            "--update-baseline" => update_baseline = true,
            "--no-baseline" => no_baseline = true,
            // Unknown options fail loudly so a typo cannot disable a check
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other => paths.push(PathBuf::from(other)),
        }
    }

    // Choose the files: the hook's edited file, the staged files, the given paths, or the whole repo.
    let mut files: Vec<PathBuf> = Vec::new();
    // Hook mode reads the Claude Code JSON from stdin and checks only the edited file
    if hook {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).map_err(|error| error.to_string())?;
        // Not a `.rs` edit (or no file named): stay silent so the hook never gets in the way.
        match hook_file(&text) {
            Some(file) if file.extension().is_some_and(|ext| ext == "rs") && file.is_file() => {
                files.push(file)
            }
            // Not a `.rs` edit (or no file named): stay silent so the hook never gets in the way
            _ => return Ok(()),
        }
    } else if staged {
        // Staged files get the same directory skips as a full scan (fixtures hold deliberate violations).
        files.extend(
            staged_files()?
                .into_iter()
                .filter(|f| f.extension().is_some_and(|e| e == "rs") && f.is_file() && !in_skipped_dir(f)),
        );
    } else if paths.is_empty() {
        collect_files(Path::new("."), &mut files)?;
    } else {
        // Explicit paths may be files or directories
        for path in &paths {
            collect_files(path, &mut files)?;
        }
    }
    files.sort();

    let mut violations = Vec::new();
    // Read and check each file; a read or parse error aborts the run
    for file in &files {
        let src = std::fs::read_to_string(file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        // Paths are shown relative to the repo root (`./` prefix removed) so baseline keys are stable.
        let label = file.strip_prefix("./").unwrap_or(file).display().to_string();
        violations.extend(check_source(&label, &src)?);
    }

    let baseline_path = Path::new(BASELINE_PATH);
    // `--no-baseline` lets the self-tests see every violation
    let baseline = if no_baseline {
        BTreeSet::new()
    } else {
        read_baseline(baseline_path)
    };
    // The baseline only ever shrinks: drop entries that no longer violate, never add new ones.
    if update_baseline {
        let current: BTreeSet<String> = violations.iter().map(Violation::key).collect();
        let kept: BTreeSet<String> = baseline.intersection(&current).cloned().collect();
        write_baseline(baseline_path, &kept)?;
    }
    let reported: Vec<&Violation> = violations
        .iter()
        .filter(|v| !baseline.contains(&v.key()))
        .collect();
    // Print each violation as `file:line: [rule] in fn: message` (clickable in editors)
    for v in &reported {
        println!(
            "{}:{}: [{}] in `{}`: {}",
            v.file, v.line, v.rule, v.function, v.message
        );
    }
    // Success prints a one-line summary; failure returns the count for the exit code
    if reported.is_empty() {
        println!(
            "xtask comments: ok ({} files, {} baseline exceptions)",
            files.len(),
            baseline.len()
        );
        Ok(())
    } else {
        Err(format!("{} comment violation(s)", reported.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the checker on one fixture and returns the rules that fired.
    fn rules(file: &str, src: &str) -> Vec<Rule> {
        check_source(file, src)
            .unwrap()
            .into_iter()
            .map(|v| v.rule)
            .collect()
    }

    #[test]
    fn control_flow_fixture_fails_then_passes() {
        // The failing fixture has an uncommented `if` and an uncommented `return`.
        let failing = rules(
            "control_flow_fail.rs",
            include_str!("../tests/fixtures/comments/control_flow_fail.rs"),
        );
        assert_eq!(failing, vec![Rule::ControlFlow, Rule::ControlFlow]);
        // The passing fixture also covers the "run of one-liners" rule.
        let passing = rules(
            "control_flow_pass.rs",
            include_str!("../tests/fixtures/comments/control_flow_pass.rs"),
        );
        assert!(passing.is_empty(), "{passing:?}");
    }

    #[test]
    fn regex_fixture_fails_then_passes() {
        // The blank lines push the nearest comment out of the 4-line window.
        let failing = rules(
            "regex_fail.rs",
            include_str!("../tests/fixtures/comments/regex_fail.rs"),
        );
        assert!(failing.contains(&Rule::Regex), "{failing:?}");
        let passing = rules(
            "regex_pass.rs",
            include_str!("../tests/fixtures/comments/regex_pass.rs"),
        );
        assert!(passing.is_empty(), "{passing:?}");
    }

    #[test]
    fn unsafe_fixture_fails_then_passes() {
        let failing = rules(
            "unsafe_fail.rs",
            include_str!("../tests/fixtures/comments/unsafe_fail.rs"),
        );
        assert_eq!(failing, vec![Rule::Unsafe]);
        let passing = rules(
            "unsafe_pass.rs",
            include_str!("../tests/fixtures/comments/unsafe_pass.rs"),
        );
        assert!(passing.is_empty(), "{passing:?}");
    }

    #[test]
    fn density_fixture_fails_then_passes() {
        let failing = rules(
            "density_fail.rs",
            include_str!("../tests/fixtures/comments/density_fail.rs"),
        );
        assert_eq!(failing, vec![Rule::Density]);
        let passing = rules(
            "density_pass.rs",
            include_str!("../tests/fixtures/comments/density_pass.rs"),
        );
        assert!(passing.is_empty(), "{passing:?}");
    }

    #[test]
    fn short_functions_and_generated_files_are_exempt() {
        // Boundary: 2 statements need no control-flow comment.
        assert!(rules("a.rs", "fn f(x: bool) -> bool { match x { _ => x } }").is_empty());
        // Generated files are skipped even when they violate everything.
        let generated =
            "// @generated\nfn f(x: i32) -> i32 { let a = 1; let b = 2; if x > a { return b; } x }";
        assert!(rules("g.rs", generated).is_empty());
    }

    #[test]
    fn invalid_source_is_an_error_not_a_pass() {
        // Failure path: a file that does not parse must not silently pass.
        assert!(check_source("bad.rs", "fn {").is_err());
    }

    #[test]
    fn trailing_comment_detection_ignores_slashes_in_strings() {
        // `"http://x"` contains `//` inside a string; the real comment follows it.
        assert_eq!(trailing_comment_start("let u = \"http://x\"; // note"), Some(20));
        assert_eq!(trailing_comment_start("let u = \"http://x\";"), None);
    }

    #[test]
    fn hook_json_names_the_edited_file() {
        // The Claude PostToolUse payload nests the path under tool_input.
        let json = r#"{"tool_name":"Edit","tool_input":{"file_path":"crates/a/src/lib.rs"}}"#;
        assert_eq!(hook_file(json), Some(PathBuf::from("crates/a/src/lib.rs")));
        assert_eq!(hook_file("not json"), None);
    }
}
