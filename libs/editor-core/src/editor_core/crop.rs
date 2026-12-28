//! Crop, cut-out, and the text, picture and emoji annotations supplied by the host.
//!
//! Original: `EditorCore.Crop / CutOut / TryConfirmCrop / CancelCrop`, `HandleTextTool`, `HandleImageTool`, `InsertEmojiAnnotation`.
//! Ported from: `$TS editor-core.ts`.

use super::{EditorCore, set_text};
use crate::events::EditorEvent;
use crate::image_ops::{auto_crop_region, crop_image, cut_out_image};
use sx_annotations::{
    Annotation, AnnotationType, CanvasSize, Kind, Pixels, Pt, adjust_annotation_for_cut_out,
    create_annotation, finished_text, get_bounds, pt, text_box_around, text_origin_of, transform_points,
};
use sx_raster::RgbaImage;

/// Original: `InsertEmojiAnnotation`: the emoji is a square of this many pixels.
const EMOJI_SIZE: f64 = 160.0;

impl EditorCore {
    /// Original: `ActivateCropToFullImage`: the overlay starts on the auto-crop region (the whole picture when nothing to trim).
    pub(super) fn activate_crop_to_content(&mut self) {
        let (w, h) = self.canvas_size_f64();
        self.crop_region = Some(auto_crop_region(self.image.as_deref(), w, h));
        self.crop_is_active = true;
    }

    /// Original: `TryConfirmCrop`: crops to the region; false without an active session.
    pub fn confirm_crop(&mut self) -> bool {
        // No active session
        let Some(region) = self.crop_region.filter(|_| self.crop_is_active) else {
            return false;
        };
        self.crop_is_active = false;
        self.crop_region = None;
        // An empty region just ends the session
        if region.width <= 0.0 || region.height <= 0.0 {
            return true;
        }
        self.crop(
            region.x.round() as i32,
            region.y.round() as i32,
            region.width.round() as i32,
            region.height.round() as i32,
        );
        self.invalidate();
        true
    }

    /// Whether a crop is drawn or waits for its confirmation.
    pub fn has_crop(&self) -> bool {
        self.crop_is_active || self.crop_region.is_some()
    }

    /// Original: `CancelCrop`: false when there was nothing to cancel.
    pub fn cancel_crop(&mut self) -> bool {
        let had = self.has_crop();
        self.crop_is_active = false;
        self.crop_region = None;
        // Report whether anything was open
        if had {
            self.invalidate();
        }
        had
    }

    /// Original: `EditorCore.Crop`: crops the picture; annotations outside vanish, the rest shift. False when nothing changed.
    pub fn crop(&mut self, left: i32, top: i32, width: i32, height: i32) -> bool {
        // No picture
        let Some(image) = self.image.clone() else {
            return false;
        };
        let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
        let x = i64::from(left.max(0));
        let y = i64::from(top.max(0));
        let w = (iw - x).min(i64::from(width));
        let h = (ih - y).min(i64::from(height));
        // Empty, or the whole picture: nothing to do
        if w <= 0 || h <= 0 || (x == 0 && y == 0 && w == iw && h == ih) {
            return false;
        }
        // The region does not fit the picture
        let Some(cropped) = crop_image(&image, x as u32, y as u32, w as u32, h as u32) else {
            return false;
        };
        self.record_canvas();
        let (xf, yf, wf, hf) = (x as f64, y as f64, w as f64, h as f64);
        let mut kept = Vec::with_capacity(self.annotations.len());
        // Annotations completely outside the region are dropped, the others shift and (spotlights) learn the new canvas size
        for annotation in &self.annotations {
            let bounds = get_bounds(annotation, self.env());
            // Completely outside
            if bounds.right < xf || bounds.left > xf + wf || bounds.bottom < yf || bounds.top > yf + hf {
                continue;
            }
            let mut moved = transform_points(annotation, &|p: Pt| pt(p.x - xf, p.y - yf));
            // Only spotlights carry a canvas size that must follow the new crop
            if let Kind::Spotlight { canvas_size, .. } = &mut moved.kind {
                *canvas_size = CanvasSize {
                    width: wf,
                    height: hf,
                };
            }
            kept.push(moved);
        }
        self.annotations = kept;
        self.image = Some(std::sync::Arc::new(cropped));
        self.after_image_change(true);
        true
    }

    /// Original: `EditorCore.CutOut`: removes the strip and joins the rest; annotations inside it are dropped.
    pub fn cut_out(&mut self, start_pos: i32, end_pos: i32, vertical: bool) -> bool {
        // No picture
        let Some(image) = self.image.clone() else {
            return false;
        };
        // Normalise the order
        let (start, end) = (start_pos.min(end_pos), start_pos.max(end_pos));
        // A vertical strip is measured along the width, a horizontal one along the height
        let length = i64::from(if vertical { image.width() } else { image.height() });
        // Outside the picture or empty
        if start < 0 || i64::from(end) > length || start >= end {
            return false;
        }
        // The original records the memento before this check (a full-length cut leaves a no-op memento)
        self.record_canvas();
        // Cutting the full length would leave no picture
        if i64::from(end - start) >= length {
            self.emit(EditorEvent::HistoryChanged);
            return false;
        }
        self.image = Some(std::sync::Arc::new(cut_out_image(
            &image,
            start as u32,
            end as u32,
            vertical,
        )));
        let (cw, ch) = self.canvas_size_f64();
        let mut kept = Vec::with_capacity(self.annotations.len());
        // Annotations inside the strip are gone, the others are adjusted
        for annotation in &self.annotations {
            // None means the annotation lay entirely inside the removed strip
            if let Some(mut adjusted) =
                adjust_annotation_for_cut_out(annotation, f64::from(start), f64::from(end), vertical)
            {
                // Spotlights must learn the shrunken canvas size
                if let Kind::Spotlight { canvas_size, .. } = &mut adjusted.kind {
                    *canvas_size = CanvasSize {
                        width: cw,
                        height: ch,
                    };
                }
                kept.push(adjusted);
            }
        }
        self.annotations = kept;
        self.after_image_change(true);
        true
    }

