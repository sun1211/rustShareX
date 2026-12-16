//! Reads what a kittest frame painted, for the tests of how the upload windows look.
#![allow(dead_code)]

use egui::{Color32, Pos2, Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// One painted text: what it says, where it starts, its colour and its size.
pub struct Painted {
    /// The words.
    pub text: String,
    /// The top left of the text.
    pub pos: Pos2,
    /// The colour it is painted in.
    pub color: Color32,
    /// The font size in points.
    pub size: f32,
}

/// Every shape of the frame, with the lists among them opened.
pub fn get_shapes<'a, S>(h: &'a Harness<'_, S>) -> Vec<&'a Shape> {
    let mut left: Vec<&Shape> = h.output().shapes.iter().map(|c| &c.shape).collect();
    let mut found = Vec::new();
    // A list shape is replaced by its members
    while let Some(shape) = left.pop() {
        // Only a list has members
        if let Shape::Vec(inner) = shape {
            left.extend(inner);
        } else {
            found.push(shape);
        }
    }
    found
}

/// Every painted text of the frame.
pub fn get_texts<S>(h: &Harness<'_, S>) -> Vec<Painted> {
    let mut found = Vec::new();
    // Only the texts are kept
    for shape in get_shapes(h) {
        // The other shapes say nothing about words
        if let Shape::Text(t) = shape {
            let format = t.galley.job.sections.first().map(|s| s.format.clone()).unwrap();
            // A placeholder colour is decided by the shape, an override wins over both
            let own = if format.color == Color32::PLACEHOLDER {
                t.fallback_color
            } else {
                format.color
            };
            found.push(Painted {
                text: t.galley.job.text.clone(),
                pos: t.pos,
                color: t.override_text_color.unwrap_or(own),
                size: format.font_id.size,
            });
        }
    }
    found
}

/// The painted text `text` whose start lies inside `area`.
pub fn get_text<'a>(texts: &'a [Painted], text: &str, area: Rect) -> &'a Painted {
    texts
        .iter()
        .find(|t| t.text == text && area.contains(t.pos))
        .unwrap_or_else(|| panic!("no '{text}' painted in {area:?}"))
}

/// The bounds of the node with the author id `id`.
pub fn get_bounds<S>(h: &Harness<'_, S>, id: &str) -> Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// The boxes of the frame filled with `fill`.
pub fn get_boxes<S>(h: &Harness<'_, S>, fill: Color32) -> Vec<Rect> {
    get_shapes(h)
        .into_iter()
        .filter_map(|shape| {
            // Only the filled boxes are compared
            let Shape::Rect(r) = shape else {
                return None;
            };
            (r.fill == fill).then_some(r.rect)
        })
        .collect()
}

/// Whether a filled rectangle of colour `fill` is the box of `row`: as high as it and starting with it.
pub fn has_fill<S>(h: &Harness<'_, S>, row: Rect, fill: Color32) -> bool {
    get_boxes(h, fill)
        .iter()
        .any(|r| (r.height() - row.height()).abs() < 1.0 && (r.min.y - row.min.y).abs() < 1.0)
}
