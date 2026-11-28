//! The editor core: state, annotation list, selection, tool and style, history and options changes.
//!
//! Original: `EditorCore` of the Avalonia editor. Ported from: `$TS packages/core/src/features/editor/editor-core.ts`.
//! The pointer state machine, crop and cut-out, image operations and keys are in the child modules; the host talks to the core
//! through plain method calls and drains [`EditorEvent`]s with [`EditorCore::take_events`].

mod crop;
mod keys;
mod ops;
mod pointer;

use crate::events::{EditorEvent, KeyModifiers};
use crate::handles::{CropHandle, Handle, HandleKind, RectXywh, get_handles};
use crate::history::{EditorHistory, HistoryHost, Memento};
use crate::options::ImageEditorOptions;
use crate::session::{RecentFiles, add_recent_image_file, remove_recent_image_file};
use crate::style::{EditorStyle, clamp_effect_strength, load_style_for_tool, max_effect_strength};
use crate::tool_options::{StylePatch, apply_style_to_annotation, option_tool_for, save_style_for_tool};
use crate::tools::{EditorTool, ToolbarItem, create_default_toolbar, tool_of_annotation};
use std::sync::Arc;
use sx_annotations::{
    Annotation, BALLOON_TEXT_PADDING, CursorType, Kind, Pt, TextMeasurer, balloon_default_tail_point,
    balloon_has_tail_point, bounds_height, bounds_width, clone_annotation, get_bounds, hit_test, move_by, pt,
    text_box_around, text_inset, text_origin_of,
};
use sx_effects::{EffectCatalog, EffectContext, apply_effect, effect_catalog};
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// Original: `EditorInputController.MinShapeSize`: a drag below this in both directions creates nothing.
pub const MIN_SHAPE_SIZE: f64 = 5.0;

/// The font a text is measured in.
#[derive(Debug, Clone, PartialEq)]
pub struct TextFont {
    /// Family name.
    pub family: String,
    /// Size in pixels.
    pub size: f64,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
}

/// Size (width, height) of a text's glyphs in a font, measured by the host; with `Some(max_width)` the lines wrap at that width.
pub type TextBoxMeasurer = Box<dyn Fn(&str, &TextFont, Option<f64>) -> (f64, f64)>;
/// Decides whether a hotkey text (`Ctrl+B`) matches a key name and the held modifiers (`sx_hotkeys_model::hotkey_matches` in the host).
pub type HotkeyMatcher = Box<dyn Fn(&str, &str, KeyModifiers) -> bool>;
/// The pixels of a cursor type (Windows cursors in the original); without a provider the cursor tool draws nothing.
pub type CursorImageProvider = Box<dyn Fn(CursorType) -> Option<RgbaImage>>;
/// Makes annotation ids.
pub type IdGenerator = Box<dyn FnMut() -> String>;

/// The cut-out strip being drawn, and its direction once the pointer moved far enough (`Some(true)` = vertical).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutOutOverlay {
    /// The strip in canvas pixels.
    pub rect: RectXywh,
    /// Direction, undecided while the pointer is close to the start.
    pub vertical: Option<bool>,
}

/// What the pointer is doing between press and release.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // one short-lived value per drag; boxing would only add indirection
enum Interaction {
    /// Nothing.
    None,
    /// An annotation is being created.
    Draw {
        annotation: Annotation,
        start: Pt,
        last: Pt,
        ctrl_held: bool,
        moving_shape: bool,
        cut_out_vertical: Option<bool>,
    },
    /// The selected annotation is being moved.
    Drag { last: Pt },
    /// A handle of the selection is being dragged.
    Handle { handle: HandleKind, last: Pt },
    /// A crop handle (or the region) is being dragged.
    CropDrag {
        tag: CropHandle,
        start: Pt,
        rect: RectXywh,
    },
    /// A crop region is being drawn.
    CropDraw { start: Pt },
}

/// One saved editor state (the payload of a history memento).
#[derive(Debug, Clone)]
pub struct EditorSnapshot {
    /// The annotation list.
    annotations: Vec<Annotation>,
    /// The selected annotation.
    selected: Option<String>,
    /// The picture, for canvas mementos.
    image: Option<Arc<RgbaImage>>,
}

/// The editor state machine.
pub struct EditorCore {
    /// Notifications waiting for the host.
    events: Vec<EditorEvent>,
    /// The base picture.
    image: Option<Arc<RgbaImage>>,
    /// The annotations in drawing order.
    annotations: Vec<Annotation>,
    /// The selected annotation.
    selected_id: Option<String>,
    /// The text or balloon whose text box is open; its text is drawn by the box, not the canvas.
    editing_text_id: Option<String>,
    /// Sizes a text in a font (the host measures, as the original's text box did).
    text_measurer: Option<TextBoxMeasurer>,
    /// The active tool.
    tool: EditorTool,
    /// The style of new annotations.
    style: EditorStyle,
    /// The saved tool options.
    options: ImageEditorOptions,
    /// The toolbar items in order.
    toolbar: Vec<ToolbarItem>,
    /// The pointer gesture in progress.
    interaction: Interaction,
    /// The crop region while a crop session or drag is on.
    crop_region: Option<RectXywh>,
    /// An unconfirmed crop session is open.
    crop_is_active: bool,
    /// The cut-out strip being drawn.
    cut_out_region: Option<CutOutOverlay>,
    /// Ids made by the default generator.
    id_counter: u64,
    /// The start value of the step counter.
    start_number: i32,
    /// Original: `EditorCore.NumberCounter`: the number the next step gets.
    number_counter: i32,
    /// The view zoom (kept for the host).
    pub zoom: f64,
    /// Undo and redo.
    history: EditorHistory<EditorSnapshot>,
    /// Makes annotation ids; the default counts `annotation-N`.
    new_id: Option<IdGenerator>,
    /// Text metrics for the step number radius.
    env: Option<Box<dyn TextMeasurer>>,
    /// Pixels of cursors.
    cursor_image: Option<CursorImageProvider>,
    /// The effect catalog behind the image operations (the global one when `None`).
    catalog: Option<Arc<EffectCatalog>>,
    /// Context for the effects behind the image operations.
    effect_context: EffectContext,
    /// Matches toolbar hotkeys.
    hotkey_matcher: HotkeyMatcher,
    /// The Background panel's output ratio: a view setting, not stored in the options.
    background_ratio: String,
}

