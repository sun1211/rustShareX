//! Pure value logic of the widgets: number parsing and stepping, list navigation, hex colours, tooltips.
//! No `Ui` here, so the drawing code stays free of decisions (convention §8).

use egui::Color32;

/// Parses user text into a finite number; `None` for empty, junk, NaN and infinities.
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim();
    // Only ASCII digits and number punctuation: rejects words (NaN, inf), spaces and non-ASCII digits up front
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || "+-.,eE".contains(c)) {
        return None;
    }
    let commas = t.matches(',').count();
    // A single comma without a point is a decimal comma; any other comma use is ambiguous
    let normalised = if commas == 1 && !t.contains('.') {
        t.replace(',', ".")
    } else if commas == 0 {
        t.to_owned()
    } else {
        // Neither one comma nor none: not a number
        return None;
    };
    normalised.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Clamps into `min..=max`; NaN becomes `min`; an inverted range collapses to `min`.
pub fn clamp_number(value: f64, min: f64, max: f64) -> f64 {
    // NaN compares false everywhere, so it is handled before clamping
    if value.is_nan() {
        return min;
    }
    // `max`/`min` (not `clamp`) never panic on inverted or NaN bounds
    value.max(min).min(max.max(min))
}

/// Rounds to `decimals` digits to remove float noise such as `0.30000000000000004`.
fn round_to(value: f64, decimals: usize) -> f64 {
    let scale = 10f64.powi(i32::try_from(decimals).unwrap_or(6));
    (value * scale).round() / scale
}

/// Moves `value` by `steps` multiples of `step`, snapped to the step grid from `min`, then clamped.
pub fn step_number(value: f64, steps: i32, step: f64, min: f64, max: f64) -> f64 {
    // A bad step counts as 1; an unbounded minimum puts the grid origin at 0
    let step = if step.is_finite() && step > 0.0 { step } else { 1.0 };
    let origin = if min.is_finite() { min } else { 0.0 };
    let value = clamp_number(value, min, max);
    // No movement keeps the clamped value
    if steps == 0 {
        return value;
    }
    let position = (value - origin) / step;
    let nearest = position.round();
    // On-grid values (within float noise) move from where they are; off-grid values move to the next grid point
    let base = if (position - nearest).abs() < 1e-9 {
        nearest
    } else if steps > 0 {
        position.floor()
    } else {
        position.ceil()
    };
    let decimals = decimals_for_step(step).max(decimals_for_step(origin.abs()));
    let moved = origin + (base + f64::from(steps)) * step;
    clamp_number(round_to(moved, decimals), min, max)
}

/// The value after the user commits `text`: the parsed number clamped, or `current` when the text is not a number.
pub fn commit_number(text: &str, current: f64, min: f64, max: f64) -> f64 {
    // Junk keeps the previous value (clamped, in case that was out of range or NaN)
    clamp_number(parse_number(text).unwrap_or(current), min, max)
}

/// Number of decimals needed to show multiples of `step` exactly (capped at 6).
pub fn decimals_for_step(step: f64) -> usize {
    // Steps that are not positive numbers show whole numbers
    if !step.is_finite() || step <= 0.0 {
        return 0;
    }
    // Rust prints the shortest exact decimal form: count the digits after the point
    format!("{step}")
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len())
        .min(6)
}

/// Text of a number with `decimals` digits; NaN is empty and negative zero is plain zero.
pub fn format_number(value: f64, decimals: usize) -> String {
    // NaN and infinities have no field text
    if !value.is_finite() {
        return String::new();
    }
    let text = format!("{value:.decimals$}");
    // "-0" and "-0.0" (from -0.0 or tiny negatives) lose the sign
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_owned(),
        Some(_) | None => text,
    }
}

/// Text of a number box: as the old box prints its value (`value={value}`), the shortest form of `format_number`.
pub fn format_field_number(value: f64, decimals: usize) -> String {
    let text = format_number(value, decimals);
    // Only a fraction has zeros to drop: "20" keeps its zero
    match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_owned(),
        false => text,
    }
}

/// The index after moving `delta` rows without wrapping; `None` for an empty list.
pub fn step_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    // Nothing to select in an empty list
    if len == 0 {
        return None;
    }
    let last = len - 1;
    // No selection yet: forward starts at the top, backward at the bottom
    let Some(current) = current else {
        return Some(if delta >= 0 { 0 } else { last }); // direction picks the edge
    };
    let current = current.min(last);
    // Saturating moves never wrap and never overflow
    Some(if delta < 0 {
        current.saturating_sub(delta.unsigned_abs())
    } else {
        current.saturating_add(delta.unsigned_abs()).min(last)
    })
}

