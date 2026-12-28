//! The overlay windows: one borderless always-on-top window per display, drawn while the hub holds a request.
//!
//! Original: `RegionCaptureForm` (one form over the virtual screen). Ported from: `$TS` `overlays/overlay-window.ts` (a window
//! per display, placed by the display's own scale) and `region-overlay.tsx` (input to the state machine, effects to the
//! result). The state machine, scene and layout are pure (`crate::overlay`); this only feeds them and paints the result.

use super::input::map_events;
use super::magnifier::MagnifierTexture;
use super::paint::{Surface, render_ops};
use super::toolbar::{ToolbarCommand, ToolbarView, render_toolbar};
use crate::overlay::annotate::{Annotator, TextDraft, active_annotation_tool, toolbar_position};
use crate::overlay::draw::Op;
use crate::overlay::draw::{DrawInput, build_scene};
use crate::overlay::hub::{DisplayView, OverlayHub, Session};
use crate::overlay::layout::{OverlaySpec, pointer_to_virtual, window_rect_points};
use crate::overlay::state::{
    Button, Effect, Event, Mode, OverlayContext, OverlayState, Phase, Pt, WindowHit, initial_state, reduce,
};
use crate::ports::{SelectMode, Selection};
use egui::{
    ColorImage, Context, CursorIcon, Pos2, Sense, TextureHandle, TextureOptions, ViewportBuilder,
    ViewportCommand, ViewportId, pos2, vec2,
};
use std::sync::Arc;
use std::time::Instant;
use sx_geometry::Rect;
use sx_kernel::i18n::I18n;
use sx_shell::escape::{confirm_escape, is_escape_asked};
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::viewport::create_hidden;

/// The a11y id of an overlay window's root (`$TS` `data-testid="s-cap-01"`).
pub const OVERLAY_ROOT_ID: &str = "s-cap-01";

/// The control-protocol name of a display's overlay window.
pub fn window_name(display_id: &str) -> String {
    format!("region-overlay-{display_id}")
}

/// How the question in front of a cancel is drawn.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// One display's window while a request is on screen.
struct DisplayWindow {
    view: DisplayView,
    name: String,
    state: OverlayState,
    context: OverlayContext,
    frame: TextureHandle,
    // The magnifier and the colour info read these (the maths library's own image type)
    pixels: sx_capture_math::RgbaImage,
    magnifier: MagnifierTexture,
    focused: bool,
    // The window's content has been drawn at least once (its creation pass draws nothing: the OS window is made first)
    drawn: bool,
    // Present only for a request that allows annotating (the on-demand part, PS-15)
    annotator: Option<Annotator>,
    // The inline box of the text tool while it is open
    text: Option<TextBox>,
    // Where the toolbar was drawn last frame, so its clicks do not reach the overlay
    toolbar_rect: Option<egui::Rect>,
    // The annotations changed: the frame texture must be redrawn
    dirty: bool,
    // The text lines drawn last frame (the size label, the pointer info), published for the e2e tests
    texts: Vec<String>,
    // The points the OS cursor was warped to, as the hub recorded them
    warps: Vec<Pt>,
}

/// The text being typed into the inline box.
struct TextBox {
    draft: TextDraft,
    value: String,
    focused: bool,
}

/// The request being shown.
struct Shown {
    session: Arc<Session>,
    started: Instant,
    windows: Vec<DisplayWindow>,
    /// The host was told that a window's content has been drawn.
    told: bool,
}

/// Drives the overlay windows from the UI thread.
pub struct OverlayWindows {
    hub: Arc<OverlayHub>,
    shown: Option<Shown>,
    // The names told to the host while the windows were only asked for (F7-02), so the request's own pass does not tell them twice
    announced: Vec<String>,
    on_open: Box<dyn Fn(&str)>,
    on_drawn: Box<dyn Fn()>,
}

impl OverlayWindows {
    /// Windows for `hub`. `on_open` is told every window name when a request's windows are built, before any of them is
    /// drawn; `on_drawn` is told once per request, at the end of the first pass in which a window drew its content (the
    /// overlay's first frame; the pass that creates the OS window draws none).
    pub fn new(hub: Arc<OverlayHub>, on_open: Box<dyn Fn(&str)>, on_drawn: Box<dyn Fn()>) -> Self {
        Self {
            hub,
            shown: None,
            announced: Vec::new(),
            on_open,
            on_drawn,
        }
    }

    /// Whether the windows are wanted now (a grab is in progress or a request is shown): the app asks the UI for them once per
    /// change and draws them only while they are.
    pub fn is_wanted(&self) -> bool {
        self.hub.is_wanted()
    }