impl std::fmt::Debug for EditorCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The callbacks cannot be printed: show the observable state
        f.debug_struct("EditorCore")
            .field("tool", &self.tool)
            .field("annotations", &self.annotations.len())
            .field("selected", &self.selected_id)
            .finish_non_exhaustive()
    }
}

impl HistoryHost<EditorSnapshot> for EditorCore {
    fn snapshot_annotations(&self, exclude: Option<&str>) -> Memento<EditorSnapshot> {
        Memento {
            state: EditorSnapshot {
                // The one being added is left out
                annotations: self
                    .annotations
                    .iter()
                    .filter(|a| Some(a.id.as_str()) != exclude)
                    .cloned()
                    .collect(),
                selected: self.selected_id.clone(),
                image: None,
            },
            has_image: false,
        }
    }

    fn snapshot_canvas(&self) -> Memento<EditorSnapshot> {
        let mut memento = self.snapshot_annotations(None);
        memento.state.image.clone_from(&self.image);
        memento.has_image = self.image.is_some();
        memento
    }

    /// Original: `RestoreState`: the annotation list, the picture when the memento carries one, and the selection by id.
    fn restore(&mut self, memento: &Memento<EditorSnapshot>) {
        self.annotations.clone_from(&memento.state.annotations);
        // A canvas memento brings the picture back
        if let Some(image) = &memento.state.image {
            self.image = Some(Arc::clone(image));
            self.emit(EditorEvent::ImageChanged);
        }
        // The selection survives only when its annotation is still there
        self.selected_id = memento
            .state
            .selected
            .clone()
            .filter(|id| self.annotations.iter().any(|a| &a.id == id));
        self.recalculate_number_counter();
        self.invalidate();
        self.emit(EditorEvent::AnnotationsRestored);
    }
}

impl EditorCore {
    /// An editor with the saved tool options and no picture.
    #[must_use]
    pub fn new(options: ImageEditorOptions) -> Self {
        let mut options = options;
        // Settings saved with the original's untouched shadow values move to the subtler defaults; any value the user changed is kept
        if (
            options.shadow_blur_radius,
            options.shadow_opacity,
            options.shadow_offset_x,
            options.shadow_offset_y,
        ) == crate::options::LEGACY_SHADOW
        {
            options.shadow_blur_radius = crate::options::DEFAULT_SHADOW_BLUR_RADIUS;
            options.shadow_opacity = crate::options::DEFAULT_SHADOW_OPACITY;
            options.shadow_offset_x = crate::options::DEFAULT_SHADOW_OFFSET_X;
            options.shadow_offset_y = crate::options::DEFAULT_SHADOW_OFFSET_Y;
        }
        let style = load_style_for_tool(&EditorStyle::default(), EditorTool::Select, &options);
        Self {
            events: Vec::new(),
            image: None,
            annotations: Vec::new(),
            selected_id: None,
            editing_text_id: None,
            text_measurer: None,
            tool: EditorTool::Select,
            style,
            options,
            toolbar: create_default_toolbar(),
            interaction: Interaction::None,
            crop_region: None,
            crop_is_active: false,
            cut_out_region: None,
            id_counter: 0,
            start_number: 1,
            number_counter: 1,
            zoom: 1.0,
            history: EditorHistory::new(),
            new_id: None,
            env: None,
            cursor_image: None,
            catalog: None,
            effect_context: EffectContext::new(false),
            // Without a host matcher no hotkey matches
            hotkey_matcher: Box::new(|_, _, _| false),
            background_ratio: "Auto".to_string(),
        }
    }

    // ── Host hooks ──────────────────────────────────────────────────────────────────────────────────────────────
    /// Makes annotation ids (the core makes none itself otherwise: it counts `annotation-N`).
    pub fn set_id_generator(&mut self, generator: IdGenerator) {
        self.new_id = Some(generator);
    }

    /// Text metrics for the step number radius.
    pub fn set_env(&mut self, env: Option<Box<dyn TextMeasurer>>) {
        self.env = env;
    }

    /// The host's text measurer: a Text whose font or thickness changes is refitted so its box holds the text.
    pub fn set_text_measurer(&mut self, measurer: Option<TextBoxMeasurer>) {
        self.text_measurer = measurer;
    }

    /// The hotkey matcher of the toolbar items.
    pub fn set_hotkey_matcher(&mut self, matcher: HotkeyMatcher) {
        self.hotkey_matcher = matcher;
    }

    /// Supplies the pixels of the cursor types.
    pub fn set_cursor_image(&mut self, provider: Option<CursorImageProvider>) {
        self.cursor_image = provider;
    }

    /// The catalog the image operations run their effects from (the global catalog by default).
    pub fn set_effect_catalog(&mut self, catalog: Option<Arc<EffectCatalog>>) {
        self.catalog = catalog;
    }

    /// The context of the effects behind the image operations.
    pub fn set_effect_context(&mut self, context: EffectContext) {
        self.effect_context = context;
    }

