//! Texts, pictures, arrows and blurred areas over the recording, drawn by the annotation library of the image editor.
//!
//! Original: none (deviation X19, plan v8 U-16).

use crate::camera::{Shot, look_past};
use crate::render::Layer;
use crate::{REFERENCE_WIDTH, SceneLayout};
use std::collections::HashMap;
use sx_annotations::{
    Annotation as Drawing, Kind, Pixels, Pt, RenderContext, TextHorizontalAlignment, TypefaceResolver,
    create_arrow, create_image, create_text, draw_arrow, draw_picture, draw_text_annotation,
};
use sx_geometry::{Image as ImageSpace, Rect};
use sx_raster::{ImageFilter, Paint, RasterError, RgbaImage, Surface, TileMode};
use sx_studio_model::{Annotation, AnnotationKind, ArrowDirection, Figure, TextAlign};
use sx_studio_motion::Camera;

/// The annotations of a project.
pub struct AnnotationLayer {
    /// From back to front.
    items: Vec<Annotation>,
    /// The pictures by the path an image annotation names.
    pictures: HashMap<String, RgbaImage>,
    fonts: Box<dyn TypefaceResolver + Send + Sync>,
}

/// Where an annotation is: percent of the recording, which may reach outside of it.
fn place_of(item: &Annotation, content: Rect<ImageSpace>) -> Rect<ImageSpace> {
    Rect::new(
        content.x + item.position.x / 100.0 * content.width,
        content.y + item.position.y / 100.0 * content.height,
        item.size.width / 100.0 * content.width,
        item.size.height / 100.0 * content.height,
    )
}

/// Puts a drawing into its box.
fn put(mut drawing: Drawing, place: Rect<ImageSpace>) -> Drawing {
    drawing.start_point = Pt {
        x: place.x,
        y: place.y,
    };
    drawing.end_point = Pt {
        x: place.x + place.width,
        y: place.y + place.height,
    };
    drawing.shadow_enabled = false;
    drawing
}

/// `#RRGGBB`, or nothing for `transparent`.
fn color_or_none(color: &str) -> String {
    // The library knows colours by their numbers only
    if color == "transparent" {
        "#00000000".into()
    } else {
        color.into()
    }
}

/// The text box of an annotation.
fn text_of(item: &Annotation, place: Rect<ImageSpace>, scale: f64) -> Drawing {
    let style = &item.style;
    let mut drawing = put(create_text(&item.id), place);
    drawing.stroke_width = 0.0;
    drawing.fill_color = color_or_none(&style.background_color);
    // The text engine of the image editor draws it
    drawing.kind = Kind::Text {
        text: item.content.clone(),
        text_color: color_or_none(&style.color),
        font_size: style.font_size * scale,
        font_family: style.font_family.clone(),
        is_bold: style.font_weight == "bold",
        is_italic: style.font_style == "italic",
        is_underline: style.text_decoration == "underline",
        // The same three names on both sides
        horizontal_alignment: match style.text_align {
            TextAlign::Left => TextHorizontalAlignment::Left,
            TextAlign::Center => TextHorizontalAlignment::Center,
            TextAlign::Right => TextHorizontalAlignment::Right,
        },
    };
    drawing
}

/// The arrow of an annotation: through the middle of its box, or from corner to corner.
fn arrow_of(item: &Annotation, figure: &Figure, place: Rect<ImageSpace>, scale: f64) -> Drawing {
    // The part of the box the arrow goes along: -1 back, 0 stays in the middle, 1 forth
    let (across, down) = match figure.arrow_direction {
        ArrowDirection::Up => (0.0, -1.0),
        ArrowDirection::Down => (0.0, 1.0),
        ArrowDirection::Left => (-1.0, 0.0),
        ArrowDirection::Right => (1.0, 0.0),
        ArrowDirection::UpRight => (1.0, -1.0),
        ArrowDirection::UpLeft => (-1.0, -1.0),
        ArrowDirection::DownRight => (1.0, 1.0),
        ArrowDirection::DownLeft => (-1.0, 1.0),
    };
    let (half_width, half_height) = (place.width / 2.0, place.height / 2.0);
    let (x, y) = (place.x + half_width, place.y + half_height);
    let end = |sign: f64| Pt {
        x: x + sign * across * half_width,
        y: y + sign * down * half_height,
    };
    let mut drawing = put(create_arrow(&item.id), place);
    drawing.start_point = end(-1.0);
    drawing.end_point = end(1.0);
    drawing.stroke_color.clone_from(&figure.color);
    drawing.stroke_width = figure.stroke_width * scale;
    drawing
}

/// Blurs what is under a box, with what is around it flowing in.
fn draw_blur(
    surface: &mut Surface,
    place: Rect<ImageSpace>,
    sigma: f64,
    camera: &Camera,
) -> Result<(), RasterError> {
    let canvas = (surface.width(), surface.height());
    let sigma = sigma * camera.scale;
    let below = surface.snapshot();
    let paint = Paint {
        image_filter: Some(ImageFilter::blur(sigma, sigma, TileMode::Clamp)?),
        ..Paint::default()
    };
    surface.save();
    let drawn = surface
        .clip_rect(place, true)
        // What is below is already a picture of the camera
        .and_then(|()| look_past(surface, camera, canvas))
        .and_then(|()| surface.draw_image(&below, 0.0, 0.0, Some(&paint)));
    // The clip must not outlive a failure
    surface.restore();
    drawn
}

impl AnnotationLayer {
    /// The layer over `items`. A picture that is not in `pictures` is not drawn.
    pub fn new(
        items: &[Annotation],
        pictures: HashMap<String, RgbaImage>,
        fonts: Box<dyn TypefaceResolver + Send + Sync>,
    ) -> Self {
        let mut items = items.to_vec();
        items.sort_by_key(|item| item.z_index);
        Self {
            items,
            pictures,
            fonts,
        }
    }

    /// Draws one annotation into its box.
    fn draw_item(
        &self,
        surface: &mut Surface,
        item: &Annotation,
        place: Rect<ImageSpace>,
        scale: f64,
        camera: &Camera,
    ) -> Result<(), RasterError> {
        // One drawer per kind
        match item.kind {
            AnnotationKind::Text => {
                let context = RenderContext {
                    typefaces: Some(&*self.fonts),
                    ..RenderContext::default()
                };
                draw_text_annotation(&context, surface, &text_of(item, place, scale))
            }
            AnnotationKind::Image => {
                let mut drawing = put(create_image(&item.id), place);
                drawing.kind = Kind::Image {
                    image_path: item.content.clone(),
                    image: Pixels(self.pictures.get(&item.content).cloned()),
                };
                draw_picture(surface, &drawing)
            }
            AnnotationKind::Figure => {
                let figure = item.figure_data.clone().unwrap_or_default();
                draw_arrow(surface, &arrow_of(item, &figure, place, scale))
            }
            AnnotationKind::Blur => draw_blur(surface, place, item.blur_intensity * scale, camera),
        }
    }
}

impl Layer for AnnotationLayer {
    fn draw(&self, surface: &mut Surface, layout: &SceneLayout, shot: &Shot<'_>) -> Result<(), RasterError> {
        let time = shot.at.timeline_ms;
        let scale = layout.content.width / REFERENCE_WIDTH;
        // From its start until just before its end
        let shown = |item: &&Annotation| item.start_ms as f64 <= time && time < item.end_ms as f64;
        // The ones in front cover the others
        for item in self.items.iter().filter(shown) {
            self.draw_item(surface, item, place_of(item, layout.content), scale, &shot.camera)?;
        }
        Ok(())
    }
}
