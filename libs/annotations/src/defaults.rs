//! Defaults of the annotation types.
//!
//! Original: the constructors of `Annotation` and its subclasses (`Annotation.cs`). Ported from:
//! `$TS packages/core/src/features/editor/annotations/defaults.ts`. Ids are passed in: this crate does not make ids.
//!
//! Deviation from `$TS`: the shadow defaults are the original's (blur 4, opacity 1, offset 3 / 3), not the `$TS` rebuild's
//! subtler 2 / 0.6 / 1 / 1 (plan D18: parity first).

use crate::types::{
    Annotation, AnnotationType, ArrowStyle, BorderStyle, CanvasSize, CursorType, EffectParams, Kind, Pixels,
    SmartEraserFillMode, StepType, TextHorizontalAlignment, pt,
};

/// Default shadow colour.
pub const DEFAULT_SHADOW_COLOR: &str = "#80000000";
/// Default shadow blur radius (original `ShadowBlurRadius`).
pub const DEFAULT_SHADOW_BLUR_RADIUS: f64 = 4.0;
/// Default shadow opacity (original `ShadowOpacity`).
pub const DEFAULT_SHADOW_OPACITY: f64 = 1.0;
/// Default shadow horizontal offset (original `ShadowOffsetX`).
pub const DEFAULT_SHADOW_OFFSET_X: f64 = 3.0;
/// Default shadow vertical offset (original `ShadowOffsetY`).
pub const DEFAULT_SHADOW_OFFSET_Y: f64 = 3.0;

/// Original: the `Annotation` property initializers around a given kind.
fn base(id: &str, kind: Kind) -> Annotation {
    Annotation {
        id: id.to_owned(),
        stroke_color: "#ef4444".to_owned(),
        stroke_width: 4.0,
        fill_color: "#00000000".to_owned(),
        shadow_enabled: false,
        shadow_color: DEFAULT_SHADOW_COLOR.to_owned(),
        shadow_blur_radius: DEFAULT_SHADOW_BLUR_RADIUS,
        shadow_opacity: DEFAULT_SHADOW_OPACITY,
        shadow_offset_x: DEFAULT_SHADOW_OFFSET_X,
        shadow_offset_y: DEFAULT_SHADOW_OFFSET_Y,
        start_point: pt(0.0, 0.0),
        end_point: pt(0.0, 0.0),
        z_index: 0,
        rotation_angle: 0.0,
        kind,
    }
}

/// Rectangle with the original defaults.
pub fn create_rectangle(id: &str) -> Annotation {
    base(
        id,
        Kind::Rectangle {
            border_style: BorderStyle::Solid,
            corner_radius: 0.0,
        },
    )
}

/// Ellipse with the original defaults.
pub fn create_ellipse(id: &str) -> Annotation {
    base(
        id,
        Kind::Ellipse {
            border_style: BorderStyle::Solid,
        },
    )
}

/// Line with the original defaults.
pub fn create_line(id: &str) -> Annotation {
    base(
        id,
        Kind::Line {
            border_style: BorderStyle::Solid,
            curve_point: pt(0.0, 0.0),
            curve_point_activated: false,
        },
    )
}

/// Arrow with the original defaults.
pub fn create_arrow(id: &str) -> Annotation {
    base(
        id,
        Kind::Arrow {
            style: ArrowStyle::Classic,
            curve_point: pt(0.0, 0.0),
            curve_point_activated: false,
        },
    )
}

/// Freehand stroke with the original defaults.
pub fn create_freehand(id: &str) -> Annotation {
    base(
        id,
        Kind::Freehand {
            points: Vec::new(),
            border_style: BorderStyle::Solid,
            smoothing_tolerance: 2.0,
            arrow_head: false,
        },
    )
}

/// Crop rectangle.
pub fn create_crop(id: &str) -> Annotation {
    base(id, Kind::Crop {})
}

/// Cut-out strip.
pub fn create_cut_out(id: &str) -> Annotation {
    base(id, Kind::CutOut { is_vertical: false })
}

/// Original: `ImageAnnotation()`: no border.
pub fn create_image(id: &str) -> Annotation {
    let mut a = base(
        id,
        Kind::Image {
            image_path: String::new(),
            image: Pixels(None),
        },
    );
    a.stroke_width = 0.0;
    a
}

/// Cursor picture: no border.
pub fn create_cursor(id: &str) -> Annotation {
    let mut a = base(
        id,
        Kind::Cursor {
            image_path: String::new(),
            cursor_type: CursorType::Default,
            image: Pixels(None),
        },
    );
    a.stroke_width = 0.0;
    a
}

/// Emoji picture: no border.
pub fn create_emoji(id: &str) -> Annotation {
    let mut a = base(
        id,
        Kind::Emoji {
            image_path: String::new(),
            unicode_sequence: String::new(),
            display_name: String::new(),
            image: Pixels(None),
        },
    );
    a.stroke_width = 0.0;
    a
}