    /// The next annotation id.
    fn next_id(&mut self) -> String {
        // The host's generator wins
        if let Some(generator) = &mut self.new_id {
            return generator();
        }
        self.id_counter += 1;
        format!("annotation-{}", self.id_counter)
    }

    /// The text metrics as the annotation functions take them.
    fn env(&self) -> Option<&dyn TextMeasurer> {
        self.env.as_deref()
    }

    // ── Events ──────────────────────────────────────────────────────────────────────────────────────────────────
    /// Queues an event.
    fn emit(&mut self, event: EditorEvent) {
        self.events.push(event);
    }

    /// Asks for a redraw (consecutive requests collapse into one).
    fn invalidate(&mut self) {
        // The host redraws once for a run of requests
        if self.events.last() != Some(&EditorEvent::Invalidate) {
            self.events.push(EditorEvent::Invalidate);
        }
    }

    /// Takes the queued events, oldest first.
    pub fn take_events(&mut self) -> Vec<EditorEvent> {
        std::mem::take(&mut self.events)
    }

    // ── Read access ─────────────────────────────────────────────────────────────────────────────────────────────
    /// The base picture.
    #[must_use]
    pub fn source_image(&self) -> Option<&RgbaImage> {
        self.image.as_deref()
    }

    /// The base picture, shared (the e2e probe keeps it without copying).
    #[must_use]
    pub fn source_image_shared(&self) -> Option<Arc<RgbaImage>> {
        self.image.clone()
    }

    /// Mementos waiting for undo.
    #[must_use]
    pub fn undo_count(&self) -> usize {
        self.history.undo_count()
    }

    /// Mementos waiting for redo.
    #[must_use]
    pub fn redo_count(&self) -> usize {
        self.history.redo_count()
    }

    /// Width and height of the picture (0 x 0 without one).
    #[must_use]
    pub fn canvas_size(&self) -> (u32, u32) {
        self.image.as_ref().map_or((0, 0), |i| (i.width(), i.height()))
    }

    /// Canvas size as floats.
    fn canvas_size_f64(&self) -> (f64, f64) {
        let (w, h) = self.canvas_size();
        (f64::from(w), f64::from(h))
    }

    /// The annotations in drawing order.
    #[must_use]
    pub fn annotations(&self) -> &[Annotation] {
        &self.annotations
    }

    /// The annotation being drawn right now (not yet in the list), for a live preview.
    #[must_use]
    pub fn drawing_annotation(&self) -> Option<&Annotation> {
        // Only a draw gesture has one
        match &self.interaction {
            Interaction::Draw { annotation, .. } => Some(annotation),
            _ => None,
        }
    }

    /// The selected annotation.
    #[must_use]
    pub fn selected_annotation(&self) -> Option<&Annotation> {
        let id = self.selected_id.as_deref()?;
        self.annotations.iter().find(|a| a.id == id)
    }

    /// The active tool.
    #[must_use]
    pub const fn active_tool(&self) -> EditorTool {
        self.tool
    }

    /// The style of new annotations.
    #[must_use]
    pub const fn style(&self) -> &EditorStyle {
        &self.style
    }

    /// The saved tool options.
    #[must_use]
    pub const fn tool_options(&self) -> &ImageEditorOptions {
        &self.options
    }

    /// Undo is possible.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Redo is possible.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// The crop region while a crop session or drag is on (canvas pixels).
    #[must_use]
    pub const fn crop_overlay(&self) -> Option<RectXywh> {
        self.crop_region
    }

    /// An unconfirmed crop session is open.
    #[must_use]
    pub const fn is_crop_active(&self) -> bool {
        self.crop_is_active
    }

    /// The cut-out strip being drawn.
    #[must_use]
    pub const fn cut_out_overlay(&self) -> Option<CutOutOverlay> {
        self.cut_out_region
    }

    /// The step number the next step gets.
    #[must_use]
    pub const fn number_counter(&self) -> i32 {
        self.number_counter
    }

    /// True while the pointer is drawing, dragging or resizing (the host should not start other gestures).
    #[must_use]
    pub const fn is_interacting(&self) -> bool {
        !matches!(self.interaction, Interaction::None)
    }

    /// Handles of the selected annotation (empty when nothing is selected).
    #[must_use]
    pub fn selection_handles(&self) -> Vec<Handle> {
        self.selected_annotation()
            .map_or_else(Vec::new, |a| get_handles(a, self.env()))
    }

    /// Annotations plus the one being drawn, in drawing order; the text of an open text box is left out.
    #[must_use]
    pub fn render_list(&self) -> Vec<Annotation> {
        let mut list: Vec<Annotation> = Vec::with_capacity(self.annotations.len() + 1);
        // One entry per annotation, minus the text hidden by its open box
        for a in &self.annotations {
            list.extend(self.without_edited_text(a));
        }
        // The annotation being drawn is last
        if let Some(drawing) = self.drawing_annotation() {
            list.push(drawing.clone());
        }
        list
    }

    /// One annotation as drawn while a text box is open: the edited text is left out, the edited balloon keeps only its body.
    fn without_edited_text(&self, a: &Annotation) -> Vec<Annotation> {
        // Every other annotation is drawn as it is
        if self.editing_text_id.as_deref() != Some(a.id.as_str()) {
            return vec![a.clone()];
        }
        // Editing text: the box is drawn by the editor, not the annotation
        match &a.kind {
            // A text is fully replaced by its box
            Kind::Text { .. } => Vec::new(),
            // A balloon keeps its shape and tail
            Kind::SpeechBalloon { .. } => {
                let mut body = a.clone();
                set_text(&mut body, "");
                vec![body]
            }
            _ => vec![a.clone()],
        }
    }

