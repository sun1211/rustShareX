//! Value rules of the task settings controls: what a window may store, and how stored values read back.
//!
//! Original: the `TaskSettingsPageBuilder` controls. Ported from: `$TS model.ts` (`coerceValue`, `regionOf`, `argbOf`,
//! `toArgbHex`, `listValueOf`, `listChoices`, `timeZoneEntries`) and the list editors of `task/editors.tsx`.

use sx_settings_model::{Choice, Control, ControlKind, clamp_number};
use sx_sharex_json::{Object, Value};

/// Limits of the preconfigured region boxes (positions may be negative on multi-monitor layouts).
const POSITION: (f64, f64) = (-100_000.0, 100_000.0);
/// Limits of a region's width and height.
const SIZE: (f64, f64) = (0.0, 100_000.0);
/// Width limits of the toast size box.
const TOAST_WIDTH: (f64, f64) = (100.0, 2000.0);
/// Height limits of the toast size box.
const TOAST_HEIGHT: (f64, f64) = (50.0, 2000.0);

/// A number as the document stores it: a whole value as an integer, else a float.
pub fn number_value(value: f64) -> Value {
    // JSON integers stay integers so a saved file does not grow `.0`
    if value.fract() == 0.0 && value.abs() < 1e15 {
        // Whole numbers are written without a fraction
        Value::from(value as i64)
    } else {
        Value::from_f64(value)
    }
}

/// Whether a text is a `#RRGGBB` or `#RRGGBBAA` hex colour (the `#` is optional).
fn is_hex_color(text: &str) -> bool {
    let digits = text.strip_prefix('#').unwrap_or(text);
    // Six or eight hex digits and nothing else
    (digits.len() == 6 || digits.len() == 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
}

/// The member of an object under its PascalCase key or the lower-case twin.
fn member<'a>(object: &'a Value, key: &str) -> Option<&'a Value> {
    let map = object.as_object()?;
    map.get(key).or_else(|| map.get(&key.to_ascii_lowercase()))
}

/// A number member, when it is one.
fn number_member(object: &Value, key: &str) -> Option<f64> {
    member(object, key).and_then(Value::as_f64)
}

/// Checks a value from the window against the control's kind and range; numbers are clamped, never rejected for being
/// out of range. `None` refuses the value.
pub fn coerce(control: &Control, value: &Value) -> Option<Value> {
    // One rule per kind of control
    match &control.kind {
        ControlKind::Check { .. } => value.as_bool().map(Value::from),
        ControlKind::Number { min, max } => value.as_f64().map(|n| number_value(clamp_number(*min, *max, n))),
        ControlKind::Text { .. } | ControlKind::Job | ControlKind::Folder => value.as_str().map(Value::from),
        ControlKind::Select { options, .. } => {
            let text = value.as_str()?;
            // Only an offered option can be stored
            options.iter().any(|o| o.value == text).then(|| Value::from(text))
        }
        ControlKind::Custom { editor } => coerce_custom(editor, value),
        // Notes, buttons and the plain colour/size kinds have no task value
        ControlKind::Note | ControlKind::Action { .. } | ControlKind::Color | ControlKind::Size => None,
    }
}

