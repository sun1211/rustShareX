//! What the image effects screens show, decided once per frame from the session (convention §8: no decisions while
//! drawing). The parameter editors are generated from the effect's schema.

use crate::host::BrowseKind;
use crate::session::{EffectsSession, PackMessage, get_pack_message_key};
use sx_color::Rgba;
use sx_effects::helpers::Gradient;
use sx_effects::{
    EffectCategory, EffectParam, LegacyKind, ParamKind, effect_catalog, effect_display_name, format_int_list,
    format_stored_color, gradient_from_stored, number_value, parse_int_list, preset_display_name,
    resolve_values, stored_color_or,
};
use sx_sharex_json::{Object, Value};

/// A stable id `s-fx-<parts>` (lower case words).
fn get_id(parts: &[&str]) -> String {
    let mut all = vec!["fx"];
    all.extend_from_slice(parts);
    sx_ui_kit::a11y::make_id(&all)
}

/// One preset of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetRow {
    /// Stable id.
    pub id: String,
    /// Shown name.
    pub label: String,
}

/// One effect of the selected preset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectRow {
    /// Stable id of the row.
    pub id: String,
    /// Stable id of its enable switch.
    pub enabled_id: String,
    /// Shown name.
    pub label: String,
    /// Runs when the preview renders.
    pub enabled: bool,
    /// The selected effect.
    pub selected: bool,
}

/// One entry of the add-effect menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuRow {
    /// Stable id.
    pub id: String,
    /// The catalog id the entry adds.
    pub effect_id: String,
    /// Shown name.
    pub label: String,
}

/// One category of the add-effect menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuGroup {
    /// Catalog key of the category's name.
    pub label_key: &'static str,
    /// The effects.
    pub rows: Vec<MenuRow>,
}

/// How a parameter is edited.
#[derive(Clone, Debug, PartialEq)]
pub enum Editor {
    /// A switch.
    Switch(bool),
    /// A number field.
    Number {
        /// The value.
        value: f64,
        /// Lowest value.
        min: f64,
        /// Highest value.
        max: f64,
        /// Step of the spinner.
        step: f64,
        /// Whole numbers only.
        whole: bool,
    },
    /// One of a list.
    Choice {
        /// Shown names.
        labels: Vec<String>,
        /// Stored names.
        values: Vec<String>,
        /// The selected one.
        selected: Option<usize>,
    },
    /// A colour stored as `{r, g, b, a}`.
    Color([u8; 4]),
    /// A colour stored as converter text.
    ColorText([u8; 4]),
    /// Whole numbers `x, y` / `w, h` / `l, t, r, b`, one field each.
    IntList {
        /// Field labels.
        labels: Vec<&'static str>,
        /// The values.
        values: Vec<i64>,
    },
    /// A gradient, edited in its own panel.
    Gradient,
    /// Text, with a browse button for paths.
    Text {
        /// The value.
        value: String,
        /// What the browse button picks, when it has one.
        browse: Option<BrowseKind>,
    },
}

/// One row of the options panel.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamRow {
    /// Stable id.
    pub id: String,
    /// The key in the effect's values.
    pub key: String,
    /// Shown label.
    pub label: String,
    /// Tooltip.
    pub hint: Option<String>,
    /// The editor.
    pub editor: Editor,
}

/// One colour stop of the gradient panel.
#[derive(Clone, Debug, PartialEq)]
pub struct StopRow {
    /// The colour.
    pub color: [u8; 4],
    /// Location in percent.
    pub location: f64,
    /// The selected stop.
    pub selected: bool,
}

/// The gradient panel.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientView {
    /// Direction names.
    pub modes: Vec<&'static str>,
    /// The selected direction.
    pub mode: Option<usize>,
    /// The stops.
    pub stops: Vec<StopRow>,
    /// A stop can be removed (two stay).
    pub can_remove: bool,
}

/// The packager dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackagerView {
    /// Assets folder text.
    pub assets: String,
    /// Package path text.
    pub output: String,
    /// Overwrite.
    pub overwrite: bool,
    /// Catalog key and success flag of the message.
    pub message: Option<(&'static str, bool)>,
    /// The image effects folder is known, so it can be opened.
    pub can_open_folder: bool,
}

