//! The annotations drawn in the region overlay (F-RGN-19, FS-05-04, screen S-CAP-01).
//!
//! Original: `AnnotationToolbar` and the annotation mode of `RegionCaptureForm`. Ported from: `$TS region-overlay/annotation-*.ts(x)`.
//! One [`Annotator`] per display window wraps the editor core on that display's frozen frame (coordinates = display-local pixels).
//! It is built only for a request that allows annotating (the Rust form of the `$TS` on-demand code loading, PS-15).

use std::sync::Arc;
use sx_annotations::{Annotation, Kind, Pt, RenderContext, TypefaceResolver, render_annotations};
use sx_capture_math::region_actions::REGION_ANNOTATION_TOOLS;
use sx_contracts::image::RgbaImage;
use sx_editor_core::{EditorCore, EditorEvent, EditorTool, ImageEditorOptions, PointerButton, PointerInput};
use sx_geometry::{Physical, Rect};

/// Width the toolbar is laid out for (`getToolbarPosition`).
const TOOLBAR_WIDTH: f64 = 420.0;
/// Height of the bar, used to flip it above the selection near the bottom edge.
const TOOLBAR_HEIGHT: f64 = 40.0;
/// Fallback glyph width and line height of the text box, in em (the `$TS` estimate when no canvas is there).
const GLYPH_EM: f64 = 0.6;
const LINE_EM: f64 = 1.2;

/// Where the capture toolbar sits, in display-local points: from the left edge and from either the top or the bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarPosition {
    /// Left edge.
    pub left: f64,
    /// Offset from the top, when anchored there.
    pub top: Option<f64>,
    /// Offset from the bottom, when anchored there.
    pub bottom: Option<f64>,
}

/// Where the capture toolbar sits: under the selection when there is one, else centred at the bottom of the display.
#[must_use]
pub fn toolbar_position(
    selection: Option<Rect<Physical>>,
    bounds: Rect<Physical>,
    idle: bool,
) -> ToolbarPosition {
    // No selection yet, or one being created / moved / resized (the bar must not slide under the pointer): bottom centre
    let Some(sel) = selection.filter(|_| idle) else {
        return ToolbarPosition {
            left: ((bounds.width - TOOLBAR_WIDTH) / 2.0).max(0.0),
            top: None,
            bottom: Some(12.0),
        };
    };
    // Under the selection, kept on the display
    let left = (sel.x - bounds.x)
        .max(0.0)
        .min((bounds.width - TOOLBAR_WIDTH).max(0.0));
    // A gap clears the resize nodes on the bottom edge
    let below = sel.y - bounds.y + sel.height + 24.0;
    // Near the bottom edge the bar moves above the selection
    let top = if below + TOOLBAR_HEIGHT > bounds.height {
        (sel.y - bounds.y - 64.0).max(0.0)
    } else {
        below
    };
    ToolbarPosition {
        left,
        top: Some(top),
        bottom: None,
    }
}

/// The tool the toolbar shows as pressed: none while the rectangle-region tool is active.
#[must_use]
pub fn active_annotation_tool(region_tool: bool, tool: EditorTool) -> Option<EditorTool> {
    (!region_tool).then_some(tool)
}

/// The capture-time tools in toolbar order.
#[must_use]
pub fn annotation_tools() -> Vec<EditorTool> {
    REGION_ANNOTATION_TOOLS
        .iter()
        .filter_map(|name| EditorTool::from_name(name))
        .collect()
}

/// A text annotation waiting for its text (the inline box is open).
#[derive(Debug, Clone, PartialEq)]
pub struct TextDraft {
    /// The annotation the core made for the press.
    pub draft: Annotation,
    /// Display-local pixels of the click.
    pub point: Pt,
}

/// Finds the installed face of a text annotation's family (text is skipped by the renderer without one).
struct SystemFaces;

impl TypefaceResolver for SystemFaces {
    fn resolve(&self, family: &str, bold: bool, italic: bool) -> Option<sx_raster::Typeface> {
        sx_raster::Typeface::from_system(family, bold, italic)
    }
}

/// The editor core on one display's frozen frame.
pub struct Annotator {
    core: EditorCore,
    base: sx_raster::RgbaImage,
    last_tool: EditorTool,
    pending_text: Option<TextDraft>,
}

impl Annotator {
    /// An annotator on `frame`; `None` when the frame cannot be a picture (zero size).
    #[must_use]
    pub fn new(frame: &RgbaImage) -> Option<Self> {
        // The picture shares the frame's buffer: the annotator only reads it, and its edits make new pictures (plan v6 card L2)
        let base =
            sx_raster::RgbaImage::from_shared(frame.width, frame.height, std::sync::Arc::clone(&frame.data))
                .ok()?;
        let mut core = EditorCore::new(ImageEditorOptions::default());
        core.load_image(base.clone());
        Some(Self {
            core,
            base,
            last_tool: EditorTool::Rectangle,
            pending_text: None,
        })
    }

    /// The active tool of the core.
    #[must_use]
    pub const fn tool(&self) -> EditorTool {
        self.core.active_tool()
    }

    /// How many annotations are drawn.
    #[must_use]
    pub fn count(&self) -> usize {
        self.core.annotations().len()
    }