    /// Draws the windows of the current request; call once per frame from the root window while they are wanted, and once more
    /// when they no longer are, so the last ones close.
    pub fn show(&mut self, ctx: &Context, look: &Look<'_>) {
        // 1. No request: nothing is drawn and the frames' textures are released; a grab that has started only asks for windows
        let Some(session) = self.hub.session() else {
            return self.render_pending(ctx);
        };
        // 2. A new request replaces what was shown
        if self.shown.as_ref().is_none_or(|s| s.session.id != session.id) {
            self.render_open(ctx, &session);
        }
        // 3. Every display's window, then the first answer wins
        let answer = self.render_windows(ctx, look);
        // The first pass that drew a window's content is the overlay's first frame
        self.announce_drawn();
        // The hub ignores a late or duplicate answer
        if let Some(selection) = answer {
            self.hub.finish(session.id, selection);
        }
    }

    /// Drops the windows of a finished request.
    fn render_idle(&mut self) {
        self.shown = None;
        self.announced.clear();
    }

    /// While the screen is grabbed there are no pictures yet: the windows are made now, hidden and empty, so the pass that
    /// gets the pictures only draws and shows them. Without a grab in progress this is `render_idle`.
    fn render_pending(&mut self, ctx: &Context) {
        // No grab in progress: nothing to make
        let Some(specs) = self.hub.pending() else {
            return self.render_idle();
        };
        // The textures of an earlier request are not needed any more
        self.shown = None;
        let primary = primary_scale(specs.iter());
        // One hidden window per display that is being grabbed
        for spec in &specs {
            let name = window_name(&spec.display_id);
            create_hidden(
                ctx,
                ViewportId::from_hash_of(name.as_str()),
                viewport_builder(&name, spec, primary),
            );
            // The host learns the window's name when it is made, once
            self.announce_name(name);
        }
    }

    /// Builds the windows of a new request and tells the host their names.
    fn render_open(&mut self, ctx: &Context, session: &Arc<Session>) {
        self.shown = Some(build_shown(ctx, session));
        self.announce();
        // What was told while the windows were only asked for is told again for the next request
        self.announced.clear();
    }

    /// Draws every display's window; the first answer of the frame wins.
    fn render_windows(&mut self, ctx: &Context, look: &Look<'_>) -> Option<Option<Selection>> {
        let mut answer: Option<Option<Selection>> = None;
        // Drawing continues only while a request is shown
        if let Some(shown) = self.shown.as_mut() {
            answer = render_shown(ctx, look, shown, &self.hub);
        }
        answer
    }

    /// Tells the host once per request that a window's content has been drawn.
    fn announce_drawn(&mut self) {
        // The first pass in which any window drew its content is the first frame; later passes and requests already told say nothing
        if let Some(shown) = self
            .shown
            .as_mut()
            .filter(|s| !s.told && s.windows.iter().any(|w| w.drawn))
        {
            shown.told = true;
            (self.on_drawn)();
        }
    }

    /// Tells the host the windows' names; the ones it was told when they were asked for are not told again.
    fn announce(&mut self) {
        let names: Vec<String> = self
            .shown
            .iter()
            .flat_map(|shown| shown.windows.iter().map(|w| w.name.clone()))
            .collect();
        // One name per display window
        for name in names {
            self.announce_name(name);
        }
    }

    /// Tells the host one window's name unless it knows it.
    fn announce_name(&mut self, name: String) {
        // Told once per request
        if !self.announced.contains(&name) {
            (self.on_open)(&name);
            self.announced.push(name);
        }
    }
}

/// The result an overlay's effects end the request with: the first complete or cancel, if any.
fn answer_of(effects: &[Effect]) -> Option<Option<Selection>> {
    // Cursor warps are the host's business and end nothing
    effects.iter().find_map(|e| match e {
        Effect::Complete { rect, window_id } => Some(Some(Selection {
            rect: *rect,
            window_id: window_id.clone(),
            annotated: None,
        })),
        Effect::Cancel => Some(None),
        Effect::WarpCursor(_) | Effect::AskCancel => None,
    })
}

/// Moves the OS cursor for a warp effect; other effects need nothing here.
fn render_warp(hub: &OverlayHub, effect: &Effect) {
    // Only the warp effect touches the cursor
    if let Effect::WarpCursor(point) = effect {
        hub.warp_cursor(*point);
    }
}

/// Draws each display's window of the request; the first answer wins.
fn render_shown(
    ctx: &Context,
    look: &Look<'_>,
    shown: &mut Shown,
    hub: &OverlayHub,
) -> Option<Option<Selection>> {
    let now = shown.started.elapsed().as_secs_f64() * 1000.0;
    let mut answer = None;
    // Each display has its own window
    for window in &mut shown.windows {
        window.warps = hub.warps();
        let effects = show_display(ctx, look, window, &shown.session, now);
        // A warp effect moves the OS cursor; the next pointer event updates the selector
        for effect in &effects {
            render_warp(hub, effect);
        }
        answer = answer.or_else(|| finish_with(window, answer_of(&effects)));
    }
    answer
}

