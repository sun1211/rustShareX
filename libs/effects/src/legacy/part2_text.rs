//! Legacy drawing effects DrawText and DrawTextEx (sorted list 22 and 23).
//!
//! Original: `ShareX.ImageEffectsLib/Drawings/{DrawText,DrawTextEx}.cs` (`DrawText` is the "Text watermark", `DrawTextEx`
//! the "Text"). Ported from: `$TS image-effects/legacy/drawings.ts`. They run the editor effects of the same original
//! classes (`text_watermark`, `draw_text`) over the mapped legacy values, so they need a [`DrawingHost`] for fonts.
//! Deviation (NOT VERIFIED against Skia): the gradient properties are stored and kept but the editor text effects paint
//! flat colours, and the underline/strikeout styles and the text rendering mode are not drawn.

use super::part1_define::property;
use super::part2_drawings::{PLACEMENTS, choice, drawing};
use super::part2_support::{default_value, editor_effect, put_pair, run_editor};
use crate::drawings::DrawingHost;
use crate::helpers::{
    LegacyFont, read_bool, read_color, read_enum_value, read_font, read_int, read_margins, read_string,
};
use crate::{ImageEffect, LegacyKind, color_to_value, number_value};
use std::sync::Arc;
use sx_color::Rgba;
use sx_sharex_json::{Object, Value};

/// The members of `ImageTextRenderingMode`.
const RENDERING_MODES: [&str; 6] = [
    "SystemDefault",
    "SingleBitPerPixelGridFit",
    "SingleBitPerPixel",
    "AntiAliasGridFit",
    "AntiAlias",
    "ClearTypeGridFit",
];

/// A gradient property stored as the original's default (four blue stops for DrawText, a colour pair for DrawTextEx).
fn gradient_property(key: &str, json: &str) -> crate::EffectParam {
    property(LegacyKind::Gradient, key, default_value(json), None)
}

/// The default gradient of the `DrawText` constructor.
const BLUE_GRADIENT: &str = r#"{"Type":"Vertical","Colors":[{"Color":"68, 120, 194","Location":0},{"Color":"13, 58, 122","Location":50},{"Color":"6, 36, 78","Location":50},{"Color":"23, 89, 174","Location":100}]}"#;
/// A default gradient of `DrawTextEx` (one of the original's random pairs).
const PAIR_GRADIENT: &str = r#"{"Type":"Horizontal","Colors":[{"Color":"0, 187, 138","Location":0},{"Color":"0, 105, 163","Location":100}]}"#;

/// Puts the family, size and styles of a stored font into the raw values of an editor effect.
fn put_font(raw: &mut Object, font: &LegacyFont) {
    raw.insert("font_family", Value::from(font.family.as_str()));
    raw.insert("font_size", number_value(font.size_px));
    raw.insert("bold", Value::Bool(font.bold));
    raw.insert("italic", Value::Bool(font.italic));
}

/// A stored colour as an editor colour value.
fn put_color(raw: &mut Object, values: &Object, key: &str, target: &str, fallback: Rgba) {
    raw.insert(target, color_to_value(read_color(values, key, fallback)));
}