    /// Marks the text or balloon whose text box the host opened (`None` when it closes).
    pub fn set_editing_text(&mut self, id: Option<&str>) {
        // Nothing changes: no redraw
        if self.editing_text_id.as_deref() == id {
            return;
        }
        self.editing_text_id = id.map(str::to_string);
        self.invalidate();
    }

    /// The part of the picture that differs between two render lists, measured with this editor's text metrics.
    #[must_use]
    pub fn changed_region(
        &self,
        previous: &[Annotation],
        next: &[Annotation],
    ) -> Option<sx_annotations::Region> {
        sx_annotations::changed_paint_region(previous, next, self.env())
    }

    // ── Loading ─────────────────────────────────────────────────────────────────────────────────────────────────
    /// Original: `LoadImage`: a new picture clears the annotations and the history.
    pub fn load_image(&mut self, image: RgbaImage) {
        self.image = Some(Arc::new(image));
        self.clear_all(true);
        self.invalidate();
    }

    /// Original: `UpdateSourceImage`: swaps the picture without touching annotations or history.
    pub fn update_source_image(&mut self, image: RgbaImage) {
        self.image = Some(Arc::new(image));
        self.invalidate();
        self.emit(EditorEvent::ImageChanged);
    }

    /// Original: `ClearAll`.
    pub fn clear_all(&mut self, reset_history: bool) {
        // Keeping the history: the cleared list can be undone
        if !reset_history {
            self.record_annotations();
        }
        self.annotations.clear();
        // A reset also forgets undo and redo
        if reset_history {
            self.history.clear();
        }
        self.interaction = Interaction::None;
        self.selected_id = None;
        self.number_counter = self.start_number;
        self.invalidate();
        self.emit(EditorEvent::HistoryChanged);
    }

    /// The start value of the step counter (1..10) (Original: `StepStartNumber`).
    pub fn set_step_start_number(&mut self, value: i32) {
        self.start_number = value.clamp(1, 10);
        self.number_counter = self.start_number;
    }

    /// Releases the picture and the history.
    pub fn dispose(&mut self) {
        self.history.clear();
        self.annotations.clear();
        self.image = None;
    }

    /// Ends a gesture in progress without committing it (a second finger touched down: the drawing was a pinch).
    pub fn cancel_interaction(&mut self) {
        // Nothing in progress
        if matches!(self.interaction, Interaction::None) {
            return;
        }
        self.interaction = Interaction::None;
        // An open crop session keeps its region, a half-drawn one goes
        if !self.crop_is_active {
            self.crop_region = None;
        }
        self.cut_out_region = None;
        self.invalidate();
    }

    // ── Tool and style ──────────────────────────────────────────────────────────────────────────────────────────
    /// Switches the tool; the style takes the saved options of the tool.
    pub fn set_active_tool(&mut self, tool: EditorTool) {
        // Leaving the crop tool drops an unconfirmed crop region
        if self.tool == EditorTool::Crop && tool != EditorTool::Crop {
            self.cancel_crop();
        }
        self.tool = tool;
        self.style = load_style_for_tool(&self.style, tool, &self.options);
        self.emit(EditorEvent::ToolChanged(tool));
        self.invalidate();
    }

    /// Original: `GetEffectiveStrengthTool`: with the Select tool the selected annotation decides.
    fn effective_strength_tool(&self) -> EditorTool {
        match (self.tool, self.selected_annotation()) {
            (EditorTool::Select, Some(a)) => tool_of_annotation(a.annotation_type()),
            (tool, _) => tool,
        }
    }

    /// The largest effect strength of the effective tool.
    #[must_use]
    pub fn effect_strength_maximum(&self) -> f64 {
        max_effect_strength(self.effective_strength_tool())
    }

    /// Sets style values (the strength is clamped to its tool's range).
    pub fn set_style(&mut self, patch: &StylePatch) {
        let mut patch = patch.clone();
        // The strength stays inside the range of the tool in effect
        if let Some(strength) = patch.effect_strength {
            patch.effect_strength = Some(clamp_effect_strength(self.effective_strength_tool(), strength));
        }
        patch.apply_to(&mut self.style);
    }

    /// A change made in the tool options bar: updates the style, the selected annotation (without a history entry, like the
    /// original) and the saved options of the tool, then tells the host to persist them.
    pub fn change_style(&mut self, patch: &StylePatch) {
        self.set_style(patch);
        let selected = self.selected_annotation().cloned();
        // The selected annotation takes the change too
        if let Some(selected) = &selected {
            let changed = self.refit_text(selected, &apply_style_to_annotation(selected, patch));
            self.replace_with(changed);
        }
        // The options of the tool in use (the selected annotation's tool with the Select tool) are saved
        let tool = option_tool_for(self.tool, selected.as_ref());
        self.options = save_style_for_tool(&self.options, tool, &self.style);
        self.emit_options();
        self.invalidate();
    }

    /// Announces the saved options.
    fn emit_options(&mut self) {
        let options = Box::new(self.options.clone());
        self.emit(EditorEvent::ToolOptionsChanged(options));
    }