/// Attaches the annotated pixels to a completed selection that lies on this window's display.
fn finish_with(window: &DisplayWindow, answer: Option<Option<Selection>>) -> Option<Option<Selection>> {
    // A cancel or no answer carries no pixels
    answer.map(|chosen| chosen.map(|selection| annotate_selection(window, selection)))
}

/// The selection with the annotations drawn into its pixels (or without when nothing was drawn or it spans displays).
fn annotate_selection(window: &DisplayWindow, mut selection: Selection) -> Selection {
    let bounds = window.view.spec.bounds;
    let r = selection.rect;
    // The annotations belong to this display's frame: a rectangle across displays is the plain crop
    let on_display = r.x >= bounds.x
        && r.y >= bounds.y
        && r.x + r.width <= bounds.x + bounds.width
        && r.y + r.height <= bounds.y + bounds.height;
    let local = Rect::new(r.x - bounds.x, r.y - bounds.y, r.width, r.height);
    selection.annotated = window
        .annotator
        .as_ref()
        .filter(|_| on_display)
        .and_then(|a| a.flatten(local));
    selection
}

/// The per-display state of a new request.
fn build_shown(ctx: &Context, session: &Arc<Session>) -> Shown {
    // Per display: the context for the state machine, the frame texture and the pixels the magnifier reads
    let displays: Vec<Rect<sx_geometry::Physical>> = session.displays.iter().map(|d| d.spec.bounds).collect();
    let windows = session
        .displays
        .iter()
        .map(|view| {
            let context = OverlayContext {
                mode: session.mode,
                options: session.options.clone(),
                display_bounds: view.spec.bounds,
                virtual_bounds: session.virtual_bounds,
                displays: displays.clone(),
                windows: session
                    .windows
                    .iter()
                    .map(|w| WindowHit {
                        id: w.id.clone(),
                        bounds: w.bounds,
                    })
                    .collect(),
                cursor_warp: session.cursor_warp,
                render_scaling: view.spec.scale_factor,
                last_region: session.last_region,
            };
            let image = ColorImage::from_rgba_unmultiplied(
                [view.frame.width as usize, view.frame.height as usize],
                &view.frame.data,
            );
            DisplayWindow {
                texts: Vec::new(),
                warps: Vec::new(),
                name: window_name(&view.spec.display_id),
                state: initial_state(0.0, &context),
                frame: ctx.load_texture(
                    format!("sx-region-frame-{}", view.spec.display_id),
                    image,
                    TextureOptions::LINEAR,
                ),
                pixels: sx_capture_math::RgbaImage {
                    width: view.frame.width as usize,
                    height: view.frame.height as usize,
                    data: view.frame.data.to_vec(),
                },
                context,
                view: view.clone(),
                magnifier: MagnifierTexture::default(),
                focused: false,
                drawn: false,
                annotator: session
                    .allow_annotation
                    .then(|| Annotator::new(&view.frame))
                    .flatten(),
                text: None,
                toolbar_rect: None,
                dirty: false,
            }
        })
        .collect();
    Shown {
        session: session.clone(),
        started: Instant::now(),
        windows,
        told: false,
    }
}

/// The scale of the display at the virtual origin (the layout is in its pixels, R5-02), else the first display's.
fn primary_scale<'a>(specs: impl Iterator<Item = &'a OverlaySpec> + Clone) -> f64 {
    specs
        .clone()
        .find(|s| s.bounds.x == 0.0 && s.bounds.y == 0.0)
        .or_else(|| specs.clone().next())
        .map_or(1.0, |s| s.scale_factor)
}

/// The viewport of a display's overlay window; the same for the window made during the grab and the one that draws.
fn viewport_builder(name: &str, spec: &OverlaySpec, primary: f64) -> ViewportBuilder {
    let (x, y, w, h) = window_rect_points(spec, primary);
    ViewportBuilder::default()
        .with_title(name.to_owned())
        .with_position(pos2(x as f32, y as f32))
        .with_inner_size(vec2(w as f32, h as f32))
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(false)
        // A window that is not opaque does not count as covering the main window on macOS, so the main window keeps
        // presenting its frames. An opaque overlay lets the first paint of the covered main window block for a whole
        // second (`nextDrawable`), the UI thread stands still, and the overlay shows an empty board until it ends
        .with_transparent(true)
        .with_always_on_top()
}