/// Original: `DrawText` — the text watermark: text on a rounded, bordered box with `%` variables.
fn draw_text(host: &Arc<dyn DrawingHost>) -> Arc<dyn ImageEffect> {
    let editor = editor_effect(host, "text_watermark");
    let light = Rgba {
        r: 235,
        g: 235,
        b: 235,
        a: 255,
    };
    let black = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    drawing(
        "DrawText",
        "Text watermark",
        "Draws a text watermark with a background on the image.",
        vec![
            property(LegacyKind::String, "Text", Value::from("Text watermark"), None),
            choice("Placement", "BottomRight", &PLACEMENTS),
            property(LegacyKind::Point, "Offset", Value::from("5, 5"), None),
            property(LegacyKind::Flag, "AutoHide", Value::Bool(false), None),
            property(LegacyKind::Font, "TextFont", Value::from("Arial, 11.25pt"), None),
            choice("TextRenderingMode", "SystemDefault", &RENDERING_MODES),
            property(
                LegacyKind::ColorText,
                "TextColor",
                Value::from("235, 235, 235"),
                None,
            ),
            property(LegacyKind::Flag, "DrawTextShadow", Value::Bool(true), None),
            property(
                LegacyKind::ColorText,
                "TextShadowColor",
                Value::from("Black"),
                None,
            ),
            property(LegacyKind::Point, "TextShadowOffset", Value::from("-1, -1"), None),
            property(LegacyKind::Int, "CornerRadius", number_value(4.0), None),
            property(LegacyKind::Margins, "Padding", Value::from("5, 5, 5, 5"), None),
            property(LegacyKind::Flag, "DrawBorder", Value::Bool(true), None),
            property(LegacyKind::ColorText, "BorderColor", Value::from("Black"), None),
            property(LegacyKind::Int, "BorderSize", number_value(1.0), None),
            property(LegacyKind::Flag, "DrawBackground", Value::Bool(true), None),
            property(
                LegacyKind::ColorText,
                "BackgroundColor",
                Value::from("42, 47, 56"),
                None,
            ),
            property(LegacyKind::Flag, "UseGradient", Value::Bool(false), None),
            gradient_property("Gradient", BLUE_GRADIENT),
        ],
        Arc::new(move |image, values, context| {
            let mut raw = Object::new();
            raw.insert("text", Value::from(read_string(values, "Text", "Text watermark")));
            raw.insert(
                "placement",
                Value::from(read_enum_value(values, "Placement", &PLACEMENTS, "BottomRight")),
            );
            put_pair(&mut raw, values, "Offset", ["offset_x", "offset_y"], (5.0, 5.0));
            raw.insert("auto_hide", Value::Bool(read_bool(values, "AutoHide", false)));
            // Arial 11.25pt is 15 pixels at 96 dpi
            put_font(&mut raw, &read_font(values, "TextFont", None));
            put_color(&mut raw, values, "TextColor", "text_color", light);
            raw.insert(
                "draw_text_shadow",
                Value::Bool(read_bool(values, "DrawTextShadow", true)),
            );
            put_color(&mut raw, values, "TextShadowColor", "text_shadow_color", black);
            put_pair(
                &mut raw,
                values,
                "TextShadowOffset",
                ["text_shadow_offset_x", "text_shadow_offset_y"],
                (-1.0, -1.0),
            );
            // The property keeps the radius at 0 or more
            raw.insert(
                "corner_radius",
                number_value(read_int(values, "CornerRadius", 4).max(0) as f64),
            );
            let [left, top, right, bottom] = read_margins(values, "Padding", [5.0; 4]);
            // Copy each padding option to its raw key.
            for (key, side) in [
                ("padding_left", left),
                ("padding_top", top),
                ("padding_right", right),
                ("padding_bottom", bottom),
            ] {
                raw.insert(key, number_value(side));
            }
            raw.insert("draw_border", Value::Bool(read_bool(values, "DrawBorder", true)));
            put_color(&mut raw, values, "BorderColor", "border_color", black);
            raw.insert(
                "border_size",
                number_value(read_int(values, "BorderSize", 1) as f64),
            );
            raw.insert(
                "draw_background",
                Value::Bool(read_bool(values, "DrawBackground", true)),
            );
            put_color(
                &mut raw,
                values,
                "BackgroundColor",
                "background_color",
                Rgba {
                    r: 42,
                    g: 47,
                    b: 56,
                    a: 255,
                },
            );
            run_editor(editor.as_ref(), image, &raw, context)
        }),
    )
}

