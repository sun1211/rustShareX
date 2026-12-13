//! Generator for `generated.rs`: reads the CSS custom properties of `docs/design/v2/sharex-design.html`.
//!
//! This is the in-crate stand-in for `cargo xtask gen-theme` (xtask is owned by another card): the test
//! `generated_theme_is_up_to_date` fails when the file is stale, and `SX_UPDATE_THEME=1` rewrites it.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// One theme block of the HTML: custom property name (without `--sx-`) to its raw value.
pub(crate) type Tokens = BTreeMap<String, String>;

/// Which `<style>` block a line belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    /// Outside any token block.
    None,
    /// `:root { … }`, the dark theme and every non-colour token.
    Dark,
    /// `:root[data-theme="light"] { … }`, colour overrides.
    Light,
}

/// Parses the dark block and the light overrides out of the design HTML.
pub(crate) fn parse(html: &str) -> (Tokens, Tokens) {
    let mut dark = Tokens::new();
    let mut light = Tokens::new();
    let mut block = Block::None;
    // Walk the document line by line, switching block at the selector lines
    for line in html.lines() {
        let line = line.trim();
        // The two selectors open a block; the dark one must be exactly `:root {`
        if line == ":root {" {
            block = Block::Dark;
        } else if line == ":root[data-theme=\"light\"] {" {
            block = Block::Light;
        } else if line == "}" {
            // A closing brace ends whichever block was open
            block = Block::None;
        } else if let Some((name, value)) = split_property(line) {
            // A property line goes to the open block; properties outside both blocks are ignored
            match block {
                Block::Dark => {
                    dark.insert(name, value);
                }
                Block::Light => {
                    light.insert(name, value);
                }
                Block::None => {}
            }
        }
    }
    (dark, light)
}

/// Splits `--sx-name: value;` into `(name, value)`; `None` for any other line.
fn split_property(line: &str) -> Option<(String, String)> {
    // Only `--sx-` custom properties are tokens
    let rest = line.strip_prefix("--sx-")?;
    let (name, value) = rest.split_once(':')?;
    // The value runs up to the trailing semicolon
    let value = value.trim().strip_suffix(';')?;
    Some((name.trim().to_owned(), value.trim().to_owned()))
}

/// Parses `12px` or a bare number into a float; `None` for anything else.
fn px(value: &str) -> Option<f64> {
    // `px` is optional: `--sx-icon-stroke` is a bare number
    let number = value.strip_suffix("px").unwrap_or(value);
    number.parse::<f64>().ok()
}

/// Parses `120ms` into seconds.
fn seconds(value: &str) -> Option<f64> {
    let millis = value.strip_suffix("ms")?.parse::<f64>().ok()?;
    Some(millis / 1000.0)
}

/// Parses `#RRGGBB` or `rgba(r,g,b,a)` into premultiplied-ready `(r, g, b, a)`.
fn color(value: &str) -> Option<(u8, u8, u8, u8)> {
    // Hex colours are opaque
    if let Some(hex) = value.strip_prefix('#') {
        let n = u32::from_str_radix(hex, 16).ok()?;
        // Six digits only: the design never uses the short or alpha forms
        if hex.len() != 6 {
            return None;
        }
        return Some(((n >> 16) as u8, (n >> 8) as u8, n as u8, 255));
    }
    // `rgba(8,9,12,.46)`: three channels and an alpha in 0..1
    let inner = value.strip_prefix("rgba(")?.strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    // Exactly four components
    if parts.len() != 4 {
        return None;
    }
    let r = parts.first()?.parse::<u8>().ok()?;
    let g = parts.get(1)?.parse::<u8>().ok()?;
    let b = parts.get(2)?.parse::<u8>().ok()?;
    let a = (parts.get(3)?.parse::<f64>().ok()? * 255.0).round() as u8;
    Some((r, g, b, a))
}

/// The percentage in `color-mix(in srgb, var(--sx-accent) 88%, #fff)`.
fn mix_percent(value: &str) -> Option<u32> {
    // Text right after the accent variable
    let after = value.split("var(--sx-accent) ").nth(1)?;
    after.split('%').next()?.parse().ok()
}

/// `bg-app` to `BG_APP` (or `bg_app` with `lower`).
fn ident(name: &str, lower: bool) -> String {
    // Hyphens become underscores; the case follows the item kind
    let id = name.replace('-', "_");
    // Constants are upper case, fields lower case
    if lower { id } else { id.to_ascii_uppercase() }
}

/// A Rust colour expression for `(r, g, b, a)`.
fn color_expr(c: (u8, u8, u8, u8)) -> String {
    let (r, g, b, a) = c;
    // Opaque colours use the plain constructor
    if a == 255 {
        return format!("Color32::from_rgb({r}, {g}, {b})");
    }
    // Translucent ones are stored premultiplied, as egui expects
    let p = |ch: u8| (f64::from(ch) * f64::from(a) / 255.0).round() as u8;
    format!(
        "Color32::from_rgba_premultiplied({}, {}, {}, {a})",
        p(r),
        p(g),
        p(b)
    )
}