/// Original: `SmartEraserAnnotation()`: a translucent red preview until the canvas sample is available.
pub fn create_smart_eraser(id: &str) -> Annotation {
    // Shared base fields first, then the eraser members
    let mut a = base(
        id,
        Kind::SmartEraser {
            border_style: BorderStyle::Solid,
            corner_radius: 0.0,
            fill_mode: SmartEraserFillMode::SolidColor,
            edge_pixels: None,
        },
    );
    a.stroke_color = "#80FF0000".to_owned();
    a.fill_color = "#80FF0000".to_owned();
    a.stroke_width = 0.0;
    a
}

/// Text box with the original defaults.
pub fn create_text(id: &str) -> Annotation {
    base(
        id,
        Kind::Text {
            text: String::new(),
            text_color: "#FF000000".to_owned(),
            font_size: 48.0,
            font_family: "Segoe UI".to_owned(),
            is_bold: false,
            is_italic: false,
            is_underline: false,
            horizontal_alignment: TextHorizontalAlignment::Center,
        },
    )
}

/// Step number with the original defaults.
pub fn create_number(id: &str) -> Annotation {
    base(
        id,
        Kind::Number {
            number: 1,
            step_type: StepType::Numeric,
            font_size: 24.0,
            text_color: "#FFFFFFFF".to_owned(),
            is_bold: true,
            tail_point: pt(0.0, 0.0),
            tail_point_initialized: false,
            tail_enabled: true,
        },
    )
}

/// Speech balloon with the original defaults.
pub fn create_speech_balloon(id: &str) -> Annotation {
    // Shared base fields first, then the balloon members
    let mut a = base(
        id,
        Kind::SpeechBalloon {
            tail_point: pt(0.0, 0.0),
            tail_point_initialized: false,
            tail_enabled: true,
            text: String::new(),
            font_size: 20.0,
            font_family: "Segoe UI".to_owned(),
            text_color: "#FF000000".to_owned(),
            is_bold: false,
            is_italic: false,
            is_underline: false,
            horizontal_alignment: TextHorizontalAlignment::Center,
            corner_radius: 10.0,
        },
    );
    a.stroke_width = 2.0;
    a.stroke_color = "#FF000000".to_owned();
    a.fill_color = "#FFFFFFFF".to_owned();
    a
}

/// Effect members with a given amount.
fn effect(amount: f64) -> EffectParams {
    EffectParams {
        amount,
        is_freehand: false,
        is_ellipse: false,
    }
}

/// An effect annotation: no stroke, transparent border.
fn effect_base(id: &str, kind: Kind) -> Annotation {
    let mut a = base(id, kind);
    a.stroke_color = "#00000000".to_owned();
    a.stroke_width = 0.0;
    a
}

/// Blur with the original defaults.
pub fn create_blur(id: &str) -> Annotation {
    effect_base(id, Kind::Blur(effect(10.0)))
}

/// Pixelate with the original defaults.
pub fn create_pixelate(id: &str) -> Annotation {
    effect_base(id, Kind::Pixelate(effect(10.0)))
}

/// Highlight with the original defaults (yellow fill, no stroke).
pub fn create_highlight(id: &str) -> Annotation {
    let mut a = effect_base(id, Kind::Highlight(effect(10.0)));
    a.stroke_color = "Transparent".to_owned();
    a.fill_color = "#FFFF00".to_owned();
    a
}

/// Magnify with the original defaults (zoom 2).
pub fn create_magnify(id: &str) -> Annotation {
    effect_base(id, Kind::Magnify(effect(2.0)))
}

/// Spotlight with the original defaults.
pub fn create_spotlight(id: &str) -> Annotation {
    base(
        id,
        Kind::Spotlight {
            darken_opacity: 180.0,
            blur_amount: 0.0,
            is_ellipse: false,
            canvas_size: CanvasSize::default(),
        },
    )
}

/// Creates an annotation of the given type with the original defaults.
pub fn create_annotation(kind: AnnotationType, id: &str) -> Annotation {
    // One constructor per discriminator
    match kind {
        AnnotationType::Rectangle => create_rectangle(id),
        AnnotationType::Ellipse => create_ellipse(id),
        AnnotationType::Line => create_line(id),
        AnnotationType::Arrow => create_arrow(id),
        AnnotationType::Freehand => create_freehand(id),
        AnnotationType::Crop => create_crop(id),
        AnnotationType::CutOut => create_cut_out(id),
        AnnotationType::Image => create_image(id),
        AnnotationType::Cursor => create_cursor(id),
        AnnotationType::Emoji => create_emoji(id),
        AnnotationType::SmartEraser => create_smart_eraser(id),
        AnnotationType::Text => create_text(id),
        AnnotationType::Number => create_number(id),
        AnnotationType::SpeechBalloon => create_speech_balloon(id),
        AnnotationType::Blur => create_blur(id),
        AnnotationType::Pixelate => create_pixelate(id),
        AnnotationType::Highlight => create_highlight(id),
        AnnotationType::Magnify => create_magnify(id),
        AnnotationType::Spotlight => create_spotlight(id),
    }
}