/// The rule of a custom editor, named by its editor string (`color:<fallback>`, `size`, `region`, `list:<source>`,
/// `path:<kind>`); the other editors validate their own payload.
fn coerce_custom(editor: &str, value: &Value) -> Option<Value> {
    // Colours, sizes, regions and text lists have a shape; the rest only need to be a list, text or object
    if editor.starts_with("color:") {
        let text = value.as_str().filter(|t| is_hex_color(t))?;
        let hex = text.strip_prefix('#').unwrap_or(text).to_ascii_uppercase();
        // ARGB colours keep eight digits: six-digit input is opaque (alpha FF first)
        return Some(Value::from(if hex.len() == 6 {
            format!("#FF{hex}")
        } else {
            format!("#{hex}")
        }));
    }
    // A toast size is a width and a height within bounds
    if editor == "size" {
        let width = number_member(value, "Width")?;
        let height = number_member(value, "Height")?;
        let mut object = Object::new();
        // Each side is clamped into its own range
        object.insert(
            "Width",
            number_value(clamp_number(TOAST_WIDTH.0, TOAST_WIDTH.1, width)),
        );
        object.insert(
            "Height",
            number_value(clamp_number(TOAST_HEIGHT.0, TOAST_HEIGHT.1, height)),
        );
        // The clamped size
        return Some(Value::Object(object));
    }
    // A region is four numbers
    if editor == "region" {
        let [x, y, w, h] = ["X", "Y", "Width", "Height"].map(|key| number_member(value, key));
        let mut object = Object::new();
        // Positions may be negative; sizes may not
        object.insert("X", number_value(clamp_number(POSITION.0, POSITION.1, x?)));
        object.insert("Y", number_value(clamp_number(POSITION.0, POSITION.1, y?)));
        object.insert("Width", number_value(clamp_number(SIZE.0, SIZE.1, w?)));
        object.insert("Height", number_value(clamp_number(SIZE.0, SIZE.1, h?)));
        // The clamped region
        return Some(Value::Object(object));
    }
    // Device ids, language tags, time zones and paths are text; the host decides whether they still exist
    if editor.starts_with("list:") || editor.starts_with("path:") {
        return value.as_str().map(Value::from);
    }
    // Other editors store lists, flag text or objects
    match value {
        Value::Array(_) | Value::String(_) | Value::Object(_) => Some(value.clone()),
        Value::Null | Value::Bool(_) | Value::Number(_) => None,
    }
}

/// A stored .NET rectangle as `[x, y, width, height]`; missing parts read as 0.
pub fn region_of(value: &Value) -> [f64; 4] {
    ["X", "Y", "Width", "Height"].map(|key| number_member(value, key).unwrap_or(0.0))
}