/// The next enabled index in `delta` direction, wrapping around; `None` when nothing is enabled.
pub fn cycle_index(current: usize, enabled: &[bool], delta: isize) -> Option<usize> {
    let len = enabled.len();
    // No entries, nothing to select
    if len == 0 {
        return None;
    }
    let start = current % len;
    let is_enabled = |i: usize| enabled.get(i).copied().unwrap_or(false);
    // Zero delta keeps the entry when it is usable
    if delta == 0 {
        return is_enabled(start).then_some(start);
    }
    let forward = delta > 0;
    // Visit every entry once, ending on the start itself, and take the first enabled one
    (1..=len)
        .map(|k| {
            // Direction decides which neighbour comes next, wrapping at the ends
            if forward {
                (start + k) % len
            } else {
                (start + len - k) % len
            }
        })
        .find(|&i| is_enabled(i))
}

/// The first label at or after `from` (wrapping) that starts with `prefix`, ignoring case.
pub fn find_by_prefix(labels: &[&str], prefix: &str, from: usize) -> Option<usize> {
    let len = labels.len();
    // An empty prefix or list matches nothing
    if len == 0 || prefix.is_empty() {
        return None;
    }
    let prefix = prefix.to_lowercase();
    // Scan from `from`, wrapping once around the list
    (0..len).map(|k| (from % len + k) % len).find(|&i| {
        labels
            .get(i)
            .is_some_and(|label| label.to_lowercase().starts_with(&prefix))
    })
}

/// Indices of the options containing `query` (case-insensitive), prefix matches first, at most `limit`.
pub fn filter_suggestions(options: &[String], query: &str, limit: usize) -> Vec<usize> {
    let query = query.to_lowercase();
    let mut prefix = Vec::new();
    let mut inner = Vec::new();
    // Split the matches into prefix hits and substring hits, keeping list order in each
    for (i, option) in options.iter().enumerate() {
        let lower = option.to_lowercase();
        // Prefix hits rank ahead of substring hits
        if lower.starts_with(&query) {
            prefix.push(i);
        } else if lower.contains(&query) {
            inner.push(i);
        }
    }
    prefix.into_iter().chain(inner).take(limit).collect()
}

/// Slider value of a pointer position `fraction` (0..=1) along the track, snapped to `step`.
pub fn value_from_fraction(fraction: f32, min: f64, max: f64, step: f64) -> f64 {
    let max = max.max(min);
    // NaN is the left end; positions outside the track clamp to its ends
    let fraction = if fraction.is_nan() {
        0.0
    } else {
        f64::from(fraction.clamp(0.0, 1.0))
    };
    let raw = min + (max - min) * fraction;
    // No usable step means a continuous slider
    if !(step.is_finite() && step > 0.0) {
        return raw;
    }
    let snapped = min + ((raw - min) / step).round() * step;
    clamp_number(round_to(snapped, decimals_for_step(step)), min, max)
}

/// Position 0..=1 of `value` along the track; NaN and an empty range are 0.
pub fn fraction_from_value(value: f64, min: f64, max: f64) -> f32 {
    let span = max - min;
    // A NaN span is as empty as a zero one
    if value.is_nan() || span.is_nan() || span <= 0.0 {
        return 0.0;
    }
    ((value - min) / span).clamp(0.0, 1.0) as f32
}

/// Parses `#RGB`, `#RRGGBB` or `#RRGGBBAA` (the `#` is optional).
pub fn parse_hex_color(text: &str) -> Option<Color32> {
    let t = text.trim();
    let digits = t.strip_prefix('#').unwrap_or(t);
    // Hex digits only: this also rejects non-ASCII text before any byte slicing
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = |s: &str| u8::from_str_radix(s, 16).ok();
    // `#RGB` doubles each digit
    let double = |c: char| value(&format!("{c}{c}"));
    let bytes: Vec<char> = digits.chars().collect();
    // The `#RGB` shorthand, six digits, or eight digits with alpha
    match bytes.as_slice() {
        [r, g, b] => Some(Color32::from_rgb(double(*r)?, double(*g)?, double(*b)?)),
        [_, _, _, _, _, _] => Some(Color32::from_rgb(
            value(&digits[0..2])?,
            value(&digits[2..4])?,
            value(&digits[4..6])?,
        )),
        [_, _, _, _, _, _, _, _] => Some(Color32::from_rgba_unmultiplied(
            value(&digits[0..2])?,
            value(&digits[2..4])?,
            value(&digits[4..6])?,
            value(&digits[6..8])?,
        )),
        _ => None,
    }
}