/// Places, feeds and paints one display's window; returns what its input asked for.
fn show_display(
    ctx: &Context,
    look: &Look<'_>,
    window: &mut DisplayWindow,
    session: &Session,
    now: f64,
) -> Vec<Effect> {
    let primary = primary_scale(session.displays.iter().map(|d| &d.spec));
    let builder = viewport_builder(&window.name, &window.view.spec, primary);
    let id = ViewportId::from_hash_of(window.name.as_str());
    let mut effects = Vec::new();
    // Created through `show_immediate`: the overlay opens while the main window is hidden (a capture from the tray)
    sx_ui_kit::viewport::show_immediate(ctx, id, builder, |ui, _class| {
        effects = run_frame(ui, look, window, now);
        // The content of this window is on its way to the screen: the creation pass never gets here
        window.drawn = true;
    });
    // The first frame takes the keyboard focus so keys reach the overlay. It is asked after `show_immediate`, which queues the
    // command that shows the window: a window system drops a focus request for a window that is still hidden
    if window.drawn && !window.focused {
        render_focus(ctx, id, window);
    }
    effects
}

/// Asks for the keyboard focus once per window.
fn render_focus(ctx: &Context, id: ViewportId, window: &mut DisplayWindow) {
    ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
    window.focused = true;
}

/// One frame of one window: input, state, annotations, picture.
fn run_frame(ui: &mut egui::Ui, look: &Look<'_>, window: &mut DisplayWindow, now: f64) -> Vec<Effect> {
    let origin = ui.max_rect().min;
    let spec = window.view.spec.clone();
    let raw = ui.input(|i| i.events.clone());
    let asked = is_escape_asked(ui.ctx());
    let is_busy = asked || window.text.is_some();
    // The question, the open text box and the toolbar own the events that are meant for them
    let kept = events_for_overlay(
        &raw,
        is_busy,
        get_blocking_toolbar(window.state.mode, window.toolbar_rect),
    );
    let events = map_events(
        &kept,
        &|p| to_virtual(&spec, origin, p),
        now,
        ui.input(|i| i.modifiers),
    );
    let double = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
    let at = ui.input(|i| i.pointer.latest_pos());
    let mut all = events;
    // A double click carries its own position (not over the toolbar)
    if let (true, Some(p)) = (
        double && !is_busy,
        at.filter(|p| !over_toolbar(window.toolbar_rect, *p)),
    ) {
        all.push(Event::DoubleClick {
            point: to_virtual(&spec, origin, p),
        });
    }
    let mut effects = apply_events(window, &all);
    effects.extend(render_annotation_ui(ui, window));
    refresh_frame(ui.ctx(), window);
    paint_window(ui, window, origin);
    // Escape asks in the window that has the keyboard, over its picture
    let ask = effects.contains(&Effect::AskCancel);
    // Yes ends the request
    if confirm_escape(ui.ctx(), look.theme, look.i18n, ask) {
        effects.push(Effect::Cancel);
    }
    effects
}

/// Whether `p` is on the toolbar drawn last frame.
fn over_toolbar(rect: Option<egui::Rect>, p: Pos2) -> bool {
    rect.is_some_and(|r| r.contains(p))
}

/// The toolbar rectangle that holds pointer buttons back from the overlay: none while a selection is being dragged.
fn get_blocking_toolbar(mode: Mode, toolbar: Option<egui::Rect>) -> Option<egui::Rect> {
    // Ported: $TS `region-overlay.tsx` `passThrough={mode !== "idle"}`. A drag that ends over the bar lets the pointer through,
    // so its release still ends the drag; without this a selection released over the bar is never completed
    if mode != Mode::Idle {
        return None;
    }
    toolbar
}

/// The events the overlay itself sees: none while the text box or the question is open, and no pointer button over the toolbar.
fn events_for_overlay(raw: &[egui::Event], text_open: bool, toolbar: Option<egui::Rect>) -> Vec<egui::Event> {
    // The inline box owns the keyboard and the pointer while it is open
    if text_open {
        return Vec::new();
    }
    // A press or release over the bar belongs to the bar, as the `$TS` bar stops the mouse events
    raw.iter()
        .filter(|e| !matches!(e, egui::Event::PointerButton { pos, .. } if over_toolbar(toolbar, *pos)))
        .cloned()
        .collect()
}

/// The virtual physical point under a window position (points).
fn to_virtual(spec: &OverlaySpec, origin: Pos2, p: Pos2) -> Pt {
    pointer_to_virtual(spec, (f64::from(p.x - origin.x), f64::from(p.y - origin.y)))
}

/// Runs the events through the annotations and the state machine and collects the effects.
fn apply_events(window: &mut DisplayWindow, events: &[Event]) -> Vec<Effect> {
    // Feed each egui event through the state machine and collect its effects
    let mut effects = Vec::new();
    // Events apply in order: a later one sees the state of the earlier ones
    for event in events {
        // A drawing tool takes the left button, Ctrl+Z and the Escape of a shape in progress
        if route_to_annotator(window, event) {
            continue;
        }
        let step = reduce(&window.state, event, &window.context);
        window.state = step.state;
        effects.extend(step.effects);
        // The middle button or an action may switch to annotating: the core must then hold a drawing tool
        if let (Some(a), false) = (window.annotator.as_mut(), window.state.region_tool) {
            a.ensure_drawing_tool();
        }
    }
    effects
}