    /// Whether there is something to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.core.can_undo()
    }

    /// Whether a shape is being drawn right now.
    #[must_use]
    pub const fn is_interacting(&self) -> bool {
        self.core.is_interacting()
    }

    /// Picks a drawing tool and remembers it for the next return from the region tool.
    pub fn choose(&mut self, tool: EditorTool) {
        self.last_tool = tool;
        self.core.set_active_tool(tool);
    }

    /// Back to the region tool: the state machine owns the pointer again and the core selects.
    pub fn choose_region(&mut self) {
        self.core.set_active_tool(EditorTool::Select);
    }

    /// Makes sure a drawing tool is active (the middle button or an action may switch to annotating from the region tool).
    pub fn ensure_drawing_tool(&mut self) {
        // Select would not draw anything
        if self.core.active_tool() == EditorTool::Select {
            self.core.set_active_tool(self.last_tool);
        }
    }

    /// Ends the shape in progress; true when there was one (Esc then does not cancel the capture).
    pub fn cancel_interaction(&mut self) -> bool {
        // Nothing in progress: the key belongs to the overlay
        if !self.core.is_interacting() {
            return false;
        }
        self.core.cancel_interaction();
        true
    }

    /// Undoes the last annotation.
    pub fn undo(&mut self) {
        self.core.undo();
    }

    /// A left press at display-local `point`.
    pub fn press(&mut self, point: Pt, shift: bool, ctrl: bool) {
        self.core.pointer_down(&input(point, shift, ctrl));
    }

    /// The pointer moved to display-local `point`.
    pub fn drag(&mut self, point: Pt, shift: bool, ctrl: bool) {
        self.core.pointer_move(&input(point, shift, ctrl));
    }

    /// A left release; a text press asked for its box, which opens now that the click is over.
    pub fn release(&mut self, point: Pt, shift: bool, ctrl: bool) -> Option<TextDraft> {
        self.core.pointer_up(&input(point, shift, ctrl));
        self.collect_events();
        self.pending_text.take()
    }

    /// Reads what the core asked for during the last gesture.
    fn collect_events(&mut self) {
        // Only the text tool needs an answer; the redraw is polled through `render`
        for event in self.core.take_events() {
            // A text press remembers where its box goes
            if let EditorEvent::TextCreationRequested { draft, point } = event {
                self.pending_text = Some(TextDraft { draft, point });
            }
        }
    }

    /// Writes the typed text as an annotation; blank text creates nothing.
    pub fn commit_text(&mut self, open: &TextDraft, text: &str) {
        let size = measure_text(text, &open.draft);
        self.core.commit_text_creation(&open.draft, text, size);
        self.core.take_events();
    }

    /// The frame with the committed and in-progress annotations drawn over it; `None` when there are none (the frame is as it was).
    #[must_use]
    pub fn render(&self) -> Option<RgbaImage> {
        let list = self.core.render_list();
        // Nothing drawn: keep the original texture
        if list.is_empty() {
            return None;
        }
        let drawn = render_annotations(&context(), &self.base, &list).ok()?;
        Some(to_contract(&drawn))
    }

    /// The annotated pixels of `rect` (display-local); `None` when nothing was drawn or the render failed, so the plain crop is used.
    #[must_use]
    pub fn flatten(&self, rect: Rect<Physical>) -> Option<RgbaImage> {
        // Nothing drawn: the plain crop is captured
        if self.count() == 0 {
            return None;
        }
        let drawn = render_annotations(&context(), &self.base, self.core.annotations()).ok()?;
        crop(&drawn, rect)
    }
}

/// The pointer input of the core for a left-button event.
fn input(point: Pt, shift: bool, ctrl: bool) -> PointerInput {
    PointerInput {
        point,
        button: PointerButton::Left,
        shift,
        ctrl,
        alt: false,
        click_count: 1,
    }
}

/// The render context of the overlay: system fonts for the text annotations.
fn context() -> RenderContext<'static> {
    RenderContext {
        typefaces: Some(&SystemFaces),
        ..RenderContext::default()
    }
}

/// The size of a text in its font: the `$TS` estimate (widest line by the glyph width, lines by the line height).
fn measure_text(text: &str, draft: &Annotation) -> (f64, f64) {
    // Only a text draft has a font size; anything else measures at the default 16 px
    let size = if let Kind::Text { font_size, .. } = &draft.kind {
        *font_size
    } else {
        16.0
    };
    let lines: Vec<&str> = text.split('\n').collect();
    let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    (
        widest as f64 * size * GLYPH_EM,
        lines.len() as f64 * size * LINE_EM,
    )
}

/// A raster picture as the contract picture.
fn to_contract(image: &sx_raster::RgbaImage) -> RgbaImage {
    RgbaImage {
        width: image.width(),
        height: image.height(),
        data: Arc::from(image.data()),
    }
}

/// The part of `image` inside `rect`, clamped to the picture; `None` when nothing is left.
fn crop(image: &sx_raster::RgbaImage, rect: Rect<Physical>) -> Option<RgbaImage> {
    let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
    // Pixel edges of the rectangle, clamped to the picture
    let x0 = (rect.x.round() as i64).clamp(0, iw);
    let y0 = (rect.y.round() as i64).clamp(0, ih);
    let x1 = ((rect.x + rect.width).round() as i64).clamp(0, iw);
    let y1 = ((rect.y + rect.height).round() as i64).clamp(0, ih);
    // An empty intersection has no pixels
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut out = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    // One row at a time
    for row in y0..y1 {
        let start = ((row * iw + x0) * 4) as usize;
        let end = ((row * iw + x1) * 4) as usize;
        out.extend_from_slice(&image.data()[start..end]);
    }
    Some(RgbaImage {
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
        data: out.into(),
    })
}

#[cfg(test)]
#[path = "annotate_tests.rs"]
mod tests;
