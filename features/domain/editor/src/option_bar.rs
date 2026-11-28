//! The tool options bar: which controls show for the tool, how a change reaches the core, and the state of the
//! colour panels. Ported from `$TS packages/ui-dom/src/editor/options/{options-bar,pickers,color-picker}.tsx`.

use crate::colors::{PALETTE, parse_hex};
use crate::cursor_glyphs::ALL_CURSOR_TYPES;
use sx_annotations::{ArrowStyle, BorderStyle, CursorType, StepType, TextHorizontalAlignment};
use sx_editor_core::{
    CORNER_RADIUS_CHOICES, EditorCore, FONT_SIZE_CHOICES, START_NUMBER_CHOICES, ShadowPatch, StylePatch,
    ToolOption, WIDTH_CHOICES, option_tool_for, options_for_tool, strength_range,
};

/// How many recent colours the panel remembers.
pub const RECENT_COLORS: usize = 12;

/// A value a control reports.
#[derive(Debug, Clone, PartialEq)]
pub enum OptionValue {
    /// A choice (its canonical name) or a colour.
    Text(String),
    /// A slider or typed number.
    Number(f64),
    /// A toggle.
    Flag(bool),
}

/// One entry of a choice list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The canonical value (`DashDot`, `10`).
    pub value: String,
    /// The text shown.
    pub text: String,
}

/// One control of the bar, with the id the tests and the UI use (`id`, `label`, current value, choices).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)] // the variant docs name the fields
pub enum Control {
    /// A colour swatch that opens the colour panel.
    Color {
        id: &'static str,
        label: &'static str,
        hex: String,
    },
    /// A drop-down list.
    Choice {
        id: &'static str,
        label: &'static str,
        value: String,
        choices: Vec<Choice>,
        /// Only the current choice's icon shows (alignment, border style).
        icon_only: bool,
    },
    /// A switch.
    Toggle {
        id: &'static str,
        label: &'static str,
        pressed: bool,
    },
    /// A slider with a typed box.
    Strength {
        id: &'static str,
        label: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
}

impl Control {
    /// The id (`opt-thickness`).
    #[must_use]
    pub const fn id(&self) -> &'static str {
        match self {
            Self::Color { id, .. }
            | Self::Choice { id, .. }
            | Self::Toggle { id, .. }
            | Self::Strength { id, .. } => id,
        }
    }
}

/// The colour panel and popup state of the bar (not part of the document).
#[derive(Debug, Clone, Default)]
pub struct Chrome {
    /// Id of the open colour panel (`opt-border-color`, `shadow-color`).
    pub open_panel: Option<String>,
    /// Recently used colours, newest first.
    pub recent_colors: Vec<String>,
    /// The shadow popup is open.
    pub shadow_popup: bool,
    /// The emoji picker is open.
    pub emoji_picker: bool,
}

impl Chrome {
    /// Remembers a used colour: newest first, no repeats, a bounded list.
    pub fn use_color(&mut self, hex: &str) {
        self.recent_colors.retain(|c| c != hex);
        self.recent_colors.insert(0, hex.to_owned());
        self.recent_colors.truncate(RECENT_COLORS);
    }

    /// Opens the panel `id`, or closes it when it is the open one; opening one closes any other.
    pub fn toggle_panel(&mut self, id: &str) {
        // The open panel clicked again closes
        if self.open_panel.as_deref() == Some(id) {
            self.open_panel = None;
        } else {
            self.open_panel = Some(id.to_owned());
        }
    }
}

/// The names of an enum's variants as the options store them.
fn names<T: std::fmt::Debug>(all: &[T]) -> Vec<Choice> {
    all.iter()
        .map(|v| {
            let name = format!("{v:?}");
            Choice {
                text: humanize(&name),
                value: name,
            }
        })
        .collect()
}