/// True while a drawing tool owns the left button (annotating is on and the region tool is off).
fn is_drawing(window: &DisplayWindow) -> bool {
    window.annotator.is_some() && !window.state.region_tool
}

/// Display-local pixels of a virtual point.
fn to_local(window: &DisplayWindow, p: Pt) -> sx_annotations::Pt {
    let b = window.view.spec.bounds;
    sx_annotations::Pt {
        x: p.x - b.x,
        y: p.y - b.y,
    }
}

/// Offers `event` to the annotations; true when they used it and the overlay must not.
fn route_to_annotator(window: &mut DisplayWindow, event: &Event) -> bool {
    // Without annotations everything belongs to the overlay
    if window.annotator.is_none() {
        return false;
    }
    let drawing = is_drawing(window);
    // Pointer and key events go to the annotator only while a drawing tool is active
    match event {
        Event::Down {
            button: Button::Left,
            point,
            shift,
            ctrl,
        } if drawing => {
            let local = to_local(window, *point);
            annotate_press(window, local, *shift, *ctrl)
        }
        Event::Up {
            button: Button::Left,
            point,
            shift,
            ctrl,
        } if drawing => {
            let local = to_local(window, *point);
            annotate_release(window, local, *shift, *ctrl)
        }
        Event::Move { point, shift, ctrl } if drawing => {
            let local = to_local(window, *point);
            annotate_drag(window, local, *shift, *ctrl)
        }
        Event::Key { key, phase, ctrl, .. } => annotate_key(window, key, *phase, *ctrl),
        Event::Down { .. }
        | Event::Up { .. }
        | Event::Move { .. }
        | Event::DoubleClick { .. }
        | Event::Wheel { .. } => false,
    }
}

/// A left press starts the shape; the overlay does not see it.
fn annotate_press(window: &mut DisplayWindow, local: sx_annotations::Pt, shift: bool, ctrl: bool) -> bool {
    // Without a frame there is no annotator, so the press is not consumed
    if let Some(a) = window.annotator.as_mut() {
        a.press(local, shift, ctrl);
    }
    window.dirty = true;
    true
}

/// A left release ends the shape; the text tool opens its box now.
fn annotate_release(window: &mut DisplayWindow, local: sx_annotations::Pt, shift: bool, ctrl: bool) -> bool {
    let draft = window
        .annotator
        .as_mut()
        .and_then(|a| a.release(local, shift, ctrl));
    window.text = draft.map(|draft| TextBox {
        draft,
        value: String::new(),
        focused: false,
    });
    window.dirty = true;
    true
}

/// The pointer follows the shape being drawn; the crosshair and magnifier follow it too, so the overlay still sees the move.
fn annotate_drag(window: &mut DisplayWindow, local: sx_annotations::Pt, shift: bool, ctrl: bool) -> bool {
    // Without a frame there is no annotator, so the drag is not consumed
    if let Some(a) = window.annotator.as_mut() {
        a.drag(local, shift, ctrl);
        window.dirty = a.is_interacting() || window.dirty;
    }
    false
}

/// Ctrl+Z undoes the last annotation; Escape first ends a shape in progress.
fn annotate_key(window: &mut DisplayWindow, key: &str, phase: Phase, ctrl: bool) -> bool {
    // no annotator: key is not ours
    let Some(a) = window.annotator.as_mut() else {
        return false; // let the overlay handle it
    };
    let undo = ctrl && phase == Phase::Down && key == "z";
    let cancel = key == "Escape" && phase == Phase::Down && a.cancel_interaction();
    // Undo changes the list
    if undo {
        a.undo();
    }
    window.dirty = window.dirty || undo || cancel;
    undo || cancel
}

/// Draws the toolbar and the text box and turns what was pressed into effects.
fn render_annotation_ui(ui: &mut egui::Ui, window: &mut DisplayWindow) -> Vec<Effect> {
    let mut effects = Vec::new();
    // 1. The toolbar exists only when annotating is allowed and Ctrl+H has not hidden it
    window.toolbar_rect = None;
    // The toolbar shows only when annotating is allowed and Ctrl+H has not hidden it
    if let (Some(view), true) = (
        toolbar_view(window, ui.max_rect().height(), ui.max_rect().width()),
        window.state.toolbar_visible,
    ) {
        effects.extend(render_bar_of(ui, window, &view));
    }
    // 2. The inline text box
    render_text_box(ui, window);
    effects
}

/// Draws the bar, remembers where it is and applies the pressed command.
fn render_bar_of(ui: &mut egui::Ui, window: &mut DisplayWindow, view: &ToolbarView) -> Option<Effect> {
    let (command, rect) = render_toolbar(ui, view);
    window.toolbar_rect = Some(rect);
    command.and_then(|c| apply_command(window, c))
}