/// `#RRGGBB`, or `#RRGGBBAA` when not opaque.
pub fn format_hex_color(color: Color32) -> String {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    // Opaque colours omit the alpha byte
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

/// The next enabled index in `delta` direction without wrapping (select boxes); `current` stays when none is left.
pub fn step_enabled(current: Option<usize>, enabled: &[bool], delta: isize) -> Option<usize> {
    let is_enabled = |i: usize| enabled.get(i).copied().unwrap_or(false);
    // Visit the rows in the direction of travel from the one after `current` (or from the end for no selection)
    let candidates: Vec<usize> = match (current, delta >= 0) {
        (Some(c), true) => (c.saturating_add(1)..enabled.len()).collect(),
        (Some(c), false) => (0..c.min(enabled.len())).rev().collect(),
        (None, true) => (0..enabled.len()).collect(),
        (None, false) => (0..enabled.len()).rev().collect(),
    };
    candidates.into_iter().find(|&i| is_enabled(i)).or(current)
}

/// The first enabled index, or `None`.
pub fn first_enabled(enabled: &[bool]) -> Option<usize> {
    enabled.iter().position(|&e| e)
}

/// The last enabled index, or `None`.
pub fn last_enabled(enabled: &[bool]) -> Option<usize> {
    enabled.iter().rposition(|&e| e)
}

/// Tooltip text: the label, plus the shortcut in parentheses when there is one.
pub fn tooltip_text(label: &str, shortcut: Option<&str>) -> String {
    // Empty shortcuts count as none
    match shortcut.filter(|s| !s.is_empty()) {
        Some(shortcut) if label.is_empty() => shortcut.to_owned(),
        Some(shortcut) => format!("{label} ({shortcut})"),
        None => label.to_owned(),
    }
}

/// A key of a list box or tab list, reduced to what moves the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKey {
    /// One row down.
    Down,
    /// One row up.
    Up,
    /// The first row.
    Home,
    /// The last row.
    End,
    /// Any other key: nothing moves.
    Other,
}

/// The row a list key selects: arrows stop at the edges, Home/End jump, unknown keys keep `current`; `None` for an
/// empty list.
pub fn next_index(key: ListKey, current: Option<usize>, count: usize) -> Option<usize> {
    // Nothing to move in an empty list
    if count == 0 {
        return None;
    }
    // Arrow keys step without wrapping; the edge keys jump
    match key {
        ListKey::Down => step_index(current, count, 1),
        ListKey::Up => step_index(current, count, -1),
        ListKey::Home => Some(0),
        ListKey::End => Some(count - 1),
        ListKey::Other => current,
    }
}

/// The index a roving group (tabs, radios) moves to: Home and End jump to the ends, a non-zero `delta` cycles to the
/// next enabled entry with wrap, nothing pressed gives `None`.
pub fn group_target(delta: isize, home: bool, end: bool, current: usize, enabled: &[bool]) -> Option<usize> {
    // The edge keys win over the arrows
    if home {
        return first_enabled(enabled);
    }
    // End jumps to the last enabled entry
    if end {
        return last_enabled(enabled);
    }
    // No key, no move
    if delta == 0 {
        return None;
    }
    cycle_index(current, enabled, delta)
}

/// A node of the settings tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    /// Stable id (never shown).
    pub id: String,
    /// Visible, translated label.
    pub label: String,
    /// Optional leading glyph.
    pub icon: Option<crate::icons::Icon>,
    /// Nested pages; empty for a leaf.
    pub children: Vec<TreeNode>,
    /// The node has a page of its own: a click selects it, not its first leaf (the task settings window passes no `redirects`).
    pub own_page: bool,
    /// Drawn as current beside the selected node: the category whose first page is open (`$TS` `isCurrent` with `redirects`).
    pub current: bool,
}

impl TreeNode {
    /// A leaf with no icon.
    pub fn leaf(id: &str, label: &str) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            icon: None,
            children: Vec::new(),
            own_page: false,
            current: false,
        }
    }

    /// A parent with the given children and no icon.
    pub fn parent(id: &str, label: &str, children: Vec<TreeNode>) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            icon: None,
            children,
            own_page: false,
            current: false,
        }
    }
}

/// The id a click on `node` selects: selecting a parent selects its first leaf (settings navigation rule), unless the parent has a
/// page of its own.
pub fn resolve_selection(node: &TreeNode) -> &str {
    // Follow the first child down to a leaf; a parent with its own page stops here
    match node.children.first().filter(|_| !node.own_page) {
        Some(first) => resolve_selection(first),
        None => &node.id,
    }
}

