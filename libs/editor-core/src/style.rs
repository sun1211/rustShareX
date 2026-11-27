//! The drawing style the editor holds while a tool is active.
//!
//! Original: the `MainViewModel` fields `SelectedColor`, `StrokeWidth`, `FillColor`, `TextColor`, `FontSize` and `LoadOptionsForTool`.
//! Ported from: `$TS packages/core/src/features/editor/style.ts`.

use crate::options::ImageEditorOptions;
use crate::tools::EditorTool;
use sx_annotations::{ArrowStyle, BorderStyle, CursorType, StepType, TextHorizontalAlignment};

/// The style values of the tool options bar.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct EditorStyle {
    pub selected_color: String,
    pub stroke_width: f64,
    pub corner_radius: f64,
    pub fill_color: String,
    pub text_color: String,
    pub font_size: f64,
    pub font_family: String,
    pub text_bold: bool,
    pub text_italic: bool,
    /// Rebuild addition: underlined text (Text and Speech balloon).
    pub text_underline: bool,
    pub text_horizontal_alignment: TextHorizontalAlignment,
    pub border_style: BorderStyle,
    pub arrow_style: ArrowStyle,
    pub cursor_type: CursorType,
    pub step_type: StepType,
    /// `SpeechBalloonTail`: also the tail switch of step numbers.
    pub tail: bool,
    /// Rebuild addition: new freehand strokes end in an arrow head.
    pub freehand_arrow: bool,
    pub shadow_enabled: bool,
    pub effect_strength: f64,
    pub effect_ellipse: bool,
    pub spotlight_blur: f64,
}

impl Default for EditorStyle {
    /// The view model's field initialisers (before any tool loads its options).
    fn default() -> Self {
        Self {
            selected_color: "#EF4444".into(),
            stroke_width: 4.0,
            corner_radius: 4.0,
            fill_color: "#00000000".into(),
            text_color: "#FF000000".into(),
            font_size: 30.0,
            font_family: "Segoe UI".into(),
            text_bold: true,
            text_italic: false,
            text_underline: false,
            text_horizontal_alignment: TextHorizontalAlignment::Center,
            border_style: BorderStyle::Solid,
            arrow_style: ArrowStyle::Classic,
            cursor_type: CursorType::Default,
            step_type: StepType::Numeric,
            tail: true,
            freehand_arrow: false,
            shadow_enabled: false,
            effect_strength: 1.0,
            effect_ellipse: false,
            spotlight_blur: 0.0,
        }
    }
}

/// Original: `GetMaxEffectStrength`.
#[must_use]
pub const fn max_effect_strength(tool: EditorTool) -> f64 {
    // Each effect tool has its own scale; anything else uses 30
    match tool {
        EditorTool::Blur | EditorTool::Pixelate => 200.0,
        EditorTool::Magnify => 10.0,
        EditorTool::Spotlight => 100.0,
        _ => 30.0,
    }
}

/// Original: `MinEffectStrength`; the strength is clamped to `1..=max` of the tool.
#[must_use]
pub fn clamp_effect_strength(tool: EditorTool, value: f64) -> f64 {
    value.max(1.0).min(max_effect_strength(tool))
}

/// Original: `LoadOptionsForTool`: what the style becomes when `tool` is selected; values a tool does not use stay as they were.
#[must_use]
pub fn load_style_for_tool(style: &EditorStyle, tool: EditorTool, o: &ImageEditorOptions) -> EditorStyle {
    let mut s = style.clone();
    // Each tool group reads its own options
    match tool {
        // Shape tools share border, fill, thickness and shadow
        EditorTool::Rectangle | EditorTool::Ellipse | EditorTool::Line | EditorTool::Freehand => {
            s.selected_color.clone_from(&o.border_color_hex);
            s.fill_color.clone_from(&o.fill_color_hex);
            s.stroke_width = o.thickness;
            s.corner_radius = o.corner_radius;
            s.shadow_enabled = o.shadow;
            s.border_style = o.border_style;
            s.font_size = o.text_font_size;
        }
        // Arrows add their head style
        EditorTool::Arrow => {
            s.selected_color.clone_from(&o.border_color_hex);
            s.fill_color.clone_from(&o.fill_color_hex);
            s.stroke_width = o.thickness;
            s.corner_radius = o.corner_radius;
            s.shadow_enabled = o.shadow;
            s.font_size = o.text_font_size;
            s.arrow_style = o.arrow_style;
        }
        EditorTool::Cursor => s.cursor_type = o.cursor_type,
        EditorTool::Text => {
            s.selected_color.clone_from(&o.text_border_color_hex);
            s.text_color.clone_from(&o.text_text_color_hex);
            // Rebuild addition: the background behind the text (transparent = none)
            s.fill_color.clone_from(&o.text_fill_color_hex);
            s.stroke_width = o.text_thickness;
            s.shadow_enabled = o.shadow;
            s.font_size = o.text_font_size;
            s.font_family.clone_from(&o.text_font_family);
            s.text_horizontal_alignment = o.text_horizontal_alignment;
            s.text_bold = o.text_bold;
            s.text_italic = o.text_italic;
            s.text_underline = o.text_underline;
        }
        // Speech balloons have their own colours, font and tail
        EditorTool::SpeechBalloon => {
            s.selected_color.clone_from(&o.speech_balloon_border_color_hex);
            s.fill_color.clone_from(&o.speech_balloon_fill_color_hex);
            s.text_color.clone_from(&o.speech_balloon_text_color_hex);
            s.stroke_width = o.speech_balloon_thickness;
            s.corner_radius = o.corner_radius;
            s.shadow_enabled = o.shadow;
            s.tail = o.speech_balloon_tail;
            s.font_size = o.speech_balloon_font_size;
            s.font_family.clone_from(&o.speech_balloon_font_family);
            s.text_horizontal_alignment = o.speech_balloon_text_horizontal_alignment;
            s.text_bold = o.speech_balloon_text_bold;
            s.text_italic = o.speech_balloon_text_italic;
            s.text_underline = o.speech_balloon_text_underline;
        }
        // Step numbers use their own colours, size and numbering type
        EditorTool::Step => {
            s.selected_color.clone_from(&o.step_border_color_hex);
            s.fill_color.clone_from(&o.step_fill_color_hex);
            s.text_color.clone_from(&o.step_text_color_hex);
            s.stroke_width = o.step_thickness;
            s.shadow_enabled = o.shadow;
            s.tail = o.step_tail;
            s.font_size = o.step_font_size;
            s.step_type = o.step_type;
            s.text_bold = o.step_text_bold;
            s.text_italic = o.text_italic;
        }
        EditorTool::Highlight => s.fill_color.clone_from(&o.highlight_fill_color_hex),
        EditorTool::Blur => s.effect_strength = o.blur_strength,
        EditorTool::Pixelate => s.effect_strength = o.pixelate_strength,
        EditorTool::Magnify => {
            s.effect_strength = o.magnifier_strength;
            s.effect_ellipse = o.magnifier_ellipse;
        }
        EditorTool::Spotlight => {
            s.effect_strength = o.spotlight_strength;
            s.spotlight_blur = o.spotlight_blur;
            s.effect_ellipse = o.spotlight_ellipse;
        }
        // Select, crop, cut out, image, emoji and the smart eraser keep the style
        EditorTool::Select
        | EditorTool::Image
        | EditorTool::Emoji
        | EditorTool::SmartEraser
        | EditorTool::Crop
        | EditorTool::CutOut => {}
    }
    s
}