/// Everything the window draws.
#[derive(Clone, Debug)]
pub struct EffectsView {
    /// The presets.
    pub presets: Vec<PresetRow>,
    /// The selected preset.
    pub preset_selected: usize,
    /// The selected preset's name as typed.
    pub preset_name: String,
    /// The effects of the selected preset.
    pub effects: Vec<EffectRow>,
    /// The selected effect's own name, empty when it has none.
    pub effect_name: String,
    /// The add-effect menu.
    pub groups: Vec<MenuGroup>,
    /// Name of the selected effect, for the options title.
    pub options_name: Option<String>,
    /// The options of the selected effect.
    pub params: Vec<ParamRow>,
    /// The gradient panel, when one is open.
    pub gradient: Option<GradientView>,
    /// An effect is selected (the effect commands apply).
    pub has_effect: bool,
    /// The preview size.
    pub preview_size: Option<(u32, u32)>,
    /// Milliseconds of the last render.
    pub preview_millis: u64,
    /// The failure of the last render.
    pub preview_error: Option<String>,
    /// Why the last dropped package was refused.
    pub import_error: Option<String>,
    /// Opened with a picture.
    pub tool_mode: bool,
    /// The packager.
    pub packager: Option<PackagerView>,
    /// The confirmation is open.
    pub confirm: bool,
}

/// The name of a camel-case word as words (`ForwardDiagonal` → `Forward Diagonal`).
#[must_use]
pub fn split_words(name: &str) -> String {
    let mut out = String::new();
    let mut previous: Option<char> = None;
    // A capital after a lower-case letter or a digit starts a new word
    for c in name.chars() {
        // Only act when the condition holds
        if c.is_uppercase() && previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit()) {
            out.push(' ');
        }
        out.push(c);
        previous = Some(c);
    }
    out
}

/// The categories of the add menu in their order.
const CATEGORIES: [(EffectCategory, &str); 4] = [
    (EffectCategory::Adjustments, "fx-category-adjustments"),
    (EffectCategory::Manipulations, "fx-category-manipulations"),
    (EffectCategory::Drawings, "fx-category-drawings"),
    (EffectCategory::Filters, "fx-category-filters"),
];

/// The add-effect menu: the 51 legacy effects, the ones a stored preset can name (`$type`).
fn get_groups() -> Vec<MenuGroup> {
    CATEGORIES
        .iter()
        .map(|(category, label_key)| MenuGroup {
            label_key,
            rows: effect_catalog()
                .by_category(*category)
                .iter()
                // The catalog's newer effects have no stored name, so a saved preset could not hold them
                .filter(|effect| effect.id().starts_with("legacy."))
                .map(|effect| MenuRow {
                    id: get_id(&["add", effect.id()]),
                    effect_id: effect.id().to_owned(),
                    label: effect.name().to_owned(),
                })
                .collect(),
        })
        .collect()
}

/// A colour as bytes.
fn get_bytes(color: Rgba) -> [u8; 4] {
    [color.r, color.g, color.b, color.a]
}

/// The labels of an integer list kind.
#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "only some variants matter here; the rest are intentionally ignored"
)]
fn get_list_labels(kind: LegacyKind) -> Vec<&'static str> {
    match kind {
        LegacyKind::Point => vec!["X", "Y"],
        LegacyKind::Size => vec!["W", "H"],
        _ => vec!["L", "T", "R", "B"],
    }
}

/// The editor of a legacy kind.
fn get_legacy_editor(kind: LegacyKind, options: Option<&[String]>, value: &Value) -> Editor {
    // One branch per case
    match kind {
        LegacyKind::Flag => Editor::Switch(value.as_bool().unwrap_or(false)),
        LegacyKind::Number => Editor::Number {
            value: value.as_f64().unwrap_or(0.0),
            min: f64::from(i32::MIN),
            max: f64::from(i32::MAX),
            step: 0.1,
            whole: false,
        },
        LegacyKind::Int => Editor::Number {
            value: value.as_f64().unwrap_or(0.0),
            min: f64::from(i32::MIN),
            max: f64::from(i32::MAX),
            step: 1.0,
            whole: true,
        },
        LegacyKind::ColorText => Editor::ColorText(get_bytes(stored_color_or(
            value,
            Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
        ))),
        LegacyKind::Choice => get_choice(options.unwrap_or_default(), value),
        LegacyKind::Gradient => Editor::Gradient,
        LegacyKind::Point | LegacyKind::Size | LegacyKind::Margins => {
            let labels = get_list_labels(kind);
            let values = parse_int_list(value, labels.len()).unwrap_or_else(|| vec![0; labels.len()]);
            Editor::IntList { labels, values }
        }
        LegacyKind::String | LegacyKind::Font => Editor::Text {
            value: value.as_str().unwrap_or_default().to_owned(),
            browse: None,
        },
    }
}

