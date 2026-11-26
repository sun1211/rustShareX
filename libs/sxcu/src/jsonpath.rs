//! The JSONPath dialect `{json:…}` uses (Newtonsoft `SelectTokens`): `$`, `.name`, `..name`, `['name']`, `[n]`,
//! `[-n]`, `[a:b]` and `*`. Filters are not supported and are reported as an error.
//!
//! Original: `JToken.SelectTokens`. Ported from: `$TS functions.ts` (`jsonpath-plus`).

use serde_json::Value;

use crate::error::SxcuError;

/// What a step picks from a node.
enum Selector {
    Name(String),
    Index(i64),
    Wildcard,
    Slice(Option<i64>, Option<i64>),
}

/// One step of the path; `recursive` looks in the node and all its descendants (`..`).
struct Step {
    recursive: bool,
    selector: Selector,
}

fn bad(path: &str) -> SxcuError {
    SxcuError::Syntax(format!("Unsupported or invalid JSONPath: {path}"))
}

/// Every value `path` selects from `json`, in document order; nothing selected is an empty list.
pub fn select_token<'a>(json: &'a Value, path: &str) -> Result<Vec<&'a Value>, SxcuError> {
    let steps = parse_path(path)?;
    let mut nodes: Vec<&Value> = vec![json];
    // Each step maps the current nodes to the next ones
    for step in &steps {
        let mut next: Vec<&Value> = Vec::new();
        // A recursive step also looks into every descendant
        for node in &nodes {
            // Recursive steps try every descendant, others only the node
            let candidates = if step.recursive {
                descendants(node)
            } else {
                vec![*node]
            };
            // Every candidate contributes its matches in order
            for candidate in candidates {
                apply(candidate, &step.selector, &mut next);
            }
        }
        nodes = next;
    }
    Ok(nodes)
}

