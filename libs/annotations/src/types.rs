//! Annotation models of the image editor.
//!
//! Original: `ShareX.ImageEditor/Core/Annotations/**`. Ported from: `$TS packages/core/src/features/editor/annotations/types.ts`.
//! Plain serializable data; behaviour lives in the sibling modules. Field names on the wire are the original property names
//! and the discriminator is `$type`; colours stay the original strings (`#RRGGBB`, `#AARRGGBB`, `Transparent`).

use serde::{Deserialize, Serialize};
use sx_raster::RgbaImage;

/// A point in image pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Pt {
    /// Horizontal position.
    pub x: f64,
    /// Vertical position.
    pub y: f64,
}

/// A point at `(x, y)`.
pub const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// Original: `SKRect` (left, top, right, bottom).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Bounds {
    /// Left edge.
    pub left: f64,
    /// Top edge.
    pub top: f64,
    /// Right edge.
    pub right: f64,
    /// Bottom edge.
    pub bottom: f64,
}

/// Original: `ArrowStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrowStyle {
    /// Triangle head with a curved back.
    Classic,
    /// One closed outline.
    Modern,
    /// Heads at both ends.
    Double,
    /// Open triangle head.
    Basic,
    /// Open two-stroke head.
    Line,
}

/// Original: `BorderStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BorderStyle {
    /// Continuous.
    Solid,
    /// Long dashes.
    Dash,
    /// Dots.
    Dot,
    /// Dash, dot.
    DashDot,
    /// Dash, dot, dot.
    DashDotDot,
}

/// Original: `StepType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepType {
    /// 1, 2, 3.
    Numeric,
    /// A, B, C.
    UppercaseLetter,
    /// a, b, c.
    LowercaseLetter,
    /// I, II, III.
    UppercaseRoman,
    /// i, ii, iii.
    LowercaseRoman,
}

/// Original: `TextHorizontalAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextHorizontalAlignment {
    /// Left aligned.
    Left,
    /// Centred.
    Center,
    /// Right aligned.
    Right,
}

/// Original: `SmartEraserFillMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmartEraserFillMode {
    /// One flat colour.
    SolidColor,
    /// The left/right edge column stretched across.
    StretchHorizontally,
    /// The top/bottom edge row stretched down.
    StretchVertically,
}

/// Original: `CursorType` (the Windows cursor names).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum CursorType {
    AppStarting,
    Arrow,
    Cross,
    Default,
    Hand,
    Help,
    HSplit,
    IBeam,
    No,
    NoMove2D,
    NoMoveHoriz,
    NoMoveVert,
    PanEast,
    PanNE,
    PanNorth,
    PanNW,
    PanSE,
    PanSouth,
    PanSW,
    PanWest,
    SizeAll,
    SizeNESW,
    SizeNS,
    SizeNWSE,
    SizeWE,
    UpArrow,
    VSplit,
    WaitCursor,
}

/// Original: `AnnotationCategory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationCategory {
    /// Shapes and pictures.
    Shapes,
    /// Blur, pixelate, highlight, magnify, spotlight.
    Effects,
    /// Text, step number, speech balloon.
    Text,
}

/// The `$type` discriminators of `Annotation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum AnnotationType {
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Freehand,
    Crop,
    CutOut,
    Image,
    Cursor,
    Emoji,
    SmartEraser,
    Text,
    Number,
    SpeechBalloon,
    Blur,
    Pixelate,
    Highlight,
    Magnify,
    Spotlight,
}

/// All 19 discriminators in the original order.
pub const ALL_TYPES: [AnnotationType; 19] = [
    AnnotationType::Rectangle,
    AnnotationType::Ellipse,
    AnnotationType::Line,
    AnnotationType::Arrow,
    AnnotationType::Freehand,
    AnnotationType::Crop,
    AnnotationType::CutOut,
    AnnotationType::Image,
    AnnotationType::Cursor,
    AnnotationType::Emoji,
    AnnotationType::SmartEraser,
    AnnotationType::Text,
    AnnotationType::Number,
    AnnotationType::SpeechBalloon,
    AnnotationType::Blur,
    AnnotationType::Pixelate,
    AnnotationType::Highlight,
    AnnotationType::Magnify,
    AnnotationType::Spotlight,
];

/// Members shared by the four effect annotations (`BaseEffectAnnotation`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct EffectParams {
    /// Blur sigma, pixel size or zoom, by type.
    pub amount: f64,
    /// Follows a freehand path instead of a box.
    pub is_freehand: bool,
    /// Elliptical area.
    pub is_ellipse: bool,
}