/// A choice over member names, words split.
fn get_choice(names: &[String], value: &Value) -> Editor {
    let stored = value.as_str().unwrap_or_default();
    Editor::Choice {
        labels: names.iter().map(|n| split_words(n)).collect(),
        values: names.to_vec(),
        selected: names.iter().position(|n| n == stored),
    }
}

/// The browse kind of a text parameter by its key (`ImageFilePath`/`ImageLocation` files, `ImageFolder` folders).
fn get_browse(key: &str) -> Option<BrowseKind> {
    match key {
        "ImageFilePath" | "ImageLocation" => Some(BrowseKind::File),
        "ImageFolder" => Some(BrowseKind::Folder),
        _ => None,
    }
}

/// The editor of one parameter and its current value.
#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "only some variants matter here; the rest are intentionally ignored"
)]
fn get_editor(param: &EffectParam, value: &Value) -> Editor {
    // One branch per case
    match &param.kind {
        ParamKind::Bool { .. } => Editor::Switch(value.as_bool().unwrap_or(false)),
        ParamKind::IntSlider(s) | ParamKind::FloatSlider(s) => Editor::Number {
            value: value.as_f64().unwrap_or(s.default_value),
            min: s.minimum,
            max: s.maximum,
            step: s.tick_frequency.max(f64::EPSILON),
            whole: matches!(param.kind, ParamKind::IntSlider(_)),
        },
        ParamKind::IntNumeric(n) | ParamKind::DoubleNumeric(n) => Editor::Number {
            value: value.as_f64().unwrap_or(n.default_value),
            min: n.minimum,
            max: n.maximum,
            step: n.increment,
            whole: matches!(param.kind, ParamKind::IntNumeric(_)),
        },
        ParamKind::Enum { options, .. } => {
            let stored = value.as_str().unwrap_or_default();
            Editor::Choice {
                labels: options.iter().map(|o| o.label.clone()).collect(),
                values: options.iter().map(|o| o.value.clone()).collect(),
                selected: options.iter().position(|o| o.value == stored),
            }
        }
        ParamKind::Color { default_value } => Editor::Color(get_bytes(read_color(value, *default_value))),
        ParamKind::Text { .. } => Editor::Text {
            value: value.as_str().unwrap_or_default().to_owned(),
            browse: get_browse(&param.key),
        },
        ParamKind::FilePath { .. } => Editor::Text {
            value: value.as_str().unwrap_or_default().to_owned(),
            browse: Some(BrowseKind::File),
        },
        ParamKind::Legacy { kind, options, .. } => {
            let editor = get_legacy_editor(*kind, options.as_deref(), value);
            // A text parameter of a legacy effect may name a file or a folder
            match editor {
                Editor::Text { value, .. } => Editor::Text {
                    value,
                    browse: get_browse(&param.key),
                },
                other => other,
            }
        }
    }
}

/// A `{r, g, b, a}` value as a colour.
fn read_color(value: &Value, fallback: Rgba) -> Rgba {
    // Without a value there is nothing to do
    // Steps of `read_color`, in order:
    let Some(object) = value.as_object() else {
        // Leave early: nothing more to do here
        return fallback;
    };
    let channel = |key: &str, default: u8| {
        object
            .get(key)
            .and_then(Value::as_f64)
            .map_or(default, |n| n as u8)
    };
    Rgba {
        r: channel("r", fallback.r),
        g: channel("g", fallback.g),
        b: channel("b", fallback.b),
        a: channel("a", fallback.a),
    }
}

/// The options of the selected effect.
fn get_params(session: &EffectsSession) -> (Option<String>, Vec<ParamRow>) {
    // Steps of `get_params`, in order:
    let preset = session.presets.presets.get(session.presets.selected);
    // Without a value there is nothing to do
    let Some(entry) = preset
        .zip(session.selected_effect)
        .and_then(|(p, i)| p.effects.get(i))
    else {
        // Leave early: nothing more to do here
        return (None, Vec::new());
    };
    let definition = effect_catalog().get(&entry.effect_id);
    let name = effect_display_name(entry, definition.map(|d| d.name()));
    // Without a value there is nothing to do
    let Some(definition) = definition else {
        // Leave early: nothing more to do here
        return (Some(name), Vec::new());
    };
    let params = definition.parameters();
    let values: Object = resolve_values(params, Some(&entry.params));
    let rows = params
        .iter()
        .map(|param| ParamRow {
            id: get_id(&["param", &param.key]),
            key: param.key.clone(),
            label: param.label.clone(),
            hint: param.description.clone(),
            editor: get_editor(param, values.get(&param.key).unwrap_or(&Value::Null)),
        })
        .collect();
    (Some(name), rows)
}