    /// The shadow popup: colour, blur, opacity and offset of new and selected annotations.
    pub fn change_shadow(&mut self, patch: &ShadowPatch) {
        // Each set field goes to the saved options
        // Colour only when the popup changed it
        if let Some(v) = &patch.color {
            self.options.shadow_color_hex.clone_from(v);
        }
        // Blur radius only when the popup changed it
        if let Some(v) = patch.blur_radius {
            self.options.shadow_blur_radius = v;
        }
        // Opacity only when the popup changed it
        if let Some(v) = patch.opacity {
            self.options.shadow_opacity = v;
        }
        // Horizontal offset only when the popup changed it
        if let Some(v) = patch.offset_x {
            self.options.shadow_offset_x = v;
        }
        // Vertical offset only when the popup changed it
        if let Some(v) = patch.offset_y {
            self.options.shadow_offset_y = v;
        }
        // The selected annotation takes the change too
        if let Some(mut selected) = self.selected_annotation().cloned() {
            // Colour only when changed, so the other shadow fields stay as they were
            if let Some(v) = &patch.color {
                selected.shadow_color.clone_from(v);
            }
            // Blur radius only when changed
            if let Some(v) = patch.blur_radius {
                selected.shadow_blur_radius = v;
            }
            // Opacity only when changed
            if let Some(v) = patch.opacity {
                selected.shadow_opacity = v;
            }
            // Horizontal offset only when changed
            if let Some(v) = patch.offset_x {
                selected.shadow_offset_x = v;
            }
            // Vertical offset only when changed
            if let Some(v) = patch.offset_y {
                selected.shadow_offset_y = v;
            }
            self.replace_with(selected);
        }
        self.emit_options();
        self.invalidate();
    }

    /// Replaces all saved options (the host loaded them).
    pub fn set_tool_options(&mut self, options: ImageEditorOptions) {
        self.options = options;
    }

    /// The Background panel's output ratio (Auto, 1:1, 4:3, …).
    #[must_use]
    pub fn background_ratio(&self) -> &str {
        &self.background_ratio
    }

    /// A change in the Background panel: the matching option keys are saved; the ratio is kept in the editor only.
    pub fn change_background(&mut self, patch: &BackgroundPatch) {
        // Borrow the options once; the ratio below lives outside them
        let o = &mut self.options;
        // Each set field goes to its option key
        // Margin only when the panel changed it
        if let Some(v) = patch.margin {
            o.background_margin = v;
        }
        // Padding only when changed
        if let Some(v) = patch.padding {
            o.background_padding = v;
        }
        // Smart padding toggle only when changed
        if let Some(v) = patch.smart_padding {
            o.background_smart_padding = v;
        }
        // Corner radius only when changed
        if let Some(v) = patch.rounded_corner {
            o.background_rounded_corner = v;
        }
        // Shadow radius only when changed
        if let Some(v) = patch.shadow_radius {
            o.background_shadow_radius = v;
        }
        // Fill type (colour, gradient, image) only when changed
        if let Some(v) = &patch.background_type {
            o.background_type.clone_from(v);
        }
        // First gradient stop only when changed
        if let Some(v) = &patch.gradient_color1_hex {
            o.background_gradient_color1_hex.clone_from(v);
        }
        // Second gradient stop only when changed
        if let Some(v) = &patch.gradient_color2_hex {
            o.background_gradient_color2_hex.clone_from(v);
        }
        // Solid fill colour only when changed
        if let Some(v) = &patch.color_hex {
            o.background_color_hex.clone_from(v);
        }
        // Background image path only when changed
        if let Some(v) = &patch.image_path {
            o.background_image_path.clone_from(v);
        }
        // The ratio is not a stored option
        if let Some(v) = &patch.output_ratio {
            self.background_ratio.clone_from(v);
        }
        self.emit_options();
        self.invalidate();
    }

    /// Recent and favourite effects change in the effect browser; the options are saved like any other tool option.
    pub fn change_effect_lists(&mut self, recent: Option<Vec<String>>, favorites: Option<Vec<String>>) {
        // Each list that came replaces the saved one
        if let Some(list) = recent {
            self.options.recent_effects = list;
        }
        // Favourites are replaced independently of recents
        if let Some(list) = favorites {
            self.options.favorite_effects = list;
        }
        self.emit_options();
    }

    /// The recent-files list of the options in the shape the session helpers take.
    fn recent_files(&self) -> RecentFiles {
        RecentFiles {
            files: self.options.recent_image_files.clone(),
            max: self.options.max_recent_image_files,
        }
    }

    /// A picture opened from a file joins the start screen's recent list (saved with the options).
    pub fn add_recent_image_file(&mut self, path: &str) {
        let next = add_recent_image_file(&self.recent_files(), path);
        // Unchanged (no path): nothing to save
        if next.files == self.options.recent_image_files {
            return;
        }
        self.options.recent_image_files = next.files;
        self.emit_options();
    }

    /// A recent file that no longer exists leaves the list (saved with the options).
    pub fn remove_recent_image_file(&mut self, path: &str) {
        let next = remove_recent_image_file(&self.recent_files(), path);
        // Not in the list: nothing to save
        if next.files == self.options.recent_image_files {
            return;
        }
        self.options.recent_image_files = next.files;
        self.emit_options();
    }

    /// The toolbar items in order (visible or not).
    #[must_use]
    pub fn toolbar_items(&self) -> &[ToolbarItem] {
        &self.toolbar
    }

    /// Replaces the toolbar.
    pub fn set_toolbar(&mut self, items: Vec<ToolbarItem>) {
        self.toolbar = items;
    }

    // ── History ─────────────────────────────────────────────────────────────────────────────────────────────────
    /// Runs `f` with the history taken out of the editor, so the history can borrow the editor as its host.
    fn with_history<R>(&mut self, f: impl FnOnce(&mut EditorHistory<EditorSnapshot>, &mut Self) -> R) -> R {
        let mut history = std::mem::take(&mut self.history);
        let result = f(&mut history, self);
        self.history = history;
        result
    }

    /// Original: `CreateAnnotationsMemento`: the state before an annotation change.
    fn record_annotations(&mut self) {
        self.with_history(|h, core| h.create_annotations_memento(&*core, None));
    }

    /// Original: `CreateCanvasMemento`: the state before a destructive image operation.
    fn record_canvas(&mut self) {
        self.with_history(|h, core| h.create_canvas_memento(&*core));
    }

