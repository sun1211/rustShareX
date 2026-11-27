//! Which options the tool options bar shows for a tool, how the style is saved back into the options and how a style change reaches
//! the selected annotation.
//!
//! Original: `MainViewModel.ToolOptions` (the `ShowX` flags, `SaveOptionsForTool`, the `On...Changed` handlers). Ported from:
//! `$TS packages/core/src/features/editor/tool-options.ts`.

use crate::options::ImageEditorOptions;
use crate::style::{EditorStyle, max_effect_strength};
use crate::tools::{EditorTool, tool_of_annotation};
use sx_annotations::{
    Annotation, AnnotationType, ArrowStyle, BorderStyle, CursorType, Kind, StepType, TextHorizontalAlignment,
};

/// One control of the options bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ToolOption {
    BorderColor,
    FillColor,
    TextColor,
    Thickness,
    BorderStyleOption,
    CornerRadius,
    FontFamily,
    Alignment,
    ArrowStyleOption,
    CursorTypeOption,
    FontSize,
    Bold,
    Italic,
    Underline,
    StepTypeOption,
    StartNumber,
    Strength,
    BlurAmount,
    Ellipse,
    Tail,
    FreehandArrow,
    Shadow,
}

/// The options bar content per tool, in the order of the design (S-ED-01 "Tool options bar").
#[must_use]
pub fn options_for_tool(tool: EditorTool) -> &'static [ToolOption] {
    use ToolOption::{
        Alignment, ArrowStyleOption, BlurAmount, Bold, BorderColor, BorderStyleOption, CornerRadius,
        CursorTypeOption, Ellipse, FillColor, FontFamily, FontSize, FreehandArrow, Italic, Shadow,
        StartNumber, StepTypeOption, Strength, Tail, TextColor, Thickness, Underline,
    };
    // Tools without options (Select, Crop, CutOut, Smart Eraser, Image, Emoji) get none: the original's ShowX flags are false
    match tool {
        EditorTool::Rectangle => &[
            BorderColor,
            FillColor,
            Thickness,
            BorderStyleOption,
            CornerRadius,
            Shadow,
        ],
        EditorTool::Ellipse => &[BorderColor, FillColor, Thickness, BorderStyleOption, Shadow],
        EditorTool::Line => &[BorderColor, Thickness, BorderStyleOption, Shadow],
        EditorTool::Arrow => &[BorderColor, Thickness, ArrowStyleOption, Shadow],
        EditorTool::Freehand => &[BorderColor, Thickness, BorderStyleOption, FreehandArrow, Shadow],
        EditorTool::Text => &[
            TextColor,
            BorderColor,
            FillColor,
            Thickness,
            FontFamily,
            FontSize,
            Alignment,
            Bold,
            Italic,
            Underline,
            Shadow,
        ],
        EditorTool::SpeechBalloon => &[
            BorderColor,
            FillColor,
            TextColor,
            Thickness,
            CornerRadius,
            FontFamily,
            FontSize,
            Alignment,
            Bold,
            Italic,
            Underline,
            Tail,
            Shadow,
        ],
        EditorTool::Step => &[
            BorderColor,
            FillColor,
            TextColor,
            Thickness,
            FontSize,
            Bold,
            StepTypeOption,
            StartNumber,
            Tail,
            Shadow,
        ],
        EditorTool::Cursor => &[CursorTypeOption],
        EditorTool::Highlight => &[FillColor, Shadow],
        EditorTool::Blur | EditorTool::Pixelate => &[Strength],
        EditorTool::Magnify => &[Strength, Ellipse],
        EditorTool::Spotlight => &[Strength, BlurAmount, Ellipse],
        EditorTool::Select
        | EditorTool::Image
        | EditorTool::Emoji
        | EditorTool::SmartEraser
        | EditorTool::Crop
        | EditorTool::CutOut => &[],
    }
}

/// With the Select tool the selected annotation decides which options show.
#[must_use]
pub fn option_tool_for(tool: EditorTool, selected: Option<&Annotation>) -> EditorTool {
    match (tool, selected) {
        (EditorTool::Select, Some(a)) => tool_of_annotation(annotation_type_of(a)),
        _ => tool,
    }
}