/// The whole text of `generated.rs`.
pub(crate) fn generate(html: &str) -> String {
    // Both themes come from the one file; the dark block holds every token
    let (dark, light_overrides) = parse(html);
    // The light theme is the dark one with its overrides on top
    let mut light = dark.clone();
    light.extend(light_overrides);
    let mut out = String::new();
    out.push_str("//! @generated from `docs/design/v2/sharex-design.html` by `theme::generator`. Do not edit by hand:\n");
    out.push_str("//! regenerate with `SX_UPDATE_THEME=1 cargo test -p sx-ui-kit generated_theme`.\n\n");
    out.push_str("use egui::Color32;\n\n");
    // Each section below appends its constants to the one output text
    dimensions(&mut out, &dark);
    text_styles(&mut out, &dark);
    accent(&mut out, &dark);
    shadows(&mut out, &dark, &light);
    palette(&mut out, &dark, &light);
    out
}

/// Pixel sizes, durations and the icon stroke as `f32` constants.
fn dimensions(out: &mut String, tokens: &Tokens) {
    // Every non-text, non-colour token with a numeric value
    for (name, value) in tokens {
        // Typography and colour tokens have their own sections
        if name.starts_with("text-") || name.starts_with("color-") || name.starts_with("accent") {
            continue;
        }
        // Durations are exported in seconds, sizes in points
        let number = seconds(value).or_else(|| px(value));
        // Font stacks, easings and shadows are not numbers and are skipped
        if let Some(number) = number {
            let _ = writeln!(out, "/// `--sx-{name}`: `{value}`.");
            let _ = writeln!(out, "pub const {}: f32 = {number:?};", ident(name, false));
        }
    }
    out.push('\n');
}

/// The type scale as one table.
fn text_styles(out: &mut String, tokens: &Tokens) {
    // Style names, sorted like the map keys
    let names: Vec<&str> = tokens
        .keys()
        .filter_map(|k| k.strip_prefix("text-").and_then(|r| r.strip_suffix("-size")))
        .collect();
    out.push_str("/// One step of the type scale.\n#[derive(Debug, Clone, Copy, PartialEq)]\n");
    out.push_str(
        "pub struct TextToken {\n    /// Token name, e.g. `body-lg`.\n    pub name: &'static str,\n",
    );
    out.push_str("    /// Font size in points.\n    pub size: f32,\n    /// Line height in points.\n    pub line: f32,\n");
    out.push_str("    /// CSS weight (400, 500, 600, 700).\n    pub weight: u16,\n");
    out.push_str("    /// Letter spacing in em.\n    pub tracking: f32,\n}\n\n");
    out.push_str("/// Every text style of the design system.\npub const TEXT_TOKENS: &[TextToken] = &[\n");
    // One row per style
    for name in names {
        let get = |part: &str| {
            tokens
                .get(&format!("text-{name}-{part}"))
                .map(String::as_str)
                .unwrap_or("0")
        };
        let size = px(get("size")).unwrap_or(0.0);
        let line = px(get("line")).unwrap_or(0.0);
        let weight = get("weight").parse::<u16>().unwrap_or(0);
        // Tracking is `0` or `0.02em`
        let tracking = get("tracking")
            .strip_suffix("em")
            .unwrap_or("0")
            .parse::<f64>()
            .unwrap_or(0.0);
        let _ = writeln!(
            out,
            "    TextToken {{ name: \"{name}\", size: {size:?}, line: {line:?}, weight: {weight}, tracking: {tracking:?} }},"
        );
    }
    out.push_str("];\n\n");
}

/// The default accent and the mix percentages for its derived shades.
fn accent(out: &mut String, tokens: &Tokens) {
    // Default accent, its end colour and the foreground on it
    for (name, constant) in [
        ("accent", "ACCENT_DEFAULT"),
        ("accent-end", "ACCENT_END_DEFAULT"),
        ("accent-fg", "ACCENT_FG_DEFAULT"),
    ] {
        let value = tokens.get(name).and_then(|v| color(v));
        // A missing token leaves the constant out, and the compile of the crate then fails loudly
        if let Some(c) = value {
            let _ = writeln!(out, "/// `--sx-{name}` of the design file.");
            let _ = writeln!(out, "pub const {constant}: Color32 = {};", color_expr(c));
        }
    }
    // Derived shades: percentage of the accent in the mix
    for (name, constant) in [
        ("accent-hover", "ACCENT_HOVER_PERCENT"),
        ("accent-subtle", "ACCENT_SUBTLE_PERCENT"),
        ("accent-subtle-hover", "ACCENT_SUBTLE_HOVER_PERCENT"),
        ("accent-border", "ACCENT_BORDER_PERCENT"),
    ] {
        // Same rule: skip what the file does not define
        if let Some(percent) = tokens.get(name).and_then(|v| mix_percent(v)) {
            let _ = writeln!(out, "/// Share of the accent in `--sx-{name}`.");
            let _ = writeln!(out, "pub const {constant}: u32 = {percent};");
        }
    }
    out.push('\n');
}