/// "DashDot" becomes "Dash Dot": a space before each capital that follows a lower case letter or digit.
#[must_use]
pub fn humanize(name: &str) -> String {
    let mut out = String::new();
    let mut previous = ' ';
    // Walk the characters and split the camel case words
    for ch in name.chars() {
        // A capital after a lower case letter or digit starts a new word
        if ch.is_ascii_uppercase() && (previous.is_ascii_lowercase() || previous.is_ascii_digit()) {
            out.push(' ');
        }
        out.push(ch);
        previous = ch;
    }
    out
}

/// The line preview of a border style: Dot is dotted, every dash variant is dashed, the rest solid.
#[must_use]
pub fn border_line_style(border_style: &str) -> &'static str {
    // Dot is dotted
    if border_style == "Dot" {
        "dotted"
    } else if border_style.starts_with("Dash") {
        "dashed"
    } else {
        "solid"
    }
}

const BORDER_STYLES: [BorderStyle; 5] = [
    BorderStyle::Solid,
    BorderStyle::Dash,
    BorderStyle::Dot,
    BorderStyle::DashDot,
    BorderStyle::DashDotDot,
];
const ARROW_STYLES: [ArrowStyle; 5] = [
    ArrowStyle::Classic,
    ArrowStyle::Modern,
    ArrowStyle::Double,
    ArrowStyle::Basic,
    ArrowStyle::Line,
];
const STEP_TYPES: [StepType; 5] = [
    StepType::Numeric,
    StepType::UppercaseLetter,
    StepType::LowercaseLetter,
    StepType::UppercaseRoman,
    StepType::LowercaseRoman,
];
const ALIGNMENTS: [TextHorizontalAlignment; 3] = [
    TextHorizontalAlignment::Left,
    TextHorizontalAlignment::Center,
    TextHorizontalAlignment::Right,
];

/// The variant of `all` whose name is `name`.
fn by_name<T: std::fmt::Debug + Copy>(all: &[T], name: &str) -> Option<T> {
    all.iter().copied().find(|v| format!("{v:?}") == name)
}

/// A number as the choice text (`10`, not `10.0`).
fn number_text(v: f64) -> String {
    format!("{v}")
}

/// The choices from a list of numbers.
fn number_choices(values: &[f64]) -> Vec<Choice> {
    values
        .iter()
        .map(|v| Choice {
            value: number_text(*v),
            text: number_text(*v),
        })
        .collect()
}