/// Pixels of image-like annotations (the original holds an `SKBitmap`); never serialized.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pixels(pub Option<RgbaImage>);

/// Size of the picture a spotlight was made for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct CanvasSize {
    /// Width in pixels.
    pub width: f64,
    /// Height in pixels.
    pub height: f64,
}

/// The type-specific members of an annotation; the serde tag is the original `$type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "$type", rename_all_fields = "PascalCase")]
pub enum Kind {
    /// Rectangle.
    Rectangle {
        /// Border dash style.
        border_style: BorderStyle,
        /// Corner radius in pixels.
        corner_radius: f64,
    },
    /// Ellipse.
    Ellipse {
        /// Border dash style.
        border_style: BorderStyle,
    },
    /// Line, optionally curved.
    Line {
        /// Border dash style.
        border_style: BorderStyle,
        /// The point the curve passes through.
        curve_point: Pt,
        /// Whether the curve point was dragged.
        curve_point_activated: bool,
    },
    /// Arrow, optionally curved.
    Arrow {
        /// Head style.
        style: ArrowStyle,
        /// The point the curve passes through.
        curve_point: Pt,
        /// Whether the curve point was dragged.
        curve_point_activated: bool,
    },
    /// Freehand stroke.
    Freehand {
        /// The path.
        points: Vec<Pt>,
        /// Border dash style.
        border_style: BorderStyle,
        /// Smoothing tolerance.
        smoothing_tolerance: f64,
        /// Rebuild addition: an arrow head at the end of the stroke.
        #[serde(default)]
        arrow_head: bool,
    },
    /// Crop rectangle.
    Crop {},
    /// Cut-out strip.
    CutOut {
        /// Removes columns when true, rows otherwise.
        is_vertical: bool,
    },
    /// Inserted picture.
    Image {
        /// Source path.
        image_path: String,
        /// Pixels (not serialized).
        #[serde(skip)]
        image: Pixels,
    },
    /// Inserted mouse cursor.
    Cursor {
        /// Source path.
        image_path: String,
        /// Which cursor.
        cursor_type: CursorType,
        /// Pixels (not serialized).
        #[serde(skip)]
        image: Pixels,
    },
    /// Inserted emoji.
    Emoji {
        /// Source path.
        image_path: String,
        /// The emoji code points.
        unicode_sequence: String,
        /// Human name.
        display_name: String,
        /// Pixels (not serialized).
        #[serde(skip)]
        image: Pixels,
    },
    /// Smart eraser.
    SmartEraser {
        /// Border dash style.
        border_style: BorderStyle,
        /// Corner radius in pixels.
        corner_radius: f64,
        /// How the area is filled.
        fill_mode: SmartEraserFillMode,
        /// Packed ARGB pixels of the edge to stretch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edge_pixels: Option<Vec<u32>>,
    },
    /// Text box.
    Text {
        /// The text.
        text: String,
        /// Text colour.
        text_color: String,
        /// Font size in pixels.
        font_size: f64,
        /// Font family.
        font_family: String,
        /// Bold.
        is_bold: bool,
        /// Italic.
        is_italic: bool,
        /// Rebuild addition: underline.
        #[serde(default)]
        is_underline: bool,
        /// Horizontal alignment.
        horizontal_alignment: TextHorizontalAlignment,
    },
    /// Step number.
    Number {
        /// The value.
        number: i32,
        /// How the value is written.
        step_type: StepType,
        /// Font size in pixels.
        font_size: f64,
        /// Text colour.
        text_color: String,
        /// Bold.
        is_bold: bool,
        /// Tail tip.
        tail_point: Pt,
        /// Whether the tail was placed.
        tail_point_initialized: bool,
        /// Tail on or off.
        tail_enabled: bool,
    },
    /// Speech balloon.
    SpeechBalloon {
        /// Tail tip.
        tail_point: Pt,
        /// Whether the tail was placed.
        tail_point_initialized: bool,
        /// Tail on or off.
        tail_enabled: bool,
        /// The text.
        text: String,
        /// Font size in pixels.
        font_size: f64,
        /// Font family.
        font_family: String,
        /// Text colour.
        text_color: String,
        /// Bold.
        is_bold: bool,
        /// Italic.
        is_italic: bool,
        /// Rebuild addition: underline.
        #[serde(default)]
        is_underline: bool,
        /// Horizontal alignment.
        horizontal_alignment: TextHorizontalAlignment,
        /// Corner radius in pixels.
        corner_radius: f64,
    },
    /// Blur effect.
    Blur(EffectParams),
    /// Pixelate effect.
    Pixelate(EffectParams),
    /// Highlight effect.
    Highlight(EffectParams),
    /// Magnify effect.
    Magnify(EffectParams),
    /// Spotlight.
    Spotlight {
        /// 0..255 alpha of the dark layer.
        darken_opacity: f64,
        /// Blur of the dark layer.
        blur_amount: f64,
        /// Elliptical hole.
        is_ellipse: bool,
        /// Size of the picture.
        canvas_size: CanvasSize,
    },
}