    /// Original: `MainViewModel.RecalculateNumberCounter`: one above the highest step number, at least the start number.
    pub fn recalculate_number_counter(&mut self) {
        let mut max = 0;
        // The highest step number in use
        for a in &self.annotations {
            // Only step-number annotations take part in the count
            if let Kind::Number { number, .. } = &a.kind {
                max = max.max(*number);
            }
        }
        self.number_counter = (max + 1).max(self.start_number);
    }

    /// Undoes the last operation.
    pub fn undo(&mut self) {
        self.with_history(|h, core| h.undo(core));
        self.emit(EditorEvent::HistoryChanged);
    }

    /// Redoes the last undone operation.
    pub fn redo(&mut self) {
        self.with_history(|h, core| h.redo(core));
        self.emit(EditorEvent::HistoryChanged);
    }

    // ── Annotation list operations ──────────────────────────────────────────────────────────────────────────────
    /// Replaces the annotation with the same id.
    fn replace_with(&mut self, next: Annotation) {
        // The one with the id is swapped, the rest stay
        if let Some(slot) = self.annotations.iter_mut().find(|a| a.id == next.id) {
            *slot = next;
        }
    }

    /// Applies `update` to the annotation with `id`.
    fn replace(&mut self, id: &str, update: impl FnOnce(&Annotation) -> Annotation) {
        // The one with the id is rebuilt, the rest stay
        if let Some(slot) = self.annotations.iter_mut().find(|a| a.id == id) {
            *slot = update(slot);
        }
    }

    /// Original: `AddAnnotation`: history first (undo returns to the list without it), then add.
    pub fn add_annotation(&mut self, annotation: Annotation) {
        self.record_annotations();
        self.annotations.push(annotation);
        self.emit(EditorEvent::HistoryChanged);
        self.invalidate();
    }

    /// Original: `RemoveAnnotation`: history first; removing a step renumbers the later steps.
    pub fn remove_annotation(&mut self, id: &str) {
        // Unknown annotation
        let Some(target) = self.annotations.iter().find(|a| a.id == id).cloned() else {
            return;
        };
        self.record_annotations();
        self.annotations.retain(|a| a.id != id);
        // Only a number annotation has a step to close the gap for
        let deleted = match target.kind {
            Kind::Number { number, .. } => Some(number),
            _ => None,
        };
        // Deleting step N lowers every higher step number by one
        if let Some(deleted) = deleted {
            // Walk all annotations so every higher step is shifted
            for a in &mut self.annotations {
                // Only numbers above the deleted one move down
                if let Kind::Number { number, .. } = &mut a.kind
                    && *number > deleted
                {
                    *number -= 1;
                }
            }
        }
        // The selection goes away with its annotation
        if self.selected_id.as_deref() == Some(id) {
            self.set_selected(None);
        }
        self.recalculate_number_counter();
        self.emit(EditorEvent::HistoryChanged);
        self.invalidate();
        // Renumbering needs the host to refresh its views
        if deleted.is_some() {
            self.emit(EditorEvent::AnnotationsRestored);
        }
    }

    /// Removes the selected annotation.
    pub fn delete_selected(&mut self) {
        // Nothing selected
        if let Some(id) = self.selected_id.clone() {
            self.remove_annotation(&id);
        }
    }

    /// Changes properties of an annotation (toolbar edits, text edits). The original records no history for these.
    pub fn update_annotation(&mut self, id: &str, update: impl FnOnce(&Annotation) -> Annotation) {
        self.replace(id, update);
        self.invalidate();
    }

    /// Sets the selection, announcing a real change.
    fn set_selected(&mut self, id: Option<String>) {
        let changed = self.selected_id != id;
        self.selected_id = id;
        // Only a real change notifies
        if changed {
            let selected = self.selected_annotation().cloned();
            self.emit(EditorEvent::SelectionChanged(selected));
        }
    }

    /// Selects an annotation (or nothing).
    pub fn select(&mut self, id: Option<&str>) {
        self.set_selected(id.map(str::to_string));
        self.invalidate();
    }

    /// Clears the selection.
    pub fn deselect(&mut self) {
        self.select(None);
    }

    /// Original: `DuplicateSelectedAnnotation`: a deep copy moved by 20 px, added with history and selected.
    pub fn duplicate_selected(&mut self) -> Option<Annotation> {
        // Nothing selected
        let selected = self.selected_annotation()?.clone();
        let mut copy = move_by(&clone_annotation(&selected), 20.0, 20.0);
        copy.id = self.next_id();
        self.add_annotation(copy.clone());
        self.set_selected(Some(copy.id.clone()));
        Some(copy)
    }

    /// Original: `MoveSelectedShape` (arrow keys): no history, like drag moves.
    pub fn nudge_selected(&mut self, dx: f64, dy: f64) {
        // Nothing selected
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        self.replace(&id, |a| move_by(a, dx, dy));
        self.invalidate();
    }

    /// Z order: the list order is the drawing order (Original: `MoveSelectedAnnotation`).
    fn move_selected_to(&mut self, target: usize) {
        // Out of range, or no selection
        let Some(selected) = self.selected_annotation().cloned() else {
            return;
        };
        // A target past the end is not a valid slot
        if target >= self.annotations.len() {
            // Nothing to move
            return;
        }
        // Already there
        let Some(index) = self.annotations.iter().position(|a| a.id == selected.id) else {
            return;
        };
        // Moving onto its own slot changes nothing, so skip the undo record
        if index == target {
            // Nothing to move
            return;
        }
        self.record_annotations();
        self.annotations.remove(index);
        self.annotations.insert(target, selected);
        self.emit(EditorEvent::AnnotationOrderChanged);
        self.emit(EditorEvent::HistoryChanged);
        self.invalidate();
    }