    /// Common tail of every image change: selection check, spotlight sizes, events.
    pub(super) fn after_image_change(&mut self, restored: bool) {
        let (w, h) = self.canvas_size_f64();
        // Spotlights know the new canvas size
        for a in &mut self.annotations {
            // Other annotation kinds do not store the canvas size
            if let Kind::Spotlight { canvas_size, .. } = &mut a.kind {
                *canvas_size = CanvasSize { width: w, height: h };
            }
        }
        // A removed annotation cannot stay selected
        if let Some(id) = &self.selected_id
            && !self.annotations.iter().any(|a| &a.id == id)
        {
            self.selected_id = None;
        }
        self.recalculate_number_counter();
        // Hosts rebuild their annotation views after the list changed
        if restored {
            self.emit(EditorEvent::AnnotationsRestored);
        }
        self.emit(EditorEvent::ImageChanged);
        self.emit(EditorEvent::HistoryChanged);
        self.invalidate();
    }

    /// Finishes the text tool: a blank text creates nothing; otherwise the annotation is added (with history) and selected.
    pub fn commit_text_creation(
        &mut self,
        draft: &Annotation,
        text: &str,
        size: (f64, f64),
    ) -> Option<Annotation> {
        // Blank text creates nothing
        if text.trim().is_empty() {
            return None;
        }
        // The typed text starts at the clicked point; its box adds the drawing inset around it
        let mut annotation = draft.clone();
        set_text(&mut annotation, finished_text(text));
        let (start, end) = text_box_around(draft.start_point, size.0, size.1, draft.stroke_width);
        annotation.start_point = start;
        annotation.end_point = end;
        self.add_annotation(annotation.clone());
        self.set_selected(Some(annotation.id.clone()));
        Some(annotation)
    }

    /// Finishes editing an existing text or balloon: a text box grows or shrinks to `size` around where its glyphs start; a balloon
    /// keeps its box (and grows taller when the new text needs more lines).
    pub fn commit_text_edit(&mut self, id: &str, text: &str, size: (f64, f64)) {
        // The annotation may have been deleted while its text was being edited
        let Some(current) = self.annotations.iter().find(|a| a.id == id).cloned() else {
            // Nothing to commit
            return;
        };
        let mut next = current.clone();
        set_text(&mut next, finished_text(text));
        // One rule per type
        let next = match current.annotation_type() {
            // A text annotation is refitted so nothing wraps or clips
            AnnotationType::Text => {
                let (start, end) =
                    text_box_around(text_origin_of(&current), size.0, size.1, current.stroke_width);
                next.start_point = start;
                next.end_point = end;
                next
            }
            // A balloon keeps its width and grows taller when the new text needs more lines
            AnnotationType::SpeechBalloon => self.grow_balloon(&next),
            _ => next,
        };
        self.update_annotation(id, |_| next);
    }

    /// Original: `HandleImageTool`: the picture centred on the point.
    pub fn insert_image(&mut self, image: RgbaImage, center: Pt, image_path: &str) -> Annotation {
        let id = self.next_id();
        let mut annotation = create_annotation(AnnotationType::Image, &id);
        let (w, h) = (f64::from(image.width()), f64::from(image.height()));
        annotation.start_point = pt(center.x - w / 2.0, center.y - h / 2.0);
        annotation.end_point = pt(center.x + w / 2.0, center.y + h / 2.0);
        // The pixels and their source path travel with the annotation
        if let Kind::Image {
            image_path: path,
            image: pixels,
        } = &mut annotation.kind
        {
            *path = image_path.to_string();
            *pixels = Pixels(Some(image));
        }
        self.add_annotation(annotation.clone());
        self.set_selected(Some(annotation.id.clone()));
        annotation
    }

    /// Original: `InsertEmojiAnnotation`: a 160 px square at the position (centred on the canvas when no position is given).
    pub fn insert_emoji(
        &mut self,
        unicode_sequence: &str,
        display_name: &str,
        image: Option<RgbaImage>,
        position: Option<Pt>,
    ) -> Annotation {
        let (cw, ch) = self.canvas_size_f64();
        let origin = position.unwrap_or_else(|| pt(cw / 2.0 - EMOJI_SIZE / 2.0, ch / 2.0 - EMOJI_SIZE / 2.0));
        let id = self.next_id();
        let mut annotation = create_annotation(AnnotationType::Emoji, &id);
        annotation.start_point = origin;
        annotation.end_point = pt(origin.x + EMOJI_SIZE, origin.y + EMOJI_SIZE);
        // The code points, the name and the pixels (when the host rendered them)
        if let Kind::Emoji {
            unicode_sequence: sequence,
            display_name: name,
            image: pixels,
            ..
        } = &mut annotation.kind
        {
            *sequence = unicode_sequence.to_string();
            *name = display_name.to_string();
            *pixels = Pixels(image);
        }
        self.add_annotation(annotation.clone());
        // The original returns to the Select tool after placing an emoji
        self.set_active_tool(crate::tools::EditorTool::Select);
        self.set_selected(Some(annotation.id.clone()));
        annotation
    }
}