/// The node and all its descendants, parents before children.
fn descendants(node: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    // An explicit stack keeps hostile nesting off the call stack
    let mut stack = vec![node];
    // Visit until no node is left
    while let Some(current) = stack.pop() {
        out.push(current);
        // Children are pushed reversed so they pop in document order
        match current {
            Value::Array(items) => stack.extend(items.iter().rev()),
            Value::Object(map) => stack.extend(map.values().collect::<Vec<_>>().into_iter().rev()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    out
}

/// Resolves a possibly negative index against `len`.
fn resolve(index: i64, len: usize) -> Option<usize> {
    // Negative indexes count from the end
    if index < 0 {
        let from_end = usize::try_from(index.unsigned_abs()).ok()?;
        return len.checked_sub(from_end);
    }
    usize::try_from(index).ok()
}

/// Appends what `selector` picks from `node`.
fn apply<'a>(node: &'a Value, selector: &Selector, out: &mut Vec<&'a Value>) {
    // The selector and the node kind decide what is picked
    match (selector, node) {
        // A name picks one member
        (Selector::Name(name), Value::Object(map)) => out.extend(map.get(name)),
        // An index picks one element
        (Selector::Index(index), Value::Array(items)) => {
            out.extend(resolve(*index, items.len()).and_then(|at| items.get(at)));
        }
        // A wildcard picks every child
        (Selector::Wildcard, Value::Array(items)) => out.extend(items.iter()),
        (Selector::Wildcard, Value::Object(map)) => out.extend(map.values()),
        // A slice picks a range of elements, clamped to the array
        (Selector::Slice(from, to), Value::Array(items)) => {
            let len = items.len();
            let start = from.and_then(|f| resolve(f, len)).unwrap_or(0).min(len);
            // The end is explicit or the array length
            let end = match to {
                // An explicit end is resolved against the length
                Some(t) => resolve(*t, len).unwrap_or(0).min(len),
                // No end means the rest of the array
                None => len,
            };
            // An empty or inverted range picks nothing
            if start < end {
                out.extend(items.iter().skip(start).take(end.saturating_sub(start)));
            }
        }
        // Anything else matches nothing
        (Selector::Name(_) | Selector::Index(_) | Selector::Wildcard | Selector::Slice(..), _) => {}
    }
}

/// Parses the path into steps.
fn parse_path(path: &str) -> Result<Vec<Step>, SxcuError> {
    let chars: Vec<char> = path.chars().collect();
    // The path must start at the root
    if chars.first() != Some(&'$') {
        return Err(bad(path));
    }
    let mut steps = Vec::new();
    let mut i = 1usize;
    // One step per `.name`, `..name` or `[…]`
    while let Some(&c) = chars.get(i) {
        // The character after a step decides which step follows
        match c {
            '.' => {
                // `..` is a recursive descent
                let recursive = chars.get(i.saturating_add(1)) == Some(&'.');
                // Skip one dot, or two for a recursive descent
                let dots = if recursive { 2 } else { 1 };
                i = i.saturating_add(dots);
                // What follows the dots is a bracket, a wildcard or a name
                match chars.get(i) {
                    // `.[…]` / `..[…]`
                    Some('[') => {
                        let (selector, next) = parse_bracket(&chars, i, path)?;
                        steps.push(Step { recursive, selector });
                        i = next;
                    }
                    // `.*`
                    Some('*') => {
                        steps.push(Step {
                            recursive,
                            selector: Selector::Wildcard,
                        });
                        i = i.saturating_add(1);
                    }
                    // `.name` runs to the next `.` or `[`
                    Some(_) => {
                        let name: String = chars
                            .iter()
                            .skip(i)
                            .take_while(|ch| **ch != '.' && **ch != '[')
                            .collect();
                        // An empty name (`$..` or `$.[`) is not a path
                        if name.is_empty() {
                            return Err(bad(path));
                        }
                        i = i.saturating_add(name.chars().count());
                        steps.push(Step {
                            recursive,
                            selector: Selector::Name(name),
                        });
                    }
                    // A trailing dot has nothing to select
                    None => return Err(bad(path)),
                }
            }
            '[' => {
                let (selector, next) = parse_bracket(&chars, i, path)?;
                steps.push(Step {
                    recursive: false,
                    selector,
                });
                i = next;
            }
            // Anything else cannot start a step
            _ => return Err(bad(path)),
        }
    }
    Ok(steps)
}

/// Parses `[…]` starting at `open`; returns the selector and the index after `]`.
fn parse_bracket(chars: &[char], open: usize, path: &str) -> Result<(Selector, usize), SxcuError> {
    let start = open.saturating_add(1);
    // The first character inside the bracket picks the form
    match chars.get(start) {
        // `[*]`
        Some('*') => {
            // The wildcard must be closed right away
            if chars.get(start.saturating_add(1)) != Some(&']') {
                // `[*x` is not a path
                return Err(bad(path));
            }
            Ok((Selector::Wildcard, start.saturating_add(2)))
        }
        // `['name']` or `["name"]`, with `\` escaping the next character
        Some(&quote) if quote == '\'' || quote == '"' => {
            let mut name = String::new();
            let mut i = start.saturating_add(1);
            let mut escape = false;
            // Read to the closing quote
            while let Some(&c) = chars.get(i) {
                i = i.saturating_add(1);
                // The previous backslash makes this character literal
                if escape {
                    name.push(c);
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == quote {
                    // The quote must be followed by `]`
                    if chars.get(i) != Some(&']') {
                        return Err(bad(path));
                    }
                    return Ok((Selector::Name(name), i.saturating_add(1)));
                } else {
                    name.push(c);
                }
            }
            Err(bad(path))
        }
        // `[n]`, `[-n]`, `[a:b]`
        Some(_) => {
            let body: String = chars.iter().skip(start).take_while(|c| **c != ']').collect();
            let end = start.saturating_add(body.chars().count());
            // The bracket must be closed
            if chars.get(end) != Some(&']') {
                return Err(bad(path));
            }
            let after = end.saturating_add(1);
            // A slice has a colon
            if let Some((from, to)) = body.split_once(':') {
                let bound = |text: &str| -> Result<Option<i64>, SxcuError> {
                    // A missing bound is open-ended
                    if text.trim().is_empty() {
                        Ok(None)
                    } else {
                        text.trim().parse().map(Some).map_err(|_| bad(path))
                    }
                };
                // Both bounds are read before the slice is built
                return Ok((Selector::Slice(bound(from)?, bound(to)?), after));
            }
            // Otherwise an index; anything else (filters, unions) is unsupported
            let index: i64 = body.trim().parse().map_err(|_| bad(path))?;
            Ok((Selector::Index(index), after))
        }
        None => Err(bad(path)),
    }
}
