//! Region overlay state machine (S-CAP-01): events in, new state plus effects out. Pure; coordinates are physical pixels
//! of the virtual screen. Original: `RegionCaptureWindow` pointer and key handlers. Ported from: `$TS` `region-overlay/state.ts`.

use super::options::RegionCaptureOptions;
use crate::ports::SelectMode;
use sx_geometry::{Physical, Rect};

/// A rectangle in virtual physical pixels.
pub type PhysRect = Rect<Physical>;

/// A point in virtual physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    /// Horizontal.
    pub x: f64,
    /// Vertical.
    pub y: f64,
}

/// A resize handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    /// North-west.
    Nw,
    /// North.
    N,
    /// North-east.
    Ne,
    /// East.
    E,
    /// South-east.
    Se,
    /// South.
    S,
    /// South-west.
    Sw,
    /// West.
    W,
}

/// A window under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowHit {
    /// Platform id.
    pub id: String,
    /// Bounds in virtual physical pixels.
    pub bounds: PhysRect,
}

/// What one overlay knows about its surroundings.
#[derive(Clone, Debug)]
pub struct OverlayContext {
    /// What the user picks.
    pub mode: SelectMode,
    /// The options.
    pub options: RegionCaptureOptions,
    /// This overlay's display.
    pub display_bounds: PhysRect,
    /// All displays together.
    pub virtual_bounds: PhysRect,
    /// Every display in order.
    pub displays: Vec<PhysRect>,
    /// Windows front to back.
    pub windows: Vec<WindowHit>,
    /// Arrow keys move the OS cursor.
    pub cursor_warp: bool,
    /// Rendering pixels per physical pixel.
    pub render_scaling: f64,
    /// The remembered last region.
    pub last_region: Option<PhysRect>,
}

/// What the pointer is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Nothing pressed.
    Idle,
    /// Rubber-banding.
    Creating,
    /// Dragging the selection.
    Moving,
    /// Dragging a node.
    Resizing,
    /// Pressed on a hovered window.
    PendingHover,
}

/// The overlay's state.
#[derive(Clone, Debug)]
pub struct OverlayState {
    /// When the overlay opened (ms).
    pub opened_at: f64,
    /// The pointer.
    pub pointer: Pt,
    /// The hovered window.
    pub hover: Option<WindowHit>,
    /// The selection.
    pub selection: Option<PhysRect>,
    /// The window the selection came from.
    pub selection_window_id: Option<String>,
    /// The pointer mode.
    pub mode: Mode,
    /// Where the press happened.
    pub press_origin: Option<Pt>,
    /// The selection at press time.
    pub selection_at_press: Option<PhysRect>,
    /// The node being dragged.
    pub node: Option<Node>,
    /// The region tool (not an annotation tool) is active.
    pub region_tool: bool,
    /// The annotation toolbar shows.
    pub toolbar_visible: bool,
    /// The magnifier shows.
    pub magnifier_on: bool,
    /// Source pixels per magnifier side.
    pub magnifier_count: i64,
}

/// Something the overlay asks of its host.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Capture this rectangle.
    Complete {
        /// The rectangle.
        rect: PhysRect,
        /// The window it came from.
        window_id: Option<String>,
    },
    /// Ask whether to abort (Escape).
    AskCancel,
    /// Abort.
    Cancel,
    /// Move the OS cursor.
    WarpCursor(Pt),
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Left.
    Left,
    /// Right.
    Right,
    /// Middle.
    Middle,
    /// X1.
    X1,
    /// X2.
    X2,
}

/// Key phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Pressed.
    Down,
    /// Released.
    Up,
}