/// The parts of one `--sx-shadow-*` value, `0 8px 24px -4px rgba(0,0,0,.50)`.
struct ShadowParts {
    /// Horizontal offset.
    dx: f64,
    /// Vertical offset.
    dy: f64,
    /// Blur radius.
    blur: f64,
    /// Spread (0 when the value has none).
    spread: f64,
    /// Colour as `(r, g, b, a)`.
    rgba: (u8, u8, u8, u8),
}

/// Reads one shadow value.
fn shadow(value: &str) -> Option<ShadowParts> {
    // The colour is the `rgba(…)` at the end; the lengths come before it
    let at = value.find("rgba(")?;
    let rgba = color(value[at..].trim())?;
    let lengths: Vec<f64> = value[..at]
        .split_whitespace()
        .map(|part| part.trim_end_matches("px").parse::<f64>().ok())
        .collect::<Option<_>>()?;
    // Offset x, offset y, blur and an optional spread
    match lengths.as_slice() {
        [dx, dy, blur] => Some(ShadowParts {
            dx: *dx,
            dy: *dy,
            blur: *blur,
            spread: 0.0,
            rgba,
        }),
        [dx, dy, blur, spread] => Some(ShadowParts {
            dx: *dx,
            dy: *dy,
            blur: *blur,
            spread: *spread,
            rgba,
        }),
        _ => None,
    }
}

/// The four elevation shadows of each theme, as `DARK_SHADOWS` and `LIGHT_SHADOWS`.
fn shadows(out: &mut String, dark: &Tokens, light: &Tokens) {
    out.push_str("/// One drop shadow (`--sx-shadow-*`): offset, blur radius and spread in points. The spread can be negative.\n");
    out.push_str("#[derive(Debug, Clone, Copy, PartialEq)]\npub struct ShadowToken {\n");
    out.push_str(
        "    /// Horizontal offset.\n    pub dx: f32,\n    /// Vertical offset.\n    pub dy: f32,\n",
    );
    out.push_str("    /// Blur radius.\n    pub blur: f32,\n    /// Spread; negative shrinks the shadow.\n    pub spread: f32,\n");
    out.push_str("    /// Colour with its alpha.\n    pub color: Color32,\n}\n\n");
    out.push_str("/// The four elevations of a theme.\n#[derive(Debug, Clone, Copy, PartialEq)]\npub struct Shadows {\n");
    // One text for each elevation, in the order of the struct
    for level in ["xs", "sm", "md", "lg"] {
        let _ = writeln!(
            out,
            "    /// `--sx-shadow-{level}`.\n    pub {level}: ShadowToken,"
        );
    }
    out.push_str("}\n\n");
    // Dark first, then light
    for (title, constant, tokens) in [("dark", "DARK_SHADOWS", dark), ("light", "LIGHT_SHADOWS", light)] {
        let _ = writeln!(
            out,
            "/// The {title} shadows.\npub const {constant}: Shadows = Shadows {{"
        );
        // One constant per level; the colour keeps its alpha
        for level in ["xs", "sm", "md", "lg"] {
            // A missing or unreadable token leaves the field out, and the crate then fails to compile
            if let Some(ShadowParts {
                dx,
                dy,
                blur,
                spread,
                rgba,
            }) = tokens.get(&format!("shadow-{level}")).and_then(|v| shadow(v))
            {
                let _ = writeln!(
                    out,
                    "    {level}: ShadowToken {{ dx: {dx:?}, dy: {dy:?}, blur: {blur:?}, spread: {spread:?}, color: {} }},",
                    color_expr(rgba)
                );
            }
        }
        out.push_str("};\n\n");
    }
}

/// The colour palette struct and its two instances.
fn palette(out: &mut String, dark: &Tokens, light: &Tokens) {
    // Colour tokens, sorted by name
    let names: Vec<&str> = dark.keys().filter_map(|k| k.strip_prefix("color-")).collect();
    out.push_str("/// Every `--sx-color-*` token of one theme.\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct Palette {\n");
    // One field per colour token
    for name in &names {
        let _ = writeln!(
            out,
            "    /// `--sx-color-{name}`.\n    pub {}: Color32,",
            ident(name, true)
        );
    }
    out.push_str("}\n\n");
    // Dark first, then light
    for (title, constant, tokens) in [("dark", "DARK", dark), ("light", "LIGHT", light)] {
        let _ = writeln!(
            out,
            "/// The {title} palette.\npub const {constant}: Palette = Palette {{"
        );
        // Every field gets its value; a colour that fails to parse is a generator bug, shown as magenta
        for name in &names {
            let value = tokens.get(&format!("color-{name}")).and_then(|v| color(v));
            let expr = value.map_or_else(|| "Color32::from_rgb(255, 0, 255)".to_owned(), color_expr);
            let _ = writeln!(out, "    {}: {expr},", ident(name, true));
        }
        out.push_str("};\n\n");
    }
}