/// One channel of a colour as 0–255.
fn channel(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// `(a, r, g, b)` of a stored colour (`#AARRGGBB`, `#RRGGBB`, `Transparent`, `{A,R,G,B}`), or `None` when it is neither.
fn parse_stored_color(value: &Value) -> Option<(u8, u8, u8, u8)> {
    // Text forms first
    if let Some(text) = value.as_str() {
        let text = text.trim();
        // The named transparent colour
        if text.eq_ignore_ascii_case("transparent") {
            return Some((0, 255, 255, 255));
        }
        let hex = text.strip_prefix('#').unwrap_or(text);
        // Eight digits are alpha first, six are opaque RGB
        if (hex.len() != 6 && hex.len() != 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
        // The channels in a, r, g, b order
        return Some(if hex.len() == 8 {
            (byte(0), byte(2), byte(4), byte(6))
        } else {
            (255, byte(0), byte(2), byte(4))
        });
    }
    // The object form {A, R, G, B}
    let [a, r, g, b] = ["A", "R", "G", "B"].map(|key| number_member(value, key));
    Some((channel(a?), channel(r?), channel(g?), channel(b?)))
}

/// The colour input's `#RRGGBB` and the 0–255 alpha of a stored colour; the fallback when it cannot be read.
pub fn argb_of(value: &Value, fallback: &str) -> (String, u8) {
    let base = parse_stored_color(&Value::from(fallback)).unwrap_or((255, 0, 0, 0));
    let (a, r, g, b) = parse_stored_color(value).unwrap_or(base);
    (format!("#{r:02X}{g:02X}{b:02X}"), a)
}

/// `#AARRGGBB` from the colour input's `#RRGGBB` and an alpha (clamped to 0–255).
pub fn to_argb_hex(rgb: &str, alpha: f64) -> String {
    let digits: String = rgb
        .trim_start_matches('#')
        .chars()
        .take(6)
        .collect::<String>()
        .to_ascii_uppercase();
    format!("#{:02X}{digits}", channel(alpha))
}

/// A stored list value as the combo's option value: text as is; an old `TimeZoneInfo` object by its `Id`.
pub fn list_value_of(value: &Value) -> String {
    // Plain ids (device names, language tags, IANA zones)
    if let Some(text) = value.as_str() {
        return text.to_owned();
    }
    member(value, "Id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

/// An entry the host listed: a device, an OCR language or a time zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListEntry {
    /// The stored id.
    pub id: String,
    /// The shown name.
    pub name: String,
}

/// The entries of a run-time combo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListChoices {
    /// The options in order.
    pub options: Vec<Choice>,
    /// The combo cannot be used (no entries at all).
    pub empty: bool,
    /// Text shown in an empty combo.
    pub placeholder: Option<&'static str>,
}

/// The labels of one list source: the "Default" entry, the "Unavailable" prefix and the empty-list text.
fn list_text(source: &str) -> (Option<&'static str>, &'static str, &'static str) {
    // One row per run-time combo of the original
    match source {
        "microphones" => (Some("Default microphone"), "Unavailable microphone", "No devices"),
        "system-audio" => (
            Some("Default system audio device"),
            "Unavailable system audio device",
            "No devices",
        ),
        "cameras" => (Some("Default camera"), "Unavailable camera", "No devices"),
        "ocr-languages" => (None, "Unavailable language", "OCR languages are unavailable"),
        _ => (None, "Unknown time zone", "No time zones"),
    }
}

/// The entries of a run-time combo: devices start with "Default" (`""`), a saved id the system no longer lists stays
/// selectable as "Unavailable …", OCR languages are sorted by name, and an empty list disables the combo.
pub fn list_choices(source: &str, entries: &[ListEntry], stored: &Value) -> ListChoices {
    let (default, unavailable, none) = list_text(source);
    let saved = list_value_of(stored);
    // 1. Cameras, OCR languages and time zones without entries cannot be used
    if entries.is_empty() && (source == "cameras" || default.is_none()) {
        return ListChoices {
            options: Vec::new(),
            empty: true,
            placeholder: Some(none),
        };
    }
    // 2. OCR languages read best sorted by their display name
    let mut listed = entries.to_vec();
    // Only the language list is sorted
    if source == "ocr-languages" {
        listed.sort_by_key(|e| e.name.to_lowercase());
    }
    let mut options: Vec<Choice> = listed
        .into_iter()
        .map(|e| Choice {
            value: e.id,
            label: e.name,
        })
        .collect();
    // 3. Devices offer the system default first
    if let Some(label) = default {
        options.insert(
            0,
            Choice {
                value: String::new(),
                label: label.to_owned(),
            },
        );
    }
    // 4. A saved id that is not listed any more is kept and shown as unavailable
    if !saved.is_empty() && !options.iter().any(|o| o.value == saved) {
        options.push(Choice {
            label: format!("{unavailable} ({saved})"),
            value: saved,
        });
    }
    ListChoices {
        options,
        empty: false,
        placeholder: None,
    }
}

/// Common IANA zones the time zone combo offers (the system list is not read: no zone database ships with the app).
const ZONES: [&str; 40] = [
    "Africa/Cairo",
    "Africa/Johannesburg",
    "Africa/Lagos",
    "America/Anchorage",
    "America/Argentina/Buenos_Aires",
    "America/Bogota",
    "America/Chicago",
    "America/Denver",
    "America/Halifax",
    "America/Los_Angeles",
    "America/Mexico_City",
    "America/New_York",
    "America/Sao_Paulo",
    "America/Toronto",
    "Asia/Bangkok",
    "Asia/Dhaka",
    "Asia/Dubai",
    "Asia/Ho_Chi_Minh",
    "Asia/Hong_Kong",
    "Asia/Jakarta",
    "Asia/Karachi",
    "Asia/Kolkata",
    "Asia/Seoul",
    "Asia/Shanghai",
    "Asia/Singapore",
    "Asia/Tehran",
    "Asia/Tokyo",
    "Atlantic/Reykjavik",
    "Australia/Adelaide",
    "Australia/Perth",
    "Australia/Sydney",
    "Europe/Amsterdam",
    "Europe/Berlin",
    "Europe/Istanbul",
    "Europe/London",
    "Europe/Madrid",
    "Europe/Moscow",
    "Europe/Paris",
    "Pacific/Auckland",
    "Pacific/Honolulu",
];

/// The time zones of the combo, UTC first (the original's default is UTC).
pub fn time_zone_entries() -> Vec<ListEntry> {
    let mut entries = vec![ListEntry {
        id: "UTC".to_owned(),
        name: "UTC".to_owned(),
    }];
    entries.extend(ZONES.iter().map(|zone| ListEntry {
        id: (*zone).to_owned(),
        name: zone.replace('_', " "),
    }));
    entries
}

/// A comma-separated list as items: split on commas, trimmed, empty ones dropped.
pub fn parse_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}