/// The part of `nodes` that matches every whitespace-separated term of `query` (case-insensitive): a matching node
/// keeps all its children, a non-matching one stays only with its matching children; a blank query keeps everything.
pub fn filter_tree(nodes: &[TreeNode], query: &str) -> Vec<TreeNode> {
    let terms: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    // No terms: everything stays
    if terms.is_empty() {
        return nodes.to_vec();
    }
    nodes.iter().filter_map(|n| keep_node(n, &terms)).collect()
}

/// The filtered copy of one node, or `None` when neither it nor a descendant matches.
fn keep_node(node: &TreeNode, terms: &[String]) -> Option<TreeNode> {
    let children: Vec<TreeNode> = node.children.iter().filter_map(|c| keep_node(c, terms)).collect();
    let label = node.label.to_lowercase();
    let matches = terms.iter().all(|t| label.contains(t.as_str()));
    // A node with no match of its own and no matching child disappears
    if !matches && children.is_empty() {
        return None;
    }
    Some(TreeNode {
        // A self-match keeps the whole subtree, otherwise only the matching children survive
        children: if matches { node.children.clone() } else { children },
        ..node.clone()
    })
}

/// A hover hint split into the control name and an optional trailing shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// The control name.
    pub name: String,
    /// The shortcut, e.g. `Ctrl+S`.
    pub shortcut: Option<String>,
}

/// Splits `Save (Ctrl+S)` into name and shortcut; prose in brackets such as `Delete (3 items)` stays in the name.
pub fn split_hint(text: &str) -> Hint {
    let plain = || Hint {
        name: text.to_owned(),
        shortcut: None,
    };
    // The text must end with a closing bracket
    let Some(body) = text.strip_suffix(')') else {
        return plain();
    };
    // The last opening bracket starts the candidate shortcut
    let Some(open) = body.rfind('(') else {
        return plain();
    };
    let (head, shortcut) = (&body[..open], &body[open + 1..]);
    let name = head.trim_end();
    // A name must precede the bracket and be separated from it by whitespace
    if name.is_empty() || name.len() == head.len() || !is_shortcut(shortcut) {
        return plain();
    }
    Hint {
        name: name.to_owned(),
        shortcut: Some(shortcut.to_owned()),
    }
}

/// Whether `text` is a key chord: `+`-joined keys of 1 to 14 characters with no spaces or brackets inside a key.
fn is_shortcut(text: &str) -> bool {
    // Keys may be separated by `+` with optional single spaces around it
    text.split('+').all(|key| {
        let key = key.trim_matches(' ');
        let len = key.chars().count();
        (1..=14).contains(&len) && !key.contains(char::is_whitespace) && !key.contains(['(', ')'])
    })
}

/// Where a hint of `hint` size goes for an `anchor` control inside `viewport`: centred below with an 8px gap, flipped
/// above when it does not fit, and kept 4px inside the left and right edges.
pub fn place_hint(anchor: egui::Rect, hint: egui::Vec2, viewport: egui::Rect) -> egui::Pos2 {
    let (gap, edge) = (8.0, 4.0);
    let below = anchor.bottom() + gap;
    // Flip above the control when the hint would leave the bottom
    let top = if below + hint.y + edge > viewport.bottom() {
        anchor.top() - gap - hint.y
    } else {
        below
    };
    // Centre on the control, then clamp to the side edges (the left edge wins on tiny viewports)
    let left = (anchor.center().x - hint.x / 2.0)
        .min(viewport.right() - edge - hint.x)
        .max(viewport.left() + edge);
    egui::Pos2::new(left, top)
}

/// The hint text of a control: the title when there is one, else the accessible name unless the control already
/// prints it.
pub fn get_hint_text(title: Option<&str>, name: Option<&str>, printed: Option<&str>) -> Option<String> {
    // An explicit title always wins
    if let Some(title) = title.filter(|t| !t.is_empty()) {
        return Some(title.to_owned());
    }
    // A name that equals the printed text would only repeat it
    name.filter(|n| !n.is_empty() && Some(*n) != printed)
        .map(str::to_owned)
}

/// The control Tab (`forward`) or Shift+Tab (`backward`) moves to inside a trapped dialog, wrapping at both ends.
#[must_use]
pub fn get_trap_target(count: usize, current: usize, forward: bool, backward: bool) -> Option<usize> {
    // Nothing to move between
    if count == 0 {
        return None;
    }
    // Forward wraps from the last to the first
    if forward {
        return Some((current + 1) % count);
    }
    // Backward wraps from the first to the last
    backward.then(|| (current + count - 1) % count)
}