/// What the toolbar shows now; `None` without annotations, except for an area of the Studio, which has to be confirmed.
fn toolbar_view(window: &DisplayWindow, height: f32, ui_width: f32) -> Option<ToolbarView> {
    let a = window.annotator.as_ref();
    let confirms = window.context.mode == SelectMode::StudioSource
        && window.state.mode == Mode::Idle
        && window.state.selection.is_some();
    // Nothing to offer
    if a.is_none() && !confirms {
        return None;
    }
    let scale = window.view.spec.scale_factor;
    let mut position = toolbar_position(
        window.state.selection,
        window.view.spec.bounds,
        window.state.mode == crate::overlay::state::Mode::Idle,
    );
    // The position is in pixels; the bar is drawn in points
    position.left /= scale;
    position.top = position.top.map(|t| t / scale);
    Some(ToolbarView {
        tools: a.is_some(),
        active: a.and_then(|a| active_annotation_tool(window.state.region_tool, a.tool())),
        can_undo: a.is_some_and(Annotator::can_undo),
        position,
        height,
        width: ui_width,
        pass_through: window.state.mode != crate::overlay::state::Mode::Idle,
    })
}

/// A toolbar button: a tool, the region tool, undo, or the end of the capture.
// Each toolbar button maps to one state change; the window repaints when pixels may differ
fn apply_command(window: &mut DisplayWindow, command: ToolbarCommand) -> Option<Effect> {
    // Every command variant is handled explicitly
    match command {
        ToolbarCommand::Region => {
            window.state.region_tool = true;
            // Back to the plain region selection
            if let Some(a) = window.annotator.as_mut() {
                a.choose_region();
            }
            window.dirty = true;
            None
        }
        ToolbarCommand::Tool(tool) => {
            window.state.region_tool = false;
            // A drawing tool leaves the region tool
            if let Some(a) = window.annotator.as_mut() {
                a.choose(tool);
            }
            None
        }
        ToolbarCommand::Undo => {
            // Undo removes the last committed shape
            if let Some(a) = window.annotator.as_mut() {
                a.undo();
            }
            window.dirty = true;
            None
        }
        ToolbarCommand::Confirm => Some(confirm_effect(window)),
        ToolbarCommand::Cancel => Some(Effect::Cancel),
    }
}

/// The confirm button: the current selection, or the whole display when nothing is selected.
fn confirm_effect(window: &DisplayWindow) -> Effect {
    let selection = window.state.selection;
    Effect::Complete {
        rect: selection.unwrap_or(window.view.spec.bounds),
        window_id: selection.and(window.state.selection_window_id.clone()),
    }
}

/// The inline box of the text tool, at the click and in the annotation's font.
// Draws the inline text input at the click point and applies Enter/Esc/blur
fn render_text_box(ui: &mut egui::Ui, window: &mut DisplayWindow) {
    let scale = window.view.spec.scale_factor as f32;
    // no text box open
    let Some(open) = window.text.as_mut() else {
        return; // nothing to draw
    };
    let at = ui.max_rect().min + vec2(open.draft.point.x as f32, open.draft.point.y as f32) / scale;
    let mut edit = egui::TextEdit::singleline(&mut open.value)
        .desired_width(80.0)
        .id(egui::Id::unique("region-text-input"));
    let mut response = None;
    egui::Area::new(egui::Id::unique("region-text-area"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ui.ctx(), |ui| {
            edit = edit.hint_text("");
            response = Some(ui.add(edit));
        });
    // the area did not run
    let Some(response) = response else {
        return; // nothing to inspect
    };
    a11y::annotate(ui.ctx(), &response, "region-text-input");
    // The box takes the keyboard on its first frame
    if !open.focused {
        render_text_focus(&response, open);
    }
    let outcome = text_outcome(
        ui.input(|i| i.key_pressed(egui::Key::Enter)),
        ui.input(|i| i.key_pressed(egui::Key::Escape)),
        response.lost_focus(),
    );
    close_text(window, outcome);
}

/// Gives the box the keyboard once.
fn render_text_focus(response: &egui::Response, open: &mut TextBox) {
    response.request_focus();
    open.focused = true;
}

/// What the text box does after this frame's input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextOutcome {
    /// Still being typed.
    Open,
    /// Enter, or the box lost the focus: the text is written.
    Commit,
    /// Escape: nothing is created.
    Discard,
}

/// Enter commits, Escape discards, losing the focus commits (the `$TS` box's `onBlur`).
fn text_outcome(enter: bool, escape: bool, lost_focus: bool) -> TextOutcome {
    // Escape wins over a focus loss that comes with it
    if escape {
        return TextOutcome::Discard;
    }
    // Enter or losing focus commits the typed text
    if enter || lost_focus {
        return TextOutcome::Commit; // commit
    }
    TextOutcome::Open
}