/// One input event.
#[derive(Clone, Debug)]
pub enum Event {
    /// Pointer moved.
    Move {
        /// New position.
        point: Pt,
        /// Shift held.
        shift: bool,
        /// Ctrl held.
        ctrl: bool,
    },
    /// Button pressed.
    Down {
        /// Which.
        button: Button,
        /// Where.
        point: Pt,
        /// Shift held.
        shift: bool,
        /// Ctrl held.
        ctrl: bool,
    },
    /// Button released.
    Up {
        /// Which.
        button: Button,
        /// Where.
        point: Pt,
        /// Shift held.
        shift: bool,
        /// Ctrl held.
        ctrl: bool,
    },
    /// Double click.
    DoubleClick {
        /// Where.
        point: Pt,
    },
    /// Key.
    Key {
        /// The key name.
        key: String,
        /// Down or up.
        phase: Phase,
        /// Shift held.
        shift: bool,
        /// Ctrl held.
        ctrl: bool,
        /// Now (ms).
        now: f64,
    },
    /// Wheel.
    Wheel {
        /// Vertical delta.
        delta_y: f64,
    },
}

/// New state plus effects.
#[derive(Clone, Debug)]
pub struct Step {
    /// The state.
    pub state: OverlayState,
    /// The effects.
    pub effects: Vec<Effect>,
}

/// Radius within which a press grabs a node.
pub const NODE_HIT_RADIUS: f64 = 8.0;

/// Every node, in hit-test order.
pub const NODES: [Node; 8] = [
    Node::Nw,
    Node::N,
    Node::Ne,
    Node::E,
    Node::Se,
    Node::S,
    Node::Sw,
    Node::W,
];

/// The state of a fresh overlay.
pub fn initial_state(now: f64, ctx: &OverlayContext) -> OverlayState {
    OverlayState {
        opened_at: now,
        // The pointer starts at the display's corner until the first move
        pointer: Pt {
            x: ctx.display_bounds.x,
            y: ctx.display_bounds.y,
        },
        hover: None,
        selection: None,
        selection_window_id: None,
        mode: Mode::Idle,
        press_origin: None,
        selection_at_press: None,
        node: None,
        region_tool: true,
        toolbar_visible: true,
        magnifier_on: ctx.options.show_magnifier,
        magnifier_count: ctx.options.magnifier_pixel_count,
    }
}

fn step(state: OverlayState) -> Step {
    Step {
        state,
        effects: Vec::new(),
    }
}

fn step_with(state: OverlayState, effect: Effect) -> Step {
    Step {
        state,
        effects: vec![effect],
    }
}

/// The point kept inside `bounds`.
fn clamp_point(p: Pt, bounds: PhysRect) -> Pt {
    Pt {
        x: p.x.max(bounds.x).min(bounds.x + bounds.width),
        y: p.y.max(bounds.y).min(bounds.y + bounds.height),
    }
}