/// The annotation type of an annotation's kind.
#[must_use]
pub const fn annotation_type_of(a: &Annotation) -> AnnotationType {
    match a.kind {
        Kind::Rectangle { .. } => AnnotationType::Rectangle,
        Kind::Ellipse { .. } => AnnotationType::Ellipse,
        Kind::Line { .. } => AnnotationType::Line,
        Kind::Arrow { .. } => AnnotationType::Arrow,
        Kind::Freehand { .. } => AnnotationType::Freehand,
        Kind::Crop {} => AnnotationType::Crop,
        Kind::CutOut { .. } => AnnotationType::CutOut,
        Kind::Image { .. } => AnnotationType::Image,
        Kind::Cursor { .. } => AnnotationType::Cursor,
        Kind::Emoji { .. } => AnnotationType::Emoji,
        Kind::SmartEraser { .. } => AnnotationType::SmartEraser,
        Kind::Text { .. } => AnnotationType::Text,
        Kind::Number { .. } => AnnotationType::Number,
        Kind::SpeechBalloon { .. } => AnnotationType::SpeechBalloon,
        Kind::Blur(_) => AnnotationType::Blur,
        Kind::Pixelate(_) => AnnotationType::Pixelate,
        Kind::Highlight(_) => AnnotationType::Highlight,
        Kind::Magnify(_) => AnnotationType::Magnify,
        Kind::Spotlight { .. } => AnnotationType::Spotlight,
    }
}