/// Applies the outcome: commit writes the text through the core, discard drops the box.
fn close_text(window: &mut DisplayWindow, outcome: TextOutcome) {
    // Still open: nothing to close
    if outcome == TextOutcome::Open {
        return;
    }
    // no box to close
    let Some(open) = window.text.take() else {
        return; // nothing to do
    };
    // Only a commit creates the annotation
    if let (TextOutcome::Commit, Some(a)) = (outcome, window.annotator.as_mut()) {
        a.commit_text(&open.draft, &open.value);
    }
    window.dirty = true;
}

/// Redraws the frame texture with the annotations over it when they changed (the original when none is left).
fn refresh_frame(ctx: &Context, window: &mut DisplayWindow) {
    // Only a changed list needs a new texture
    if !window.dirty {
        return;
    }
    window.dirty = false;
    let drawn = window.annotator.as_ref().and_then(Annotator::render);
    let source = drawn.as_ref().unwrap_or(&window.view.frame);
    let image =
        ColorImage::from_rgba_unmultiplied([source.width as usize, source.height as usize], &source.data);
    window.frame.set(image, TextureOptions::LINEAR);
    sx_ui_kit::repaint::for_change(ctx);
}

/// Paints the scene and publishes the window's a11y root.
fn paint_window(ui: &mut egui::Ui, window: &mut DisplayWindow, origin: Pos2) {
    // Build the scene from the state, paint it and publish the state for the a11y tree
    let spec = &window.view.spec;
    let size = (spec.bounds.width, spec.bounds.height);
    let ops = build_scene(&DrawInput {
        live: false,
        frame_size: Some((
            f64::from(window.view.frame.width),
            f64::from(window.view.frame.height),
        )),
        pixels: Some(&window.pixels),
        origin: Pt {
            x: spec.bounds.x,
            y: spec.bounds.y,
        },
        size,
        scale_factor: spec.scale_factor,
        state: &window.state,
        options: &window.context.options,
        takes_display: window.context.mode == SelectMode::StudioSource
            && ui.input(|i| i.pointer.has_pointer()),
    });
    let surface = Surface {
        painter: ui.painter(),
        origin,
        scale: spec.scale_factor as f32,
        frame: Some(&window.frame),
    };
    render_ops(&surface, &mut window.magnifier, &ops);
    // Remember the drawn text lines so the summary can publish them
    window.texts = ops
        .iter()
        // Only a text op carries a line; every other op draws no text (listed so a new op must be placed here)
        .filter_map(|op| match op {
            Op::Text { text, .. } => Some(text.clone()),
            Op::Frame
            | Op::Fill { .. }
            | Op::Clear { .. }
            | Op::CutOut { .. }
            | Op::Stroke { .. }
            | Op::Lines { .. }
            | Op::Magnifier { .. } => None,
        })
        .collect();
    // The question has the normal pointer
    if !is_escape_asked(ui.ctx()) {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    let root = ui.allocate_rect(ui.max_rect(), Sense::hover());
    a11y::annotate(ui.ctx(), &root, OVERLAY_ROOT_ID);
    a11y::set_value(ui.ctx(), &root, &window_summary(window));
}

/// The overlay's state line plus the annotation facts (toolbar, tool, count) the e2e tests read.
// The summary reports the selector state plus the toolbar and annotation fields for e2e
fn window_summary(window: &DisplayWindow) -> String {
    let base = state_summary(&window.state);
    // The toolbar label follows Ctrl+H
    let toolbar = if window.state.toolbar_visible {
        "shown"
    } else {
        "hidden"
    };
    let (tool, count, ready) = window.annotator.as_ref().map_or_else(
        || (String::new(), 0, false),
        |a| (active_tool_name(window, a), a.count(), true),
    );
    // The warps are listed as `x,y` pairs separated by `|`
    let warps = window
        .warps
        .iter()
        .map(|p| format!("{},{}", p.x, p.y))
        .collect::<Vec<_>>()
        .join("|");
    // The size label is the only text with a multiplication sign; the other lines are the pointer info
    let label = window
        .texts
        .iter()
        .find(|t| t.contains('\u{d7}'))
        .cloned()
        .unwrap_or_default();
    let info = window
        .texts
        .iter()
        .filter(|t| !t.contains('\u{d7}'))
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "{base};regionTool={};toolbar={toolbar};annotationTool={tool};annotations={count};annotationsReady={ready};warps={warps};label={label};info={info}",
        window.state.region_tool
    )
}

/// The drawing tool shown as pressed: none while the region tool is active.
fn active_tool_name(window: &DisplayWindow, a: &Annotator) -> String {
    active_annotation_tool(window.state.region_tool, a.tool())
        .map_or_else(String::new, |t| t.name().to_owned())
}