/// JS `Math.sign`: zero stays zero (Rust's `signum` would give 1).
fn sign(v: f64) -> f64 {
    // Positive stays 1; the else-if arms give -1 and 0
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// Rectangle between two points; Shift makes it a square (the larger side), kept inside the display.
pub fn rect_between(from: Pt, to: Pt, square: bool, bounds: PhysRect) -> PhysRect {
    let mut dx = to.x - from.x;
    let mut dy = to.y - from.y;
    // Shift: both sides take the longer extent, signs kept
    if square {
        let side = dx.abs().max(dy.abs());
        // A zero extent counts as positive (JS `Math.sign(dx || 1)`)
        dx = if dx == 0.0 { 1.0 } else { sign(dx) } * side;
        dy = if dy == 0.0 { 1.0 } else { sign(dy) } * side;
        // Clamp the square so it stays on the display
        let max_x = if dx >= 0.0 {
            bounds.x + bounds.width - from.x
        } else {
            from.x - bounds.x
        };
        // The vertical room left in the drag direction (down or up) caps a squared rectangle
        let max_y = if dy >= 0.0 {
            bounds.y + bounds.height - from.y
        } else {
            from.y - bounds.y
        };
        let clamped = side.min(max_x).min(max_y);
        dx = sign(dx) * clamped;
        dy = sign(dy) * clamped;
    }
    Rect::new(
        from.x.min(from.x + dx),
        from.y.min(from.y + dy),
        dx.abs(),
        dy.abs(),
    )
}

/// At least the minimum size in both directions.
pub fn is_big_enough(r: Option<PhysRect>) -> bool {
    r.is_some_and(|r| sx_capture_math::region_actions::is_region_big_enough(r.width, r.height))
}

/// Whether `p` lies inside `r` (right and bottom edges excluded).
fn inside(r: PhysRect, p: Pt) -> bool {
    p.x >= r.x && p.y >= r.y && p.x < r.x + r.width && p.y < r.y + r.height
}

/// Centre of one resize node of a rectangle.
pub fn node_point(r: PhysRect, node: Node) -> Pt {
    let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
    let (right, bottom) = (r.x + r.width, r.y + r.height);
    // One corner or edge midpoint per node
    match node {
        Node::Nw => Pt { x: r.x, y: r.y },
        Node::N => Pt { x: cx, y: r.y },
        Node::Ne => Pt { x: right, y: r.y },
        Node::E => Pt { x: right, y: cy },
        Node::Se => Pt { x: right, y: bottom },
        Node::S => Pt { x: cx, y: bottom },
        Node::Sw => Pt { x: r.x, y: bottom },
        Node::W => Pt { x: r.x, y: cy },
    }
}

/// The node within the hit radius of `p`, if any.
pub fn node_at(r: Option<PhysRect>, p: Pt) -> Option<Node> {
    // No selection, no nodes
    let r = r?;
    NODES.into_iter().find(|n| {
        let c = node_point(r, *n);
        (c.x - p.x).hypot(c.y - p.y) <= NODE_HIT_RADIUS
    })
}

/// Resizes by dragging a node to `p`; edges cross over (a flipped rectangle is normalised).
pub fn resize_rect(start: PhysRect, node: Node, p: Pt) -> PhysRect {
    let (mut left, mut top) = (start.x, start.y);
    let (mut right, mut bottom) = (start.x + start.width, start.y + start.height);
    // Each node moves the edges it touches
    if matches!(node, Node::Nw | Node::Sw | Node::W) {
        left = p.x;
    }
    // The east nodes move the right edge
    if matches!(node, Node::Ne | Node::E | Node::Se) {
        right = p.x;
    }
    // The north nodes move the top edge
    if matches!(node, Node::N | Node::Nw | Node::Ne) {
        top = p.y;
    }
    // The south nodes move the bottom edge
    if matches!(node, Node::S | Node::Sw | Node::Se) {
        bottom = p.y;
    }
    Rect::new(
        left.min(right),
        top.min(bottom),
        (right - left).abs(),
        (bottom - top).abs(),
    )
}

/// `r` shifted by `(dx, dy)` and kept inside `bounds`.
fn move_rect(r: PhysRect, dx: f64, dy: f64, bounds: PhysRect) -> PhysRect {
    Rect::new(
        (r.x + dx).max(bounds.x).min(bounds.x + bounds.width - r.width),
        (r.y + dy).max(bounds.y).min(bounds.y + bounds.height - r.height),
        r.width,
        r.height,
    )
}

/// The topmost window under `p`; none when detection is off.
fn hit_window(ctx: &OverlayContext, p: Pt) -> Option<WindowHit> {
    // Window detection can be switched off (setting or missing capability)
    if !ctx.options.detect_windows {
        return None;
    }
    // Windows are listed front to back: the first hit is the topmost
    ctx.windows.iter().find(|w| inside(w.bounds, p)).cloned()
}

fn complete(state: OverlayState, rect: PhysRect, window_id: Option<String>) -> Step {
    step_with(state, Effect::Complete { rect, window_id })
}

fn clear_selection(state: &OverlayState) -> OverlayState {
    OverlayState {
        selection: None,
        selection_window_id: None,
        mode: Mode::Idle,
        press_origin: None,
        selection_at_press: None,
        node: None,
        ..state.clone()
    }
}

/// Applies one input event.
pub fn reduce(state: &OverlayState, event: &Event, ctx: &OverlayContext) -> Step {
    // One handler per event kind
    match event {
        Event::Move { point, shift, ctrl } => reduce_move(state, *point, *shift, *ctrl, ctx),
        Event::Down {
            button,
            point,
            shift: _,
            ctrl: _,
        } => reduce_down(state, *button, *point, ctx),
        Event::Up {
            button,
            point,
            shift: _,
            ctrl: _,
        } => reduce_up(state, *button, *point, ctx),
        Event::DoubleClick { point } => {
            // Adjust mode: a double click inside the selection confirms it
            match state.selection {
                Some(sel) if is_big_enough(Some(sel)) && inside(sel, *point) => {
                    complete(state.clone(), sel, state.selection_window_id.clone())
                }
                Some(_) | None => step(state.clone()),
            }
        }
        Event::Wheel { delta_y } => {
            // The wheel changes the magnifier pixel count and switches the magnifier on
            let mut next = state.clone();
            next.magnifier_on = true;
            next.magnifier_count = sx_capture_math::magnifier::magnifier_count_after_wheel(
                state.magnifier_count,
                *delta_y,
                ctx.options.magnifier_size,
                ctx.render_scaling,
            );
            step(next)
        }
        Event::Key {
            key,
            phase,
            shift,
            ctrl,
            now,
        } => {
            // Keyboard input is ignored for the first 500 ms (accidental keys while the overlay appears)
            if now - state.opened_at < sx_capture_math::region_actions::REGION_INPUT_DELAY_MS as f64 {
                return step(state.clone());
            }
            reduce_key(state, key, *phase, *shift, *ctrl, ctx)
        }
    }
}

fn reduce_move(state: &OverlayState, raw: Pt, shift: bool, ctrl: bool, ctx: &OverlayContext) -> Step {
    use sx_capture_math::region_actions::hover_press_becomes_drag;
    let point = clamp_point(raw, ctx.display_bounds);
    // Only without a button down does the pointer re-pick the hovered window
    let hover = if matches!(state.mode, Mode::Idle | Mode::PendingHover) {
        hit_window(ctx, point)
    } else {
        state.hover.clone()
    };
    let mut base = OverlayState {
        pointer: point,
        hover,
        ..state.clone()
    };
    // 1. A press on a hovered window turns into a rubber-band after 4 px of movement
    if let (Mode::PendingHover, Some(origin)) = (state.mode, state.press_origin) {
        // Not far enough yet: still just the window
        if !hover_press_becomes_drag((origin.x, origin.y), (point.x, point.y)) {
            return step(base);
        }
        base.mode = Mode::Creating;
        base.selection = Some(rect_between(origin, point, shift, ctx.display_bounds));
        base.selection_window_id = None;
        // Not a drag yet: keep showing the window
        return step(base);
    }
    // 2. Creating: Ctrl moves the rectangle built so far instead of resizing it
    if let (Mode::Creating, Some(origin)) = (state.mode, state.press_origin) {
        // Ctrl held: drag the whole rectangle by the pointer delta since the last event
        if let (true, Some(sel)) = (ctrl, state.selection) {
            let moved = move_rect(
                sel,
                point.x - state.pointer.x,
                point.y - state.pointer.y,
                ctx.display_bounds,
            );
            base.press_origin = Some(Pt {
                x: origin.x + (moved.x - sel.x),
                y: origin.y + (moved.y - sel.y),
            });
            base.selection = Some(moved);
            // Rectangle moved with Ctrl: nothing else to do
            return step(base);
        }
        base.selection = Some(rect_between(origin, point, shift, ctx.display_bounds));
        // Plain rubber-band update
        return step(base);
    }
    // 3. Moving or resizing an existing selection
    if let (Mode::Moving, Some(origin), Some(at_press)) =
        (state.mode, state.press_origin, state.selection_at_press)
    {
        base.selection = Some(move_rect(
            at_press,
            point.x - origin.x,
            point.y - origin.y,
            ctx.display_bounds,
        ));
        // Moved selection is final for this event
        return step(base);
    }
    // Resizing drags one node of the selection as it was at the press
    if let (Mode::Resizing, Some(node), Some(at_press)) = (state.mode, state.node, state.selection_at_press) {
        base.selection = Some(resize_rect(at_press, node, point));
        // Resized selection is final for this event
        return step(base);
    }
    step(base)
}

fn reduce_down(state: &OverlayState, button: Button, raw: Pt, ctx: &OverlayContext) -> Step {
    use sx_capture_math::region_actions::{
        MouseButton, PressAction, PressState, RegionActionContext, RegionActionOutcome, ToolKind,
        action_for_button, decide_press_action, plan_region_action,
    };
    let point = clamp_point(raw, ctx.display_bounds);
    // Other buttons run their configured action
    let extra = match button {
        Button::Left => None,
        Button::Right => Some(MouseButton::Right),
        Button::Middle => Some(MouseButton::Middle),
        Button::X1 => Some(MouseButton::X1),
        Button::X2 => Some(MouseButton::X2),
    };
    // Only a side button (middle, X1, X2) maps to a configured region action
    if let Some(extra) = extra {
        // Right-press while creating cancels the creation only
        if button == Button::Right && state.mode == Mode::Creating {
            return step(clear_selection(state));
        }
        let actions = ctx.options.button_actions();
        let outcome = plan_region_action(
            action_for_button(extra, &actions),
            RegionActionContext {
                has_valid_selection: is_big_enough(state.selection),
                pointer_inside_selection: state.selection.is_some_and(|s| inside(s, point)),
                region_tool_active: state.region_tool,
            },
        );
        // Map the planned action to the overlay outcome
        return match outcome {
            RegionActionOutcome::CancelCapture => step_with(state.clone(), Effect::Cancel),
            RegionActionOutcome::ClearSelection => step(clear_selection(state)),
            RegionActionOutcome::ActivateTool(tool) => step(OverlayState {
                region_tool: tool == ToolKind::Region,
                ..state.clone()
            }),
            RegionActionOutcome::CaptureFullscreen => complete(state.clone(), ctx.virtual_bounds, None),
            RegionActionOutcome::CaptureActiveMonitor => complete(state.clone(), ctx.display_bounds, None),
            // Last region needs a remembered rectangle; without one the key does nothing
            RegionActionOutcome::CaptureLastRegion => match ctx.last_region {
                Some(last) => complete(state.clone(), last, None),
                None => step(state.clone()),
            },
            RegionActionOutcome::Nothing | RegionActionOutcome::DeleteAnnotation => step(state.clone()),
        };
    }
    let node = node_at(state.selection, point);
    let valid = is_big_enough(state.selection);
    let action = decide_press_action(PressState {
        on_resize_node: node.is_some() && valid,
        has_valid_selection: valid,
        pointer_inside_selection: state.selection.is_some_and(|s| inside(s, point)),
        hover_is_valid: state.hover.is_some(),
    });
    let pressed = OverlayState {
        pointer: point,
        press_origin: Some(point),
        selection_at_press: state.selection,
        ..state.clone()
    };
    // Resize / move an existing selection; take the hovered window (a drag only after 4 px); else start a rubber-band
    match (action, &state.hover) {
        (PressAction::Resize, _) => step(OverlayState {
            mode: Mode::Resizing,
            node,
            ..pressed
        }),
        (PressAction::Move, _) => step(OverlayState {
            mode: Mode::Moving,
            ..pressed
        }),
        (PressAction::AdoptHover, Some(hover)) => step(OverlayState {
            mode: Mode::PendingHover,
            selection: Some(hover.bounds),
            selection_window_id: Some(hover.id.clone()),
            ..pressed
        }),
        // The Studio: a click beside every window means the display; a drag of 4 px starts an area, as on a window
        (PressAction::AdoptHover, None) | (PressAction::Create, _)
            if ctx.mode == SelectMode::StudioSource =>
        {
            step(OverlayState {
                mode: Mode::PendingHover,
                selection: Some(ctx.display_bounds),
                selection_window_id: None,
                ..pressed
            })
        }
        (PressAction::AdoptHover, None) | (PressAction::Create, _) => step(OverlayState {
            mode: Mode::Creating,
            selection: Some(Rect::new(point.x, point.y, 0.0, 0.0)),
            selection_window_id: None,
            ..pressed
        }),
    }
}

fn reduce_up(state: &OverlayState, button: Button, raw: Pt, ctx: &OverlayContext) -> Step {
    use sx_capture_math::region_actions::{
        ReleaseNext, ReleaseSelection, ReleaseState, decide_release, grow_to_minimum_area,
    };
    // Only the left button ends a drag
    if button != Button::Left {
        return step(state.clone());
    }
    let point = clamp_point(raw, ctx.display_bounds);
    let released = OverlayState {
        pointer: point,
        press_origin: None,
        selection_at_press: None,
        node: None,
        ..state.clone()
    };
    // The Studio adjusts a drawn area until it is confirmed
    if ctx.mode == SelectMode::StudioSource && state.mode != Mode::PendingHover {
        return step(OverlayState {
            mode: Mode::Idle,
            selection: state
                .selection
                .map(|area| grow_to_minimum_area(area, ctx.display_bounds)),
            ..released
        });
    }
    // Moving or resizing ends in adjust mode
    if matches!(state.mode, Mode::Moving | Mode::Resizing) {
        return step(OverlayState {
            mode: Mode::Idle,
            ..released
        });
    }
    // A click on a hovered window selects it; quick capture confirms it right away
    if let (Mode::PendingHover, Some(sel)) = (state.mode, state.selection) {
        let next = OverlayState {
            mode: Mode::Idle,
            ..released
        };
        // A click on a hovered window captures it at once only with quick capture; the Studio always takes it
        return if ctx.options.quick_capture || ctx.mode == SelectMode::StudioSource {
            complete(next, sel, state.selection_window_id.clone())
        } else {
            step(next)
        };
    }
    // Creating: apply the release rules (small selections fall back to the hovered window)
    if let (Mode::Creating, Some(sel)) = (state.mode, state.selection) {
        let hover_big_enough = state
            .hover
            .as_ref()
            .is_some_and(|h| is_big_enough(Some(h.bounds)));
        let (choice, next_step) = decide_release(ReleaseState {
            width: sel.width,
            height: sel.height,
            hover_is_valid: state.hover.is_some(),
            hover_big_enough,
            quick_capture: ctx.options.quick_capture,
        });
        // Decide what a release keeps: the dragged rectangle, the hovered window or nothing
        let (selection, window_id) = match choice {
            ReleaseSelection::Keep => (Some(sel), None),
            ReleaseSelection::UseHover => (
                state.hover.as_ref().map(|h| h.bounds),
                state.hover.as_ref().map(|h| h.id.clone()),
            ),
            ReleaseSelection::Clear => (None, None),
        };
        let next = OverlayState {
            mode: Mode::Idle,
            selection,
            selection_window_id: window_id.clone(),
            ..released
        };
        // Quick capture with a valid selection finishes
        return match (next_step, selection) {
            (ReleaseNext::Complete, Some(rect)) => complete(next, rect, window_id),
            (ReleaseNext::Complete, None) | (ReleaseNext::Adjust, _) => step(next),
        };
    }
    step(released)
}

fn reduce_key(
    state: &OverlayState,
    key: &str,
    phase: Phase,
    shift: bool,
    ctrl: bool,
    ctx: &OverlayContext,
) -> Step {
    // Escape acts on key-down: it ends a drag in progress, else it asks whether to cancel the capture
    if key == "Escape" {
        // The release does nothing: the one that closed the question must not ask again
        if phase != Phase::Down {
            return step(state.clone());
        }
        // No question while a mouse button is held; a finished selection stays until the user answers
        return if state.mode != Mode::Idle {
            step(clear_selection(state))
        } else {
            step_with(state.clone(), Effect::AskCancel)
        };
    }
    // Everything else acts on key-down
    if phase != Phase::Down {
        return step(state.clone());
    }
    // Shift moves 10 px at a time, otherwise 1 px
    let amount = if shift { 10.0 } else { 1.0 };
    // Keys that act on key-down
    match key {
        "Enter" => match state.selection {
            Some(sel) if is_big_enough(Some(sel)) => {
                complete(state.clone(), sel, state.selection_window_id.clone())
            }
            Some(_) | None => step(state.clone()),
        },
        " " => complete(state.clone(), ctx.virtual_bounds, None),
        "`" | "~" => complete(state.clone(), ctx.display_bounds, None),
        "Delete" => step(clear_selection(state)),
        "Tab" => step(OverlayState {
            region_tool: true,
            ..state.clone()
        }),
        // Insert acts as the left button at the crosshair: the first press starts a selection, the next one finishes it
        "Insert" => {
            // Insert finishes a selection in progress, otherwise it starts one
            let event = if state.mode == Mode::Creating {
                Event::Up {
                    button: Button::Left,
                    point: state.pointer,
                    shift,
                    ctrl,
                }
            } else {
                Event::Down {
                    button: Button::Left,
                    point: state.pointer,
                    shift,
                    ctrl,
                }
            };
            reduce(state, &event, ctx)
        }
        // Ctrl+H toggles the toolbar
        "h" | "H" if ctrl => step(OverlayState {
            toolbar_visible: !state.toolbar_visible,
            ..state.clone()
        }),
        "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" => {
            // Horizontal step of the arrow key
            let dx = match key {
                "ArrowLeft" => -amount,
                "ArrowRight" => amount,
                _ => 0.0,
            };
            // Vertical step of the arrow key
            let dy = match key {
                "ArrowUp" => -amount,
                "ArrowDown" => amount,
                _ => 0.0,
            };
            let target = clamp_point(
                Pt {
                    x: state.pointer.x + dx,
                    y: state.pointer.y + dy,
                },
                ctx.display_bounds,
            );
            // With cursor warp the OS cursor moves (the next pointer event updates the state); without it the virtual
            // crosshair moves here and lets an active creation follow it like a pointer move would
            if ctx.cursor_warp {
                step_with(state.clone(), Effect::WarpCursor(target))
            } else {
                reduce_move(state, target, false, false, ctx)
            }
        }
        other => reduce_digit(state, other, ctx),
    }
}

/// Keys 1 … 9 and 0 capture the 1st … 10th monitor.
fn reduce_digit(state: &OverlayState, key: &str, ctx: &OverlayContext) -> Step {
    // Not a single digit key
    let mut chars = key.chars();
    // A digit key is exactly one character
    let (Some(c), None) = (chars.next(), chars.next()) else {
        // Anything longer (such as `Enter`) is not a digit
        return step(state.clone());
    };
    // Only decimal digits select a region action
    let Some(digit) = c.to_digit(10) else {
        // Not a digit
        return step(state.clone());
    };
    // Key 0 is the tenth entry, keys 1-9 the first nine
    let index = if digit == 0 { 9 } else { digit as usize - 1 };
    // No such monitor
    match ctx.displays.get(index) {
        Some(display) => complete(state.clone(), *display, None),
        None => step(state.clone()),
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
