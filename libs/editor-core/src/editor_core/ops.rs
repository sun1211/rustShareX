//! Image operations of the editor: resize, canvas, rotate, flip, auto crop, flatten and effects.
//!
//! Original: `EditorCore.ApplyImageOperation / ApplyImageEffect / ResizeImage / ResizeCanvas / Rotate* / Flip* / AutoCrop /
//! FlattenImage`. Ported from: `$TS editor-core.ts`. The operations run synchronously on the effects of `sx-effects`.

use super::{EditorCore, EditorEvent};
use crate::image_ops::{
    crop_to_content_bounds, find_content_bounds, flip_annotations, rotate_annotations_arbitrary,
    rotate_annotations_orthogonal, scale_annotations, translate_annotations,
};
use std::sync::Arc;
use sx_annotations::Annotation;
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value};

/// How an image operation moves the annotations.
type AnnotationTransform<'a> = Option<&'a dyn Fn(&[Annotation]) -> Vec<Annotation>>;

/// An object of integer and boolean effect values.
fn values(pairs: &[(&str, Value)]) -> Object {
    let mut object = Object::new();
    // One entry per parameter
    for (key, value) in pairs {
        object.insert(*key, value.clone());
    }
    object
}

impl EditorCore {
    /// Commits the result of an image operation: on success a canvas memento is recorded, the picture replaced and the annotations
    /// cleared or transformed. A missing or empty result changes nothing.
    fn commit_image_result(
        &mut self,
        result: Option<RgbaImage>,
        transform: AnnotationTransform<'_>,
        clear: bool,
    ) -> bool {
        // No picture
        if self.image.is_none() {
            return false;
        }
        // A failed operation or an empty picture is rejected
        let Some(result) = result.filter(|r| r.width() > 0 && r.height() > 0) else {
            return false;
        };
        self.record_canvas();
        self.image = Some(Arc::new(result));
        // Clearing drops every annotation, otherwise the caller's transform moves them
        if clear {
            self.annotations.clear();
            self.selected_id = None;
            self.number_counter = self.start_number;
            self.emit(EditorEvent::AnnotationsRestored);
        } else if let Some(transform) = transform {
            self.annotations = transform(&self.annotations);
            self.emit(EditorEvent::AnnotationsRestored);
        }
        self.after_image_change(false);
        true
    }

    /// Original: `ApplyImageOperation`: runs `operation` on the picture; `None` (a failure) changes nothing.
    pub fn apply_image_operation(
        &mut self,
        operation: impl FnOnce(&RgbaImage) -> Option<RgbaImage>,
        transform: AnnotationTransform<'_>,
        clear_annotations: bool,
    ) -> bool {
        // No picture
        let Some(source) = self.image.clone() else {
            return false;
        };
        let result = operation(&source);
        self.commit_image_result(result, transform, clear_annotations)
    }

    /// Original: `ApplyImageEffect`: annotations stay where they are.
    pub fn apply_image_effect(&mut self, effect: impl FnOnce(&RgbaImage) -> Option<RgbaImage>) -> bool {
        self.apply_image_operation(effect, None, false)
    }

    /// Runs a built-in effect on the picture; `None` when there is no picture, the id is unknown or the effect failed.
    fn run_on_picture(&self, id: &str, values: &Object) -> Option<RgbaImage> {
        let image = self.image.as_ref()?;
        self.run_effect(id, values, image, &self.effect_context)
    }

    /// Applies any catalog effect to the picture (annotations stay); false when it failed or is unknown.
    pub fn apply_effect_by_id(&mut self, id: &str, values: &Object) -> bool {
        let result = self.run_on_picture(id, values);
        self.commit_image_result(result, None, false)
    }

    /// Original: `ResizeImage`: annotations scale with the picture.
    pub fn resize_image(&mut self, new_width: u32, new_height: u32) -> bool {
        // Nothing to resize to
        if new_width == 0 || new_height == 0 {
            return false;
        }
        let (w, h) = self.canvas_size_f64();
        // The original scales in single precision
        let scale_x = if w == 0.0 {
            1.0
        } else {
            f64::from((f64::from(new_width) / w) as f32)
        };
        // An empty canvas has no scale, so keep the factor neutral
        let scale_y = if h == 0.0 {
            1.0
        } else {
            f64::from((f64::from(new_height) / h) as f32)
        };
        let params = values(&[
            ("width", Value::from(i64::from(new_width))),
            ("height", Value::from(i64::from(new_height))),
            ("maintain_aspect_ratio", Value::from(false)),
        ]);
        let result = self.run_on_picture("resize_image", &params);
        self.commit_image_result(
            result,
            Some(&move |list: &[Annotation]| scale_annotations(list, scale_x, scale_y)),
            false,
        )
    }