/// Original: `DrawTextEx` — text with an optional outline, shadow and rotation.
fn draw_text_ex(host: &Arc<dyn DrawingHost>) -> Arc<dyn ImageEffect> {
    // The editor effect handles the interactive part; the drawing wrapper holds the metadata.
    let editor = editor_effect(host, "draw_text");
    // Default text colour: light gray
    let light = Rgba {
        r: 235,
        g: 235,
        b: 235,
        a: 255,
    };
    drawing(
        "DrawTextEx",
        "Text",
        "Draws text with an optional outline and shadow on the image.",
        vec![
            property(LegacyKind::String, "Text", Value::from("Text"), None),
            choice("Placement", "TopLeft", &PLACEMENTS),
            property(LegacyKind::Point, "Offset", Value::from("0, 0"), None),
            property(LegacyKind::Int, "Angle", number_value(0.0), None),
            property(LegacyKind::Flag, "AutoHide", Value::Bool(false), None),
            property(LegacyKind::Font, "Font", Value::from("Arial, 36pt"), None),
            property(LegacyKind::ColorText, "Color", Value::from("235, 235, 235"), None),
            property(LegacyKind::Flag, "UseGradient", Value::Bool(false), None),
            gradient_property("Gradient", PAIR_GRADIENT),
            property(LegacyKind::Flag, "Outline", Value::Bool(false), None),
            property(LegacyKind::Int, "OutlineSize", number_value(5.0), None),
            property(
                LegacyKind::ColorText,
                "OutlineColor",
                Value::from("235, 0, 0"),
                None,
            ),
            property(LegacyKind::Flag, "OutlineUseGradient", Value::Bool(false), None),
            gradient_property("OutlineGradient", PAIR_GRADIENT),
            property(LegacyKind::Flag, "Shadow", Value::Bool(false), None),
            property(LegacyKind::Point, "ShadowOffset", Value::from("0, 5"), None),
            property(
                LegacyKind::ColorText,
                "ShadowColor",
                Value::from("125, 0, 0, 0"),
                None,
            ),
            property(LegacyKind::Flag, "ShadowUseGradient", Value::Bool(false), None),
            gradient_property("ShadowGradient", PAIR_GRADIENT),
        ],
        Arc::new(move |image, values, context| {
            let mut raw = Object::new();
            raw.insert("text", Value::from(read_string(values, "Text", "Text")));
            raw.insert(
                "placement",
                Value::from(read_enum_value(values, "Placement", &PLACEMENTS, "TopLeft")),
            );
            put_pair(&mut raw, values, "Offset", ["offset_x", "offset_y"], (0.0, 0.0));
            raw.insert("angle", number_value(read_int(values, "Angle", 0) as f64));
            raw.insert("auto_hide", Value::Bool(read_bool(values, "AutoHide", false)));
            // Arial 36pt is 48 pixels at 96 dpi
            let fallback = LegacyFont {
                size_px: 48.0,
                ..LegacyFont::default()
            };
            put_font(&mut raw, &read_font(values, "Font", Some(fallback)));
            put_color(&mut raw, values, "Color", "color", light);
            raw.insert("outline", Value::Bool(read_bool(values, "Outline", false)));
            raw.insert(
                "outline_size",
                number_value(read_int(values, "OutlineSize", 5) as f64),
            );
            put_color(
                &mut raw,
                values,
                "OutlineColor",
                "outline_color",
                Rgba {
                    r: 235,
                    g: 0,
                    b: 0,
                    a: 255,
                },
            );
            raw.insert("shadow", Value::Bool(read_bool(values, "Shadow", false)));
            put_pair(
                &mut raw,
                values,
                "ShadowOffset",
                ["shadow_offset_x", "shadow_offset_y"],
                (0.0, 5.0),
            );
            put_color(
                &mut raw,
                values,
                "ShadowColor",
                "shadow_color",
                Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 125,
                },
            );
            run_editor(editor.as_ref(), image, &raw, context)
        }),
    )
}

/// DrawText and DrawTextEx.
pub(super) fn effects(host: &Arc<dyn DrawingHost>) -> Vec<Arc<dyn ImageEffect>> {
    vec![draw_text(host), draw_text_ex(host)]
}