/// Picker choices: stroke widths.
pub const WIDTH_CHOICES: [f64; 12] = [2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0];
/// Picker choices: corner radii.
pub const CORNER_RADIUS_CHOICES: [f64; 10] = [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 15.0, 20.0, 25.0, 30.0];
/// Picker choices: font sizes.
pub const FONT_SIZE_CHOICES: [f64; 12] = [
    10.0, 13.0, 16.0, 20.0, 24.0, 30.0, 48.0, 72.0, 96.0, 144.0, 216.0, 288.0,
];
/// Picker choices: start numbers.
pub const START_NUMBER_CHOICES: [i32; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/// The strength slider's range for a tool (`1..=max`).
#[must_use]
pub fn strength_range(tool: EditorTool) -> (f64, f64) {
    (1.0, max_effect_strength(tool))
}

/// Original: `SaveOptionsForTool`: the style's values are written to the keys of the tool's group (the inverse of loading).
#[must_use]
pub fn save_style_for_tool(
    options: &ImageEditorOptions,
    tool: EditorTool,
    s: &EditorStyle,
) -> ImageEditorOptions {
    let mut o = options.clone();
    // Each tool group writes its own keys
    match tool {
        // Shape tools share one group of border/fill/corner keys
        EditorTool::Rectangle | EditorTool::Ellipse | EditorTool::Line | EditorTool::Freehand => {
            o.border_color_hex.clone_from(&s.selected_color);
            o.fill_color_hex.clone_from(&s.fill_color);
            o.thickness = s.stroke_width;
            o.corner_radius = s.corner_radius;
            o.shadow = s.shadow_enabled;
            o.border_style = s.border_style;
        }
        // Arrows reuse the shape colours but add the arrow style (no corner radius)
        EditorTool::Arrow => {
            o.border_color_hex.clone_from(&s.selected_color);
            o.fill_color_hex.clone_from(&s.fill_color);
            o.thickness = s.stroke_width;
            o.shadow = s.shadow_enabled;
            o.arrow_style = s.arrow_style;
        }
        EditorTool::Cursor => o.cursor_type = s.cursor_type,
        // Text has its own colour and font keys
        EditorTool::Text => {
            o.text_border_color_hex.clone_from(&s.selected_color);
            o.text_text_color_hex.clone_from(&s.text_color);
            o.text_fill_color_hex.clone_from(&s.fill_color);
            o.text_thickness = s.stroke_width;
            o.shadow = s.shadow_enabled;
            o.text_font_size = s.font_size;
            o.text_font_family.clone_from(&s.font_family);
            o.text_horizontal_alignment = s.text_horizontal_alignment;
            o.text_bold = s.text_bold;
            o.text_italic = s.text_italic;
            o.text_underline = s.text_underline;
        }
        // Balloons keep their own colour/font keys plus the tail flag
        EditorTool::SpeechBalloon => {
            o.speech_balloon_border_color_hex.clone_from(&s.selected_color);
            o.speech_balloon_fill_color_hex.clone_from(&s.fill_color);
            o.speech_balloon_text_color_hex.clone_from(&s.text_color);
            o.speech_balloon_thickness = s.stroke_width;
            o.corner_radius = s.corner_radius;
            o.shadow = s.shadow_enabled;
            o.speech_balloon_tail = s.tail;
            o.speech_balloon_font_size = s.font_size;
            o.speech_balloon_font_family.clone_from(&s.font_family);
            o.speech_balloon_text_horizontal_alignment = s.text_horizontal_alignment;
            o.speech_balloon_text_bold = s.text_bold;
            o.speech_balloon_text_italic = s.text_italic;
            o.speech_balloon_text_underline = s.text_underline;
        }
        // Step numbers keep their own keys, including the counter type
        EditorTool::Step => {
            o.step_border_color_hex.clone_from(&s.selected_color);
            o.step_fill_color_hex.clone_from(&s.fill_color);
            o.step_text_color_hex.clone_from(&s.text_color);
            o.step_thickness = s.stroke_width;
            o.shadow = s.shadow_enabled;
            o.step_tail = s.tail;
            o.step_font_size = s.font_size;
            o.step_type = s.step_type;
            o.step_text_bold = s.text_bold;
        }
        EditorTool::Highlight => {
            o.shadow = s.shadow_enabled;
            o.highlight_fill_color_hex.clone_from(&s.fill_color);
        }
        EditorTool::Blur => o.blur_strength = s.effect_strength,
        EditorTool::Pixelate => o.pixelate_strength = s.effect_strength,
        EditorTool::Magnify => {
            o.magnifier_strength = s.effect_strength;
            o.magnifier_ellipse = s.effect_ellipse;
        }
        EditorTool::Spotlight => {
            o.spotlight_strength = s.effect_strength;
            o.spotlight_blur = s.spotlight_blur;
            o.spotlight_ellipse = s.effect_ellipse;
        }
        // These tools have no saved style
        EditorTool::Select
        | EditorTool::Image
        | EditorTool::Emoji
        | EditorTool::SmartEraser
        | EditorTool::Crop
        | EditorTool::CutOut => {}
    }
    o
}

/// A change of the style: only the set fields apply.
#[derive(Debug, Clone, Default, PartialEq)]
#[allow(missing_docs)]
pub struct StylePatch {
    pub selected_color: Option<String>,
    pub stroke_width: Option<f64>,
    pub corner_radius: Option<f64>,
    pub fill_color: Option<String>,
    pub text_color: Option<String>,
    pub font_size: Option<f64>,
    pub font_family: Option<String>,
    pub text_bold: Option<bool>,
    pub text_italic: Option<bool>,
    pub text_underline: Option<bool>,
    pub text_horizontal_alignment: Option<TextHorizontalAlignment>,
    pub border_style: Option<BorderStyle>,
    pub arrow_style: Option<ArrowStyle>,
    pub cursor_type: Option<CursorType>,
    pub step_type: Option<StepType>,
    pub tail: Option<bool>,
    pub freehand_arrow: Option<bool>,
    pub shadow_enabled: Option<bool>,
    pub effect_strength: Option<f64>,
    pub effect_ellipse: Option<bool>,
    pub spotlight_blur: Option<f64>,
}

impl StylePatch {
    /// Writes the set fields into `style`.
    pub fn apply_to(&self, style: &mut EditorStyle) {
        // Each set field replaces the style's value
        // Only overwrite the stroke colour when the patch carries one
        if let Some(v) = &self.selected_color {
            style.selected_color.clone_from(v);
        }
        // Keep the current stroke width unless the patch sets one
        if let Some(v) = self.stroke_width {
            style.stroke_width = v;
        }
        // Corner radius changes only when set
        if let Some(v) = self.corner_radius {
            style.corner_radius = v;
        }
        // Fill colour changes only when set
        if let Some(v) = &self.fill_color {
            style.fill_color.clone_from(v);
        }
        // Text colour changes only when set
        if let Some(v) = &self.text_color {
            style.text_color.clone_from(v);
        }
        // Font size changes only when set
        if let Some(v) = self.font_size {
            style.font_size = v;
        }
        // Font family changes only when set
        if let Some(v) = &self.font_family {
            style.font_family.clone_from(v);
        }
        // Bold flag changes only when set (false is a real value)
        if let Some(v) = self.text_bold {
            style.text_bold = v;
        }
        // Italic flag changes only when set
        if let Some(v) = self.text_italic {
            style.text_italic = v;
        }
        // Underline flag changes only when set
        if let Some(v) = self.text_underline {
            style.text_underline = v;
        }
        // Text alignment changes only when set
        if let Some(v) = self.text_horizontal_alignment {
            style.text_horizontal_alignment = v;
        }
        // Border style changes only when set
        if let Some(v) = self.border_style {
            style.border_style = v;
        }
        // Arrow style changes only when set
        if let Some(v) = self.arrow_style {
            style.arrow_style = v;
        }
        // Cursor type changes only when set
        if let Some(v) = self.cursor_type {
            style.cursor_type = v;
        }
        // Step counter type changes only when set
        if let Some(v) = self.step_type {
            style.step_type = v;
        }
        // Tail flag changes only when set
        if let Some(v) = self.tail {
            style.tail = v;
        }
        // Freehand arrow-head flag changes only when set
        if let Some(v) = self.freehand_arrow {
            style.freehand_arrow = v;
        }
        // Shadow flag changes only when set
        if let Some(v) = self.shadow_enabled {
            style.shadow_enabled = v;
        }
        // Effect strength changes only when set
        if let Some(v) = self.effect_strength {
            style.effect_strength = v;
        }
        // Ellipse-shape flag changes only when set
        if let Some(v) = self.effect_ellipse {
            style.effect_ellipse = v;
        }
        // Spotlight blur changes only when set
        if let Some(v) = self.spotlight_blur {
            style.spotlight_blur = v;
        }
    }
}

/// Applies the text-like fields of a patch (`Text`, `SpeechBalloon`, `Number` carry different subsets).
fn apply_text_fields(kind: &mut Kind, patch: &StylePatch) {
    // Text and balloon share the full field set, numbers a subset
    match kind {
        Kind::Text {
            text_color,
            font_size,
            font_family,
            is_bold,
            is_italic,
            is_underline,
            horizontal_alignment,
            ..
        }
        | Kind::SpeechBalloon {
            text_color,
            font_size,
            font_family,
            is_bold,
            is_italic,
            is_underline,
            horizontal_alignment,
            ..
        } => {
            // Each text field is replaced only when the patch carries it
            if let Some(v) = &patch.text_color {
                text_color.clone_from(v);
            }
            // Font size
            if let Some(v) = patch.font_size {
                *font_size = v;
            }
            // Font family
            if let Some(v) = &patch.font_family {
                font_family.clone_from(v);
            }
            // Bold flag
            if let Some(v) = patch.text_bold {
                *is_bold = v;
            }
            // Italic flag
            if let Some(v) = patch.text_italic {
                *is_italic = v;
            }
            // Underline is a rebuild addition carried by Text and Speech balloon only
            if let Some(v) = patch.text_underline {
                *is_underline = v;
            }
            // Horizontal alignment
            if let Some(v) = patch.text_horizontal_alignment {
                *horizontal_alignment = v;
            }
        }
        // Step numbers have colour, size and weight only
        Kind::Number {
            text_color,
            font_size,
            is_bold,
            ..
        } => {
            // Colour of the number
            if let Some(v) = &patch.text_color {
                text_color.clone_from(v);
            }
            // Size of the number
            if let Some(v) = patch.font_size {
                *font_size = v;
            }
            // Weight of the number
            if let Some(v) = patch.text_bold {
                *is_bold = v;
            }
        }
        // Other kinds carry no text
        _ => {}
    }
}

/// Whether a style value applies to this annotation type, and where it goes: the annotation with the patch applied.
#[must_use]
pub fn apply_style_to_annotation(a: &Annotation, patch: &StylePatch) -> Annotation {
    let mut next = a.clone();
    let is_highlight = matches!(a.kind, Kind::Highlight(_));
    // Stroke colour: every annotation except the highlight (whose colour is its fill)
    if let (Some(v), false) = (&patch.selected_color, is_highlight) {
        next.stroke_color.clone_from(v);
    }
    // Fill colour applies to every annotation kind
    if let Some(v) = &patch.fill_color {
        next.fill_color.clone_from(v);
    }
    // Stroke width applies to every annotation kind
    if let Some(v) = patch.stroke_width {
        next.stroke_width = v;
    }
    // Shadow applies to every annotation kind
    if let Some(v) = patch.shadow_enabled {
        next.shadow_enabled = v;
    }
    apply_text_fields(&mut next.kind, patch);
    // Kind-specific fields: each kind takes only the values that fit it
    match &mut next.kind {
        Kind::Rectangle {
            border_style,
            corner_radius,
        }
        | Kind::SmartEraser {
            border_style,
            corner_radius,
            ..
        } => {
            // Rounded corners
            if let Some(v) = patch.corner_radius {
                *corner_radius = v;
            }
            // Border dash style
            if let Some(v) = patch.border_style {
                *border_style = v;
            }
        }
        Kind::Ellipse { border_style } | Kind::Line { border_style, .. } => {
            // These shapes have a border style but no corners
            if let Some(v) = patch.border_style {
                *border_style = v;
            }
        }
        Kind::Freehand {
            border_style,
            arrow_head,
            ..
        } => {
            // Border dash style of the stroke
            if let Some(v) = patch.border_style {
                *border_style = v;
            }
            // Rebuild addition: the arrow head of a freehand stroke
            if let Some(v) = patch.freehand_arrow {
                *arrow_head = v;
            }
        }
        Kind::Arrow { style, .. } => {
            // Arrow head style
            if let Some(v) = patch.arrow_style {
                *style = v;
            }
        }
        Kind::Cursor { cursor_type, .. } => {
            // Which cursor image is drawn
            if let Some(v) = patch.cursor_type {
                *cursor_type = v;
            }
        }
        Kind::Number {
            step_type,
            tail_enabled,
            ..
        } => {
            // Counter type (digits, letters, ...)
            if let Some(v) = patch.step_type {
                *step_type = v;
            }
            // Pointer tail on or off
            if let Some(v) = patch.tail {
                *tail_enabled = v;
            }
        }
        Kind::SpeechBalloon {
            tail_enabled,
            corner_radius,
            ..
        } => {
            // Pointer tail on or off
            if let Some(v) = patch.tail {
                *tail_enabled = v;
            }
            // Rounded corners of the bubble
            if let Some(v) = patch.corner_radius {
                *corner_radius = v;
            }
        }
        // Effects with an amount take the strength directly
        Kind::Blur(p) | Kind::Pixelate(p) | Kind::Highlight(p) | Kind::Magnify(p) => {
            // Strength is the effect's amount
            if let Some(v) = patch.effect_strength {
                p.amount = v;
            }
            // Ellipse or rectangular region
            if let Some(v) = patch.effect_ellipse {
                p.is_ellipse = v;
            }
        }
        // Spotlights darken by strength (a share of 255) and may blur
        Kind::Spotlight {
            darken_opacity,
            blur_amount,
            is_ellipse,
            ..
        } => {
            // Convert the slider strength to a 0..255 darkening opacity
            if let Some(v) = patch.effect_strength {
                *darken_opacity = ((v / max_effect_strength(EditorTool::Spotlight)) * 255.0)
                    .clamp(0.0, 255.0)
                    .trunc();
            }
            // Blur of the dimmed area
            if let Some(v) = patch.spotlight_blur {
                *blur_amount = v;
            }
            // Ellipse or rectangular cut-out
            if let Some(v) = patch.effect_ellipse {
                *is_ellipse = v;
            }
        }
        // Other kinds take no style values
        _ => {}
    }
    next
}