    /// Original: `ResizeCanvas`: annotations shift by the left and top margin.
    pub fn resize_canvas(
        &mut self,
        top: i32,
        right: i32,
        bottom: i32,
        left: i32,
        background: [u8; 4],
    ) -> bool {
        // The background fill colour for the new margins, as picture-op parameters
        let color = values(&[
            ("r", Value::from(i64::from(background[0]))),
            ("g", Value::from(i64::from(background[1]))),
            ("b", Value::from(i64::from(background[2]))),
            ("a", Value::from(i64::from(background[3]))),
        ]);
        let params = values(&[
            ("top", Value::from(i64::from(top))),
            ("right", Value::from(i64::from(right))),
            ("bottom", Value::from(i64::from(bottom))),
            ("left", Value::from(i64::from(left))),
            ("background_color", Value::from(color)),
        ]);
        let result = self.run_on_picture("resize_canvas", &params);
        let (dx, dy) = (f64::from(left), f64::from(top));
        self.commit_image_result(
            result,
            Some(&move |list: &[Annotation]| translate_annotations(list, dx, dy)),
            false,
        )
    }

    /// A quarter or half turn: the annotations turn with the picture.
    fn rotate_orthogonal(&mut self, effect_id: &str, degrees: u32) -> bool {
        let (w, h) = self.canvas_size_f64();
        let result = self.run_on_picture(effect_id, &Object::new());
        self.commit_image_result(
            result,
            Some(&move |list: &[Annotation]| rotate_annotations_orthogonal(list, degrees, w, h)),
            false,
        )
    }

    /// Rotates the picture 90 degrees clockwise.
    pub fn rotate_90_clockwise(&mut self) -> bool {
        self.rotate_orthogonal("rotate_90_clockwise", 90)
    }

    /// Rotates the picture 90 degrees counter-clockwise (270 clockwise for the annotations).
    pub fn rotate_90_counter_clockwise(&mut self) -> bool {
        self.rotate_orthogonal("rotate_90_counter_clockwise", 270)
    }

    /// Rotates the picture by 180 degrees.
    pub fn rotate_180(&mut self) -> bool {
        self.rotate_orthogonal("rotate_180", 180)
    }

    /// Original: `RotateCustomAngle`: the new size comes from the result.
    pub fn rotate_custom_angle(&mut self, angle: f64, auto_resize: bool) -> bool {
        let (old_w, old_h) = self.canvas_size_f64();
        let params = values(&[
            ("angle", Value::from(angle)),
            ("auto_resize", Value::from(auto_resize)),
        ]);
        let result = self.run_on_picture("rotate_custom_angle", &params);
        // The size after the rotation is known once the effect ran
        let (new_w, new_h) = result
            .as_ref()
            .map_or((-1.0, -1.0), |r| (f64::from(r.width()), f64::from(r.height())));
        self.commit_image_result(
            result,
            Some(&move |list: &[Annotation]| {
                rotate_annotations_arbitrary(list, angle, old_w, old_h, new_w, new_h, auto_resize)
            }),
            false,
        )
    }

    /// Mirrors the picture left to right.
    pub fn flip_horizontal(&mut self) -> bool {
        let (w, _) = self.canvas_size_f64();
        let result = self.run_on_picture("flip_horizontal", &Object::new());
        self.commit_image_result(
            result,
            Some(&move |list: &[Annotation]| flip_annotations(list, true, false, w, 0.0)),
            false,
        )
    }

    /// Mirrors the picture top to bottom.
    pub fn flip_vertical(&mut self) -> bool {
        let (_, h) = self.canvas_size_f64();
        let result = self.run_on_picture("flip_vertical", &Object::new());
        self.commit_image_result(
            result,
            Some(&move |list: &[Annotation]| flip_annotations(list, false, true, 0.0, h)),
            false,
        )
    }

    /// Original: `AutoCrop`: trims to the content; annotations shift by the trimmed margin.
    pub fn auto_crop(&mut self, tolerance: i32) -> bool {
        // No picture
        let Some(image) = self.image.clone() else {
            return false;
        };
        let bounds = find_content_bounds(&image, tolerance);
        let min_x = bounds.map_or(0, |b| b.left);
        let min_y = bounds.map_or(0, |b| b.top);
        let result = Some(crop_to_content_bounds(&image, bounds));
        let (dx, dy) = (-f64::from(min_x), -f64::from(min_y));
        self.commit_image_result(
            result,
            Some(&move |list: &[Annotation]| translate_annotations(list, dx, dy)),
            false,
        )
    }

    /// Original: `FlattenImage`: the composite (picture with annotations) becomes the picture; annotations are cleared.
    pub fn flatten(&mut self, composite: RgbaImage) -> bool {
        // Nothing to flatten
        if self.annotations.is_empty() {
            return false;
        }
        self.commit_image_result(Some(composite), None, true)
    }

    /// Effect annotations present in the list (for hosts that cache effect bitmaps).
    #[must_use]
    pub fn effect_annotations(&self) -> Vec<&Annotation> {
        self.annotations.iter().filter(|a| a.effect().is_some()).collect()
    }
}