/// The gradient panel of the open gradient.
fn get_gradient(session: &EffectsSession, rows: &[ParamRow]) -> Option<GradientView> {
    let (key, selected) = session.gradient.as_ref()?;
    // The parameter must still be on the selected effect
    let row = rows.iter().find(|r| &r.key == key)?;
    let preset = session.presets.presets.get(session.presets.selected)?;
    let entry = preset.effects.get(session.selected_effect?)?;
    let gradient: Gradient = gradient_from_stored(entry.params.get(&row.key));
    let modes = sx_effects::GRADIENT_MODE_NAMES.to_vec();
    Some(GradientView {
        mode: modes.iter().position(|m| *m == gradient.mode.name()),
        modes,
        can_remove: gradient.colors.len() > 2,
        stops: gradient
            .colors
            .iter()
            .enumerate()
            .map(|(i, stop)| StopRow {
                color: get_bytes(stop.color),
                location: stop.location,
                selected: i == *selected,
            })
            .collect(),
    })
}

/// The packager dialog.
fn get_packager(session: &EffectsSession) -> Option<PackagerView> {
    let form = session.packager.as_ref()?;
    Some(PackagerView {
        assets: form.assets_folder.clone(),
        output: form.output.clone(),
        overwrite: form.overwrite,
        message: form.message.map(|m| {
            (
                get_pack_message_key(m),
                m == PackMessage::Result(crate::service::PackStatus::Created),
            )
        }),
        can_open_folder: !form.effects_folder.is_empty(),
    })
}

/// The name the user gave the selected effect, empty without one.
fn get_effect_name(session: &EffectsSession) -> String {
    session
        .presets
        .presets
        .get(session.presets.selected)
        .zip(session.selected_effect)
        .and_then(|(preset, index)| preset.effects.get(index))
        .and_then(|entry| entry.name.clone())
        .unwrap_or_default()
}

/// The view of a session.
#[must_use]
pub fn build_view(session: &EffectsSession) -> EffectsView {
    // Steps of `build_view`, in order:
    let (options_name, params) = get_params(session);
    let selected = session.presets.selected;
    let selected_preset = session.presets.presets.get(selected);
    let effects = selected_preset
        .map(|p| {
            p.effects
                .iter()
                .enumerate()
                .map(|(i, entry)| EffectRow {
                    id: get_id(&["effect", &i.to_string()]),
                    enabled_id: get_id(&["effect", "enabled", &i.to_string()]),
                    label: effect_display_name(
                        entry,
                        effect_catalog().get(&entry.effect_id).map(|d| d.name()),
                    ),
                    enabled: entry.enabled,
                    selected: session.selected_effect == Some(i),
                })
                .collect()
        })
        .unwrap_or_default();
    let gradient = get_gradient(session, &params);
    EffectsView {
        presets: session
            .presets
            .presets
            .iter()
            .enumerate()
            .map(|(i, p)| PresetRow {
                id: get_id(&["preset", &i.to_string()]),
                label: preset_display_name(p),
            })
            .collect(),
        preset_selected: selected,
        preset_name: session.preset_name().to_owned(),
        effects,
        effect_name: get_effect_name(session),
        groups: get_groups(),
        options_name,
        params,
        gradient,
        has_effect: session.selected_effect.is_some(),
        preview_size: session.preview.image.as_ref().map(|i| (i.width(), i.height())),
        preview_millis: session.preview.millis,
        preview_error: session.preview.error.clone(),
        import_error: session.import_error.clone(),
        tool_mode: session.tool_mode,
        packager: get_packager(session),
        confirm: session.confirm.is_some(),
    }
}

/// The stored value of an edited list: `x, y` text.
#[must_use]
pub fn int_list_value(values: &[i64]) -> Value {
    Value::String(format_int_list(values))
}

/// The stored value of a colour in converter text.
#[must_use]
pub fn color_text_value(color: [u8; 4]) -> Value {
    Value::String(format_stored_color(Rgba {
        r: color[0],
        g: color[1],
        b: color[2],
        a: color[3],
    }))
}

/// The stored value of a number (whole kinds round).
#[must_use]
pub fn number_to_value(value: f64, whole: bool) -> Value {
    // Whole kinds store integers
    number_value(if whole { value.round() } else { value })
}