    /// The list index of the selection.
    fn selected_index(&self) -> Option<usize> {
        self.annotations
            .iter()
            .position(|a| Some(&a.id) == self.selected_id.as_ref())
    }

    /// Moves the selection to the top of the stack.
    pub fn bring_to_front(&mut self) {
        self.move_selected_to(self.annotations.len().saturating_sub(1));
    }

    /// Moves the selection to the bottom of the stack.
    pub fn send_to_back(&mut self) {
        self.move_selected_to(0);
    }

    /// Moves the selection one step up.
    pub fn bring_forward(&mut self) {
        // Needs a selection
        if let Some(index) = self.selected_index() {
            self.move_selected_to(index + 1);
        }
    }

    /// Moves the selection one step down.
    pub fn send_backward(&mut self) {
        // Needs a selection, and not the bottom
        if let Some(index) = self.selected_index().and_then(|i| i.checked_sub(1)) {
            self.move_selected_to(index);
        }
    }

    // ── Hit testing ─────────────────────────────────────────────────────────────────────────────────────────────
    /// Topmost annotation under the point (the list is drawn first to last).
    #[must_use]
    pub fn hit_test_annotation(&self, point: Pt, tolerance: f64) -> Option<&Annotation> {
        // Test from the top of the stack down
        self.annotations
            .iter()
            .rev()
            .find(|a| hit_test(a, point, tolerance, self.env()))
    }

    /// Original: `SampleCanvasColor`: `#RRGGBB` of the pixel (the first pixel when the point is outside).
    #[must_use]
    pub fn sample_canvas_color(&self, point: Pt) -> Option<String> {
        // No picture to sample
        let image = self.image.as_ref()?;
        let (w, h) = (f64::from(image.width()), f64::from(image.height()));
        let (rx, ry) = (point.x.round(), point.y.round());
        // Outside the picture the top-left pixel is used
        let (x, y) = if rx < 0.0 || ry < 0.0 || rx >= w || ry >= h {
            (0, 0)
        } else {
            (rx as usize, ry as usize)
        };
        let i = (y * image.width() as usize + x) * 4;
        let data = image.data();
        Some(format!(
            "#{:02X}{:02X}{:02X}",
            data.get(i).copied().unwrap_or(0),
            data.get(i + 1).copied().unwrap_or(0),
            data.get(i + 2).copied().unwrap_or(0)
        ))
    }

    // ── Text boxes ──────────────────────────────────────────────────────────────────────────────────────────────
    /// The measured size of a text annotation's glyphs in its font.
    fn measure(&self, a: &Annotation, text: &str, max_width: Option<f64>) -> Option<(f64, f64)> {
        let measurer = self.text_measurer.as_ref()?;
        let font = text_font_of(a)?;
        Some(measurer(text, &font, max_width))
    }

    /// `after` (a restyled `before`) with its box refitted around the same glyph origin when it is a Text whose size can change.
    fn refit_text(&self, before: &Annotation, after: &Annotation) -> Annotation {
        // A balloon grows taller when its restyled text no longer fits
        if matches!(after.kind, Kind::SpeechBalloon { .. }) {
            return self.grow_balloon(after);
        }
        // Only text boxes follow their content; without a measurer the box is kept
        let (
            Kind::Text {
                text: before_text, ..
            },
            Kind::Text { text: after_text, .. },
        ) = (&before.kind, &after.kind)
        else {
            // Only text-to-text pairs can be refitted; anything else is returned as it is
            return after.clone();
        };
        let before_box = get_bounds(before, None);
        let inner_width = bounds_width(&before_box) - text_inset(before.stroke_width) * 2.0;
        // Without a measurer there is no way to size the text
        let (Some(unwrapped), true) = (
            self.measure(before, before_text, None),
            self.text_measurer.is_some(),
        ) else {
            // Keep the annotation as it is
            return after.clone();
        };
        // A box narrower than its own text was made narrower on purpose: it keeps its width and the text wraps inside it
        let wrap = if inner_width + 1.0 < unwrapped.0 {
            Some(inner_width.max(1.0))
        } else {
            None
        };
        // The new text could not be measured, so keep the annotation unchanged
        let Some(measured) = self.measure(after, after_text, wrap) else {
            // Nothing to refit with
            return after.clone();
        };
        let size = wrap.map_or(measured, |w| (w, measured.1));
        // The glyphs stay where they were (origin from the old inset); the new thickness sets the new inset
        let (start, end) = text_box_around(text_origin_of(before), size.0, size.1, after.stroke_width);
        let mut refitted = after.clone();
        refitted.start_point = start;
        refitted.end_point = end;
        refitted
    }

    /// A balloon whose text wraps to more lines than its body holds grows taller (top edge kept) so the whole text stays inside; it
    /// never shrinks, because its size is the user's choice.
    fn grow_balloon(&self, balloon: &Annotation) -> Annotation {
        // Only a balloon has a body to grow
        let Kind::SpeechBalloon { text, .. } = &balloon.kind else {
            // Other kinds stay unchanged
            return balloon.clone();
        };
        // Without text the body keeps its size
        if text.is_empty() {
            return balloon.clone();
        }
        let bounds = get_bounds(balloon, None);
        let inner = (bounds_width(&bounds) - BALLOON_TEXT_PADDING * 2.0).max(1.0);
        // Without a measurer the body keeps its size
        let Some(measured) = self.measure(balloon, text, Some(inner)) else {
            return balloon.clone();
        };
        let needed = measured.1 + BALLOON_TEXT_PADDING * 2.0;
        // The text already fits
        if needed <= bounds_height(&bounds) {
            return balloon.clone();
        }
        let mut grown = balloon.clone();
        grown.start_point = pt(bounds.left, bounds.top);
        grown.end_point = pt(bounds.right, bounds.top + needed);
        grown
    }