/// The controls the bar shows for the active tool (or the selected annotation's tool), in design order.
#[must_use]
pub fn option_controls(core: &EditorCore, fonts: &[String]) -> Vec<Control> {
    let tool = option_tool_for(core.active_tool(), core.selected_annotation());
    let style = core.style();
    let color = |id, label, hex: &str| Control::Color {
        id,
        label,
        hex: hex.to_owned(),
    };
    let toggle = |id, label, pressed| Control::Toggle { id, label, pressed };
    let choice = |id, label, value: String, choices, icon_only| Control::Choice {
        id,
        label,
        value,
        choices,
        icon_only,
    };
    let (min, max) = strength_range(tool);
    // One control per option of the tool, in the order of the design
    options_for_tool(tool)
        .iter()
        // Each option becomes its control
        .map(|option| match option {
            ToolOption::BorderColor => color("opt-border-color", "Border color", &style.selected_color),
            ToolOption::FillColor => color("opt-fill-color", "Fill color", &style.fill_color),
            ToolOption::TextColor => color("opt-text-color", "Text color", &style.text_color),
            ToolOption::Thickness => choice(
                "opt-thickness",
                "Thickness",
                number_text(style.stroke_width),
                number_choices(&WIDTH_CHOICES),
                false,
            ),
            ToolOption::BorderStyleOption => choice(
                "opt-border-style",
                "Border style",
                format!("{:?}", style.border_style),
                names(&BORDER_STYLES),
                true,
            ),
            ToolOption::CornerRadius => choice(
                "opt-corner-radius",
                "Corner radius",
                number_text(style.corner_radius),
                number_choices(&CORNER_RADIUS_CHOICES),
                false,
            ),
            ToolOption::FontFamily => choice(
                "opt-font-family",
                "Font family",
                style.font_family.clone(),
                fonts
                    .iter()
                    .map(|f| Choice {
                        value: f.clone(),
                        text: f.clone(),
                    })
                    .collect(),
                false,
            ),
            ToolOption::Alignment => choice(
                "opt-alignment",
                "Alignment",
                format!("{:?}", style.text_horizontal_alignment),
                names(&ALIGNMENTS),
                true,
            ),
            ToolOption::ArrowStyleOption => choice(
                "opt-arrow-style",
                "Arrow style",
                format!("{:?}", style.arrow_style),
                names(&ARROW_STYLES),
                false,
            ),
            ToolOption::CursorTypeOption => choice(
                "opt-cursor-type",
                "Cursor type",
                format!("{:?}", style.cursor_type),
                names(&ALL_CURSOR_TYPES),
                false,
            ),
            ToolOption::FontSize => choice(
                "opt-font-size",
                "Font size",
                number_text(style.font_size),
                number_choices(&FONT_SIZE_CHOICES),
                false,
            ),
            ToolOption::Bold => toggle("opt-bold", "Bold", style.text_bold),
            ToolOption::Italic => toggle("opt-italic", "Italic", style.text_italic),
            ToolOption::Underline => toggle("opt-underline", "Underline", style.text_underline),
            ToolOption::StepTypeOption => choice(
                "opt-step-type",
                "Step type",
                format!("{:?}", style.step_type),
                names(&STEP_TYPES),
                false,
            ),
            ToolOption::StartNumber => choice(
                "opt-start-number",
                "Starting number",
                core.number_counter().to_string(),
                START_NUMBER_CHOICES
                    .iter()
                    .map(|n| Choice {
                        value: n.to_string(),
                        text: n.to_string(),
                    })
                    .collect(),
                false,
            ),
            ToolOption::Strength => Control::Strength {
                id: "opt-strength",
                label: "Strength",
                value: style.effect_strength,
                min,
                max,
            },
            ToolOption::BlurAmount => Control::Strength {
                id: "opt-blur-amount",
                label: "Blur amount",
                value: style.spotlight_blur,
                min: 0.0,
                max: 50.0,
            },
            ToolOption::Ellipse => toggle("opt-ellipse", "Ellipse", style.effect_ellipse),
            ToolOption::FreehandArrow => toggle("opt-freehand-arrow", "Arrow head", style.freehand_arrow),
            ToolOption::Tail => toggle("opt-tail", "Tail", style.tail),
            ToolOption::Shadow => toggle(
                "opt-shadow",
                "Toggle shadow\nShadow options (Right click)",
                style.shadow_enabled,
            ),
        })
        .collect()
}

/// Reads a typed amount: a number clamped to the slider range; `None` for text that is not a number.
#[must_use]
pub fn parse_strength_input(text: &str, min: f64, max: f64) -> Option<f64> {
    let value: f64 = text.trim().parse().ok()?;
    // Non-finite numbers are not amounts
    if !value.is_finite() {
        return None;
    }
    Some(value.clamp(min, max))
}

/// A number from a value (a choice's text or a slider's number).
fn number_of(value: &OptionValue) -> Option<f64> {
    match value {
        OptionValue::Number(n) => Some(*n),
        OptionValue::Text(t) => t.trim().parse().ok(),
        OptionValue::Flag(_) => None,
    }
}

/// A colour text from a value; unreadable colours are refused.
fn color_of(value: &OptionValue) -> Option<String> {
    // Only valid colour text passes
    match value {
        OptionValue::Text(t) if t.eq_ignore_ascii_case("transparent") || parse_hex(t).is_some() => {
            Some(t.clone())
        }
        OptionValue::Text(_) | OptionValue::Number(_) | OptionValue::Flag(_) => None,
    }
}