/// The state the e2e tests read (the `$TS` overlay's `data-*` attributes) on one line.
pub fn state_summary(state: &OverlayState) -> String {
    let selection = state.selection.map_or_else(
        || "none".to_owned(),
        |s| format!("{},{},{},{}", s.x, s.y, s.width, s.height),
    );
    let hover = state.hover.as_ref().map_or("none", |h| h.id.as_str());
    format!(
        "selection={selection};pointer={},{};mode={:?};hover={hover};magnifier={};count={}",
        state.pointer.x, state.pointer.y, state.mode, state.magnifier_on, state.magnifier_count
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::state::PhysRect;

    /// Covers: [F-RGN-19] Escape beats a focus loss; Enter or a focus loss writes the text; a quiet frame keeps typing
    #[test]
    fn the_text_box_outcome_follows_the_keys() {
        // Escape discards even when the focus is lost in the same frame
        assert_eq!(text_outcome(false, true, true), TextOutcome::Discard);
        // Enter and a lost focus both write the text
        assert_eq!(text_outcome(true, false, false), TextOutcome::Commit);
        assert_eq!(text_outcome(false, false, true), TextOutcome::Commit);
        // Nothing pressed: the box stays open
        assert_eq!(text_outcome(false, false, false), TextOutcome::Open);
    }

    /// Covers: [F-RGN-19] an open text box owns every event; a press over the bar belongs to the bar
    #[test]
    fn the_toolbar_and_the_text_box_keep_their_events_from_the_overlay() {
        let press = |x: f32, y: f32| egui::Event::PointerButton {
            pos: pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        let bar = Some(egui::Rect::from_min_max(pos2(0.0, 100.0), pos2(50.0, 130.0)));
        let raw = [
            press(10.0, 110.0),
            press(10.0, 10.0),
            egui::Event::PointerMoved(pos2(10.0, 110.0)),
        ];
        // Over the bar only the button press is held back; moves still pass
        assert_eq!(events_for_overlay(&raw, false, bar).len(), 2);
        // Without a bar everything passes
        assert_eq!(events_for_overlay(&raw, false, None).len(), 3);
        // An open text box takes them all
        assert!(events_for_overlay(&raw, true, bar).is_empty());
    }

    /// Covers: [F-RGN-04] a drag that ends over the toolbar still ends: the bar lets the pointer through while a drag is on
    #[test]
    fn a_release_over_the_toolbar_ends_a_drag_in_progress() {
        let release = egui::Event::PointerButton {
            pos: pos2(10.0, 110.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        };
        let bar = Some(egui::Rect::from_min_max(pos2(0.0, 100.0), pos2(50.0, 130.0)));
        // Nothing pressed: the bar owns a button over it
        assert!(
            events_for_overlay(
                std::slice::from_ref(&release),
                false,
                get_blocking_toolbar(Mode::Idle, bar)
            )
            .is_empty()
        );
        // A selection or a window press in progress: the release reaches the overlay, whatever it is over
        for mode in [Mode::Creating, Mode::Moving, Mode::Resizing, Mode::PendingHover] {
            assert_eq!(
                events_for_overlay(
                    std::slice::from_ref(&release),
                    false,
                    get_blocking_toolbar(mode, bar)
                )
                .len(),
                1,
                "{mode:?}"
            );
        }
    }

    /// Covers: [F-RGN-01] the published state line names the selection, pointer, mode and hovered window
    #[test]
    fn summary_names_selection_pointer_and_hover() {
        // The summary starts with the selection and pointer and shows the rectangle once set
        let context = OverlayContext {
            mode: SelectMode::Rectangle,
            options: Default::default(),
            display_bounds: PhysRect::new(0.0, 0.0, 100.0, 100.0),
            virtual_bounds: PhysRect::new(0.0, 0.0, 100.0, 100.0),
            displays: vec![],
            windows: vec![],
            cursor_warp: false,
            render_scaling: 1.0,
            last_region: None,
        };
        let mut state = initial_state(0.0, &context);
        assert!(state_summary(&state).starts_with("selection=none;pointer="));
        state.selection = Some(PhysRect::new(1.0, 2.0, 3.0, 4.0));
        assert!(state_summary(&state).starts_with("selection=1,2,3,4;"));
    }

    /// Covers: [F-RGN-22] the first complete or cancel ends the request; a warp alone ends nothing
    #[test]
    fn the_first_complete_or_cancel_answers() {
        // Only a complete or a cancel ends the request, and the first one wins
        let rect = PhysRect::new(1.0, 1.0, 5.0, 5.0);
        assert!(answer_of(&[Effect::WarpCursor(Pt { x: 0.0, y: 0.0 })]).is_none());
        assert!(matches!(answer_of(&[Effect::Cancel]), Some(None)));
        let done = answer_of(&[
            Effect::Complete {
                rect,
                window_id: Some("w".into()),
            },
            Effect::Cancel,
        ]);
        assert!(matches!(
            done,
            Some(Some(Selection {
                window_id: Some(_),
                ..
            }))
        ));
    }
}