    /// After a resize changed a text box's width the text wraps at the new width, so the box's height follows the wrapped lines
    /// (a narrower box gets taller, a wider one shorter). A drag from a top handle keeps the bottom edge, any other keeps the top.
    fn refit_wrapped_text(&mut self, id: &str, previous_width: f64, handle: HandleKind) {
        // Without a measurer the box keeps the height the drag gave it
        if self.text_measurer.is_none() {
            return;
        }
        // The annotation may have been removed meanwhile
        let Some(a) = self.annotations.iter().find(|a| a.id == id).cloned() else {
            // Nothing to refit
            return;
        };
        // The kind decides how the wrapped text is refitted
        let next = match &a.kind {
            // A balloon wraps at its new width and grows to hold the lines
            Kind::SpeechBalloon { .. } => self.grow_balloon(&a),
            Kind::Text { text, .. } => {
                let bounds = get_bounds(&a, None);
                // A drag that only changed the height leaves the box as the user sized it
                if (bounds_width(&bounds) - previous_width).abs() < 0.5 {
                    return;
                }
                let inset = text_inset(a.stroke_width);
                // Without a measurement the text cannot be wrapped
                let Some(size) = self.measure(&a, text, Some((bounds_width(&bounds) - inset * 2.0).max(1.0)))
                else {
                    // Leave the box as it is
                    return;
                };
                let height = size.1 + inset * 2.0;
                // A top handle keeps the bottom edge
                let top = if matches!(
                    handle,
                    HandleKind::TopLeft | HandleKind::TopCenter | HandleKind::TopRight
                ) {
                    bounds.bottom - height
                } else {
                    bounds.top
                };
                let mut refitted = a.clone();
                refitted.start_point = pt(bounds.left, top);
                refitted.end_point = pt(bounds.right, top + height);
                refitted
            }
            // Only text boxes wrap to their width
            _ => return,
        };
        self.replace_with(next);
    }

    /// Whether the selected balloon needs its tail initialised (the original does it when the handles are first shown).
    pub fn ensure_balloon_tail(&mut self) {
        // Only a selected balloon with tails on and no tail point yet
        let Some(selected) = self.selected_annotation().cloned() else {
            return;
        };
        // Tail points only exist on balloons with tails enabled
        if let Kind::SpeechBalloon {
            tail_enabled: true, ..
        } = selected.kind
            && !balloon_has_tail_point(&selected)
        {
            let tail = balloon_default_tail_point(&selected);
            let mut next = selected;
            // Mark the tail as set so it is not reset on the next call
            if let Kind::SpeechBalloon {
                tail_point,
                tail_point_initialized,
                ..
            } = &mut next.kind
            {
                *tail_point = tail;
                *tail_point_initialized = true;
            }
            self.replace_with(next);
        }
    }

    /// Runs an effect of the catalog on a picture.
    fn run_effect(
        &self,
        id: &str,
        values: &Object,
        image: &RgbaImage,
        context: &EffectContext,
    ) -> Option<RgbaImage> {
        let catalog: &EffectCatalog = match &self.catalog {
            Some(own) => own,
            None => effect_catalog(),
        };
        // A failing effect or an unknown id changes nothing
        apply_effect(catalog, id, image, Some(values), context)
            .ok()
            .flatten()
    }

    /// The picture with an effect applied for the live preview: the editor itself is not changed.
    #[must_use]
    pub fn preview_effect_by_id(&self, id: &str, values: &Object) -> Option<RgbaImage> {
        // No picture, nothing to preview
        let image = self.image.as_ref()?;
        let mut context = self.effect_context.clone();
        context.is_preview = true;
        self.run_effect(id, values, image, &context)
    }
}

/// The font of a text or balloon annotation.
fn text_font_of(a: &Annotation) -> Option<TextFont> {
    match &a.kind {
        Kind::Text {
            font_family,
            font_size,
            is_bold,
            is_italic,
            ..
        }
        | Kind::SpeechBalloon {
            font_family,
            font_size,
            is_bold,
            is_italic,
            ..
        } => Some(TextFont {
            family: font_family.clone(),
            size: *font_size,
            bold: *is_bold,
            italic: *is_italic,
        }),
        _ => None,
    }
}

/// Sets the text of a text or balloon annotation.
fn set_text(a: &mut Annotation, value: &str) {
    // Only text-like annotations have text
    if let Kind::Text { text, .. } | Kind::SpeechBalloon { text, .. } = &mut a.kind {
        *text = value.to_string();
    }
}

/// A change in the shadow popup: only the set fields apply.
#[derive(Debug, Clone, Default, PartialEq)]
#[allow(missing_docs)]
pub struct ShadowPatch {
    pub color: Option<String>,
    pub blur_radius: Option<f64>,
    pub opacity: Option<f64>,
    pub offset_x: Option<f64>,
    pub offset_y: Option<f64>,
}

/// A change in the Background panel: only the set fields apply.
#[derive(Debug, Clone, Default, PartialEq)]
#[allow(missing_docs)]
pub struct BackgroundPatch {
    pub margin: Option<f64>,
    pub padding: Option<f64>,
    pub smart_padding: Option<bool>,
    pub rounded_corner: Option<f64>,
    pub shadow_radius: Option<f64>,
    pub background_type: Option<String>,
    pub gradient_color1_hex: Option<String>,
    pub gradient_color2_hex: Option<String>,
    pub color_hex: Option<String>,
    pub image_path: Option<String>,
    pub output_ratio: Option<String>,
}