/// One annotation: the base members of `Annotation` plus its [`Kind`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Annotation {
    /// Unique id; clones keep it.
    pub id: String,
    /// Stroke / border colour.
    pub stroke_color: String,
    /// Stroke width in pixels.
    pub stroke_width: f64,
    /// Fill colour.
    pub fill_color: String,
    /// Drop shadow on or off.
    pub shadow_enabled: bool,
    /// Shadow colour.
    pub shadow_color: String,
    /// Shadow blur radius.
    pub shadow_blur_radius: f64,
    /// Shadow opacity 0..1.
    pub shadow_opacity: f64,
    /// Shadow horizontal offset.
    pub shadow_offset_x: f64,
    /// Shadow vertical offset.
    pub shadow_offset_y: f64,
    /// Top-left for boxes, start for lines and arrows.
    pub start_point: Pt,
    /// Opposite corner or end.
    pub end_point: Pt,
    /// Draw order.
    pub z_index: i32,
    /// Clockwise degrees.
    pub rotation_angle: f64,
    /// Type-specific members.
    #[serde(flatten)]
    pub kind: Kind,
}

impl Kind {
    /// The discriminator of this kind.
    pub fn annotation_type(&self) -> AnnotationType {
        // One arm per variant, so a new variant cannot be forgotten
        match self {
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
}

impl Annotation {
    /// The discriminator of this annotation.
    pub fn annotation_type(&self) -> AnnotationType {
        self.kind.annotation_type()
    }

    /// Original: `Annotation.Category`.
    pub fn category(&self) -> AnnotationCategory {
        // Text-like, effect and shape types are grouped like the original's Category property
        match self.annotation_type() {
            AnnotationType::Text | AnnotationType::Number | AnnotationType::SpeechBalloon => {
                AnnotationCategory::Text
            }
            AnnotationType::Blur
            | AnnotationType::Pixelate
            | AnnotationType::Highlight
            | AnnotationType::Magnify
            | AnnotationType::Spotlight => AnnotationCategory::Effects,
            AnnotationType::Rectangle
            | AnnotationType::Ellipse
            | AnnotationType::Line
            | AnnotationType::Arrow
            | AnnotationType::Freehand
            | AnnotationType::Crop
            | AnnotationType::CutOut
            | AnnotationType::Image
            | AnnotationType::Cursor
            | AnnotationType::Emoji
            | AnnotationType::SmartEraser => AnnotationCategory::Shapes,
        }
    }

    /// The effect members of Blur, Pixelate, Highlight and Magnify.
    pub fn effect(&self) -> Option<&EffectParams> {
        // Only the four effect kinds carry them
        if let Kind::Blur(e) | Kind::Pixelate(e) | Kind::Highlight(e) | Kind::Magnify(e) = &self.kind {
            Some(e)
        } else {
            None
        }
    }

    /// The pixels of an Image, Cursor or Emoji annotation.
    pub fn pixels(&self) -> Option<&RgbaImage> {
        // Only the picture kinds carry pixels
        if let Kind::Image { image, .. } | Kind::Cursor { image, .. } | Kind::Emoji { image, .. } = &self.kind
        {
            image.0.as_ref()
        } else {
            None
        }
    }
}

/// Measures text for the geometry that depends on it (the step number radius).
pub trait TextMeasurer {
    /// Width, ascent (positive up from the baseline) and descent of `text` at `size` with the default typeface.
    fn measure(&self, text: &str, size: f64, bold: bool) -> TextExtent;
}

/// Result of [`TextMeasurer::measure`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextExtent {
    /// Advance width.
    pub width: f64,
    /// Distance above the baseline.
    pub ascent: f64,
    /// Distance below the baseline.
    pub descent: f64,
}