/// Applies a control's value to the core; false when the id or value is unknown.
pub fn apply_option(core: &mut EditorCore, id: &str, value: &OptionValue) -> bool {
    let mut patch = StylePatch::default();
    // Only a flag value counts as a flag
    let flag = match value {
        OptionValue::Flag(f) => Some(*f),
        OptionValue::Text(_) | OptionValue::Number(_) => None,
    };
    // Only a text value counts as text
    let text = match value {
        OptionValue::Text(t) => Some(t.as_str()),
        OptionValue::Number(_) | OptionValue::Flag(_) => None,
    };
    // Each id sets its own field of the style patch
    match id {
        "opt-border-color" => patch.selected_color = color_of(value),
        "opt-fill-color" => patch.fill_color = color_of(value),
        "opt-text-color" => patch.text_color = color_of(value),
        "opt-thickness" => patch.stroke_width = number_of(value),
        "opt-corner-radius" => patch.corner_radius = number_of(value),
        "opt-font-size" => patch.font_size = number_of(value),
        "opt-font-family" => patch.font_family = text.map(str::to_owned),
        "opt-border-style" => patch.border_style = text.and_then(|t| by_name(&BORDER_STYLES, t)),
        "opt-arrow-style" => patch.arrow_style = text.and_then(|t| by_name(&ARROW_STYLES, t)),
        "opt-cursor-type" => {
            patch.cursor_type = text.and_then(|t| by_name::<CursorType>(&ALL_CURSOR_TYPES, t))
        }
        "opt-alignment" => patch.text_horizontal_alignment = text.and_then(|t| by_name(&ALIGNMENTS, t)),
        "opt-step-type" => patch.step_type = text.and_then(|t| by_name(&STEP_TYPES, t)),
        "opt-bold" => patch.text_bold = flag,
        "opt-italic" => patch.text_italic = flag,
        "opt-underline" => patch.text_underline = flag,
        "opt-tail" => patch.tail = flag,
        "opt-freehand-arrow" => patch.freehand_arrow = flag,
        "opt-shadow" => patch.shadow_enabled = flag,
        "opt-ellipse" => patch.effect_ellipse = flag,
        "opt-strength" => patch.effect_strength = number_of(value),
        "opt-blur-amount" => patch.spotlight_blur = number_of(value),
        // The start number is the counter, not part of the style
        "opt-start-number" => {
            // A number between 1 and 10 sets the counter
            return number_of(value).is_some_and(|n| {
                core.set_step_start_number(n as i32);
                true
            });
        }
        // Unknown ids change nothing
        _ => return false,
    }
    // A patch with no field set means the value did not fit the control
    if patch == StylePatch::default() {
        return false;
    }
    core.change_style(&patch);
    true
}

/// Applies a shadow popup control; numbers are clamped to the popup's ranges. False when the id or value is unknown.
pub fn apply_shadow(core: &mut EditorCore, id: &str, value: &OptionValue) -> bool {
    let mut patch = ShadowPatch::default();
    // Each popup control sets one field; ranges as in the popup
    match id {
        "shadow-color" => patch.color = color_of(value),
        "shadow-blur" => patch.blur_radius = number_of(value).map(|n| n.clamp(0.0, 200.0)),
        "shadow-opacity" => patch.opacity = number_of(value).map(|n| n.clamp(0.0, 1.0)),
        "shadow-offset-x" => patch.offset_x = number_of(value).map(|n| n.clamp(-200.0, 200.0)),
        "shadow-offset-y" => patch.offset_y = number_of(value).map(|n| n.clamp(-200.0, 200.0)),
        // Unknown ids change nothing
        _ => return false,
    }
    // A patch with no field set means the value did not fit the control
    if patch == ShadowPatch::default() {
        return false;
    }
    core.change_shadow(&patch);
    true
}

/// The palette swatch hexes, for the panel.
#[must_use]
pub const fn palette() -> &'static [&'static str; 24] {
    &PALETTE
}
