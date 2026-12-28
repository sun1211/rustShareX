//! Ported from `$TS packages/ui-dom/test/region-overlay.test.ts` (same ids and scenarios).

use super::*;

fn rect(x: f64, y: f64, w: f64, h: f64) -> PhysRect {
    Rect::new(x, y, w, h)
}

fn p(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// The `$TS` default context: one 1000x800 display, a 2000x800 virtual screen, one window `w1`.
fn make_ctx(
    over: impl FnOnce(&mut OverlayContext),
    options: impl FnOnce(&mut RegionCaptureOptions),
) -> OverlayContext {
    // Build the context, letting each test tweak the options and the context
    let mut opts = RegionCaptureOptions::default();
    options(&mut opts);
    let mut ctx = OverlayContext {
        mode: SelectMode::Rectangle,
        options: opts,
        display_bounds: rect(0.0, 0.0, 1000.0, 800.0),
        virtual_bounds: rect(0.0, 0.0, 2000.0, 800.0),
        displays: Vec::new(),
        windows: vec![WindowHit {
            id: "w1".into(),
            bounds: rect(100.0, 100.0, 300.0, 200.0),
        }],
        cursor_warp: true,
        render_scaling: 1.0,
        last_region: None,
    };
    over(&mut ctx);
    ctx
}

fn ctx_default() -> OverlayContext {
    make_ctx(|_| {}, |_| {})
}

fn ctx_adjust() -> OverlayContext {
    make_ctx(|_| {}, |o| o.quick_capture = false)
}

fn mv(x: f64, y: f64) -> Event {
    Event::Move {
        point: p(x, y),
        shift: false,
        ctrl: false,
    }
}

fn mv_mod(x: f64, y: f64, shift: bool, ctrl: bool) -> Event {
    Event::Move {
        point: p(x, y),
        shift,
        ctrl,
    }
}

fn down_b(x: f64, y: f64, button: Button) -> Event {
    Event::Down {
        button,
        point: p(x, y),
        shift: false,
        ctrl: false,
    }
}

fn down(x: f64, y: f64) -> Event {
    down_b(x, y, Button::Left)
}

fn up(x: f64, y: f64) -> Event {
    Event::Up {
        button: Button::Left,
        point: p(x, y),
        shift: false,
        ctrl: false,
    }
}

fn key_at(k: &str, phase: Phase, now: f64, shift: bool, ctrl: bool) -> Event {
    Event::Key {
        key: k.into(),
        phase,
        shift,
        ctrl,
        now,
    }
}

fn key(k: &str) -> Event {
    key_at(k, Phase::Down, 1000.0, false, false)
}

/// Runs events in order and returns the final state plus every effect.
fn run_from(
    events: &[Event],
    ctx: &OverlayContext,
    start: Option<OverlayState>,
) -> (OverlayState, Vec<Effect>) {
    let mut state = start.unwrap_or_else(|| initial_state(0.0, ctx));
    let mut effects = Vec::new();
    // Feed the events one by one, keeping every effect
    for event in events {
        let step = reduce(&state, event, ctx);
        state = step.state;
        effects.extend(step.effects);
    }
    (state, effects)
}

fn run(events: &[Event], ctx: &OverlayContext) -> (OverlayState, Vec<Effect>) {
    run_from(events, ctx, None)
}

fn complete(r: PhysRect, id: Option<&str>) -> Effect {
    Effect::Complete {
        rect: r,
        window_id: id.map(str::to_owned),
    }
}

/// Covers: [F-RGN-01] rectBetween handles any drag direction, Shift squares keep the longer side and stay on the display
#[test]
fn rect_between_directions_and_squares() {
    let d = rect(0.0, 0.0, 1000.0, 800.0);
    assert_eq!(
        rect_between(p(10.0, 10.0), p(50.0, 30.0), false, d),
        rect(10.0, 10.0, 40.0, 20.0)
    );
    assert_eq!(
        rect_between(p(50.0, 30.0), p(10.0, 10.0), false, d),
        rect(10.0, 10.0, 40.0, 20.0)
    );
    // Shift: 40 x 20 becomes 40 x 40; up-left keeps the signs; near the edge the square shrinks to fit
    assert_eq!(
        rect_between(p(10.0, 10.0), p(50.0, 30.0), true, d),
        rect(10.0, 10.0, 40.0, 40.0)
    );
    assert_eq!(
        rect_between(p(100.0, 100.0), p(60.0, 90.0), true, d),
        rect(60.0, 60.0, 40.0, 40.0)
    );
    assert_eq!(
        rect_between(p(990.0, 10.0), p(1000.0, 500.0), true, d),
        rect(990.0, 10.0, 10.0, 10.0)
    );
}

/// Covers: [F-RGN-01] nodes are hit within 8 px of a handle; resizing moves the touched edges and normalises a flip
#[test]
fn nodes_hit_radius_and_resize() {
    // Corner and edge nodes hit within the radius, the middle does not
    let r = rect(100.0, 100.0, 200.0, 100.0);
    assert_eq!(node_at(Some(r), p(100.0, 100.0)), Some(Node::Nw));
    assert_eq!(node_at(Some(r), p(200.0, 105.0)), Some(Node::N));
    assert_eq!(node_at(Some(r), p(300.0, 150.0)), Some(Node::E));
    assert_eq!(node_at(Some(r), p(200.0, 150.0)), None);
    assert_eq!(node_at(None, p(0.0, 0.0)), None);
    // Resizing from a node moves only that node's edges and flips on crossing
    assert_eq!(
        resize_rect(r, Node::Se, p(350.0, 250.0)),
        rect(100.0, 100.0, 250.0, 150.0)
    );
    assert_eq!(
        resize_rect(r, Node::W, p(50.0, 999.0)),
        rect(50.0, 100.0, 250.0, 100.0)
    );
    assert_eq!(
        resize_rect(r, Node::E, p(50.0, 0.0)),
        rect(50.0, 100.0, 50.0, 100.0)
    );
    assert_eq!(
        resize_rect(r, Node::N, p(0.0, 300.0)),
        rect(100.0, 200.0, 200.0, 100.0)
    );
    assert!(is_big_enough(Some(rect(0.0, 0.0, 5.0, 5.0))));
    assert!(!is_big_enough(Some(rect(0.0, 0.0, 4.0, 9.0))));
    assert!(!is_big_enough(None));
}

/// Covers: [F-RGN-04] [F-RGN-05] drag creates a rectangle and, with QuickCapture, the release completes it
#[test]
fn drag_creates_and_quick_capture_completes() {
    let (_, effects) = run(
        &[down(500.0, 500.0), mv(600.0, 560.0), up(600.0, 560.0)],
        &ctx_default(),
    );
    assert_eq!(effects, vec![complete(rect(500.0, 500.0, 100.0, 60.0), None)]);
}

/// Covers: [F-RGN-05] [F-RGN-06] without QuickCapture the release leaves an adjustable selection; a double click inside confirms
#[test]
fn adjust_mode_and_double_click() {
    let ctx = ctx_adjust();
    let (state, effects) = run(&[down(500.0, 500.0), mv(600.0, 560.0), up(600.0, 560.0)], &ctx);
    assert!(effects.is_empty());
    assert_eq!(state.selection, Some(rect(500.0, 500.0, 100.0, 60.0)));
    assert_eq!(state.mode, Mode::Idle);
    assert_eq!(
        reduce(
            &state,
            &Event::DoubleClick {
                point: p(550.0, 530.0)
            },
            &ctx
        )
        .effects
        .len(),
        1
    );
    // A double click outside does nothing
    assert!(
        reduce(&state, &Event::DoubleClick { point: p(10.0, 10.0) }, &ctx)
            .effects
            .is_empty()
    );
}

/// Covers: [F-RGN-04] Shift while dragging makes a square, live on every move
#[test]
fn shift_squares_live() {
    // Shift squares the rectangle while it is being drawn
    let ctx = ctx_adjust();
    let (a, _) = run(&[down(100.0, 400.0), mv_mod(180.0, 440.0, true, false)], &ctx);
    assert_eq!(a.selection, Some(rect(100.0, 400.0, 80.0, 80.0)));
    let (b, _) = run(
        &[
            down(100.0, 400.0),
            mv_mod(180.0, 440.0, true, false),
            mv(180.0, 440.0),
        ],
        &ctx,
    );
    assert_eq!(b.selection, Some(rect(100.0, 400.0, 80.0, 40.0)));
}

/// Covers: [F-RGN-04] Ctrl while dragging moves the rectangle instead of resizing it
#[test]
fn ctrl_moves_the_rectangle() {
    let (state, _) = run(
        &[
            down(500.0, 500.0),
            mv(560.0, 540.0),
            mv_mod(600.0, 560.0, false, true),
        ],
        &ctx_adjust(),
    );
    // The 60 x 40 rectangle followed the pointer by (40, 20)
    assert_eq!(state.selection, Some(rect(540.0, 520.0, 60.0, 40.0)));
}

/// Covers: [F-RGN-05] a click smaller than 5 px falls back to the hovered window, else clears
#[test]
fn tiny_click_falls_back_to_hover() {
    // A tiny click on a hovered window selects that window; on empty space nothing
    let ctx = ctx_adjust();
    let (on_window, _) = run(&[mv(150.0, 150.0), down(150.0, 150.0), up(152.0, 152.0)], &ctx);
    assert_eq!(on_window.selection, Some(rect(100.0, 100.0, 300.0, 200.0)));
    assert_eq!(on_window.selection_window_id.as_deref(), Some("w1"));
    let (empty, _) = run(&[mv(700.0, 700.0), down(700.0, 700.0), up(701.0, 701.0)], &ctx);
    assert_eq!(empty.selection, None);
}

/// Covers: [F-RGN-21] clicking a hovered window selects it and, with QuickCapture, completes with its id
#[test]
fn click_on_window_completes_with_its_id() {
    let (_, effects) = run(
        &[mv(150.0, 150.0), down(150.0, 150.0), up(150.0, 150.0)],
        &ctx_default(),
    );
    assert_eq!(
        effects,
        vec![complete(rect(100.0, 100.0, 300.0, 200.0), Some("w1"))]
    );
}

/// Covers: [F-RGN-21] a press on a hovered window becomes a new rubber-band only after 4 px of movement
#[test]
fn pending_hover_becomes_drag_after_four_pixels() {
    // A press on a window becomes a drag only after 4 px of movement
    let ctx = ctx_adjust();
    let (small, _) = run(&[mv(150.0, 150.0), down(150.0, 150.0), mv(152.0, 152.0)], &ctx);
    assert_eq!(small.mode, Mode::PendingHover);
    assert_eq!(small.selection, Some(rect(100.0, 100.0, 300.0, 200.0)));
    let (far, _) = run(&[mv(150.0, 150.0), down(150.0, 150.0), mv(160.0, 160.0)], &ctx);
    assert_eq!(far.mode, Mode::Creating);
    assert_eq!(far.selection, Some(rect(150.0, 150.0, 10.0, 10.0)));
    assert_eq!(far.selection_window_id, None);
}

/// Covers: [F-RGN-20] window detection can be switched off
#[test]
fn detection_off_has_no_hover() {
    let ctx = make_ctx(|_| {}, |o| o.detect_windows = false);
    assert!(run(&[mv(150.0, 150.0)], &ctx).0.hover.is_none());
}

/// Covers: [F-RGN-01] the pointer is kept on the display
#[test]
fn pointer_is_clamped_to_the_display() {
    assert_eq!(run(&[mv(-50.0, 5000.0)], &ctx_default()).0.pointer, p(0.0, 800.0));
}

fn selected_state(ctx: &OverlayContext) -> OverlayState {
    run(&[down(200.0, 200.0), mv(300.0, 300.0), up(300.0, 300.0)], ctx).0
}

/// Covers: [F-RGN-03] [F-RGN-05] dragging inside moves the selection (kept on the display); dragging a node resizes it
#[test]
fn adjusting_moves_and_resizes() {
    let ctx = ctx_adjust();
    let selected = selected_state(&ctx);
    let (moved, _) = run_from(
        &[down(250.0, 250.0), mv(300.0, 270.0), up(300.0, 270.0)],
        &ctx,
        Some(selected.clone()),
    );
    assert_eq!(moved.selection, Some(rect(250.0, 220.0, 100.0, 100.0)));
    let (resized, _) = run_from(
        &[down(300.0, 300.0), mv(350.0, 340.0), up(350.0, 340.0)],
        &ctx,
        Some(selected.clone()),
    );
    assert_eq!(resized.selection, Some(rect(200.0, 200.0, 150.0, 140.0)));
    // Dragging far outside cannot push the rectangle off the display
    let (far, _) = run_from(&[down(250.0, 250.0), mv(5000.0, 5000.0)], &ctx, Some(selected));
    assert_eq!(far.selection, Some(rect(900.0, 700.0, 100.0, 100.0)));
}

/// Covers: [F-RGN-11] right click removes the selection under the pointer, else cancels the capture
#[test]
fn right_click_removes_or_cancels() {
    // Right-click inside the selection removes it; outside, with the selection kept, it cancels
    let ctx = ctx_adjust();
    let selected = selected_state(&ctx);
    let (removed, _) = run_from(
        &[down_b(250.0, 250.0, Button::Right)],
        &ctx,
        Some(selected.clone()),
    );
    assert_eq!(removed.selection, None);
    let (_, effects) = run_from(&[down_b(900.0, 700.0, Button::Right)], &ctx, Some(selected));
    assert_eq!(effects, vec![Effect::Cancel]);
}

/// Covers: [F-RGN-11] right-press while creating cancels only the creation
#[test]
fn right_press_while_creating_cancels_the_creation() {
    let (state, effects) = run(
        &[
            down(200.0, 200.0),
            mv(300.0, 300.0),
            down_b(300.0, 300.0, Button::Right),
        ],
        &ctx_adjust(),
    );
    assert_eq!(state.selection, None);
    assert_eq!(state.mode, Mode::Idle);
    assert!(effects.is_empty());
}

/// Covers: [F-RGN-12] [F-RGN-13] middle swaps the tool type; X1 captures the whole frozen screen; X2 the monitor under the cursor
#[test]
fn extra_buttons_run_their_actions() {
    let ctx = ctx_adjust();
    assert!(!run(&[down_b(0.0, 0.0, Button::Middle)], &ctx).0.region_tool);
    assert_eq!(
        run(&[down_b(0.0, 0.0, Button::X1)], &ctx).1,
        vec![complete(ctx.virtual_bounds, None)]
    );
    assert_eq!(
        run(&[down_b(0.0, 0.0, Button::X2)], &ctx).1,
        vec![complete(ctx.display_bounds, None)]
    );
}

/// Covers: [F-RGN-14] capture-last-region needs a remembered rectangle
#[test]
fn capture_last_region_needs_a_memory() {
    let configured = make_ctx(
        |c| c.last_region = Some(rect(5.0, 5.0, 50.0, 50.0)),
        |o| o.x1_click = "CaptureLastRegion".into(),
    );
    assert_eq!(
        run(&[down_b(0.0, 0.0, Button::X1)], &configured).1,
        vec![complete(rect(5.0, 5.0, 50.0, 50.0), None)]
    );
    let bare = make_ctx(|_| {}, |o| o.x1_click = "CaptureLastRegion".into());
    assert!(run(&[down_b(0.0, 0.0, Button::X1)], &bare).1.is_empty());
}

/// Covers: [F-RGN-07] ignores keys during the first 500 ms
#[test]
fn keys_wait_for_the_input_delay() {
    let ctx = ctx_adjust();
    assert!(
        run(&[key_at(" ", Phase::Down, 499.0, false, false)], &ctx)
            .1
            .is_empty()
    );
    assert_eq!(
        run(&[key_at(" ", Phase::Down, 500.0, false, false)], &ctx).1,
        vec![complete(ctx.virtual_bounds, None)]
    );
}

/// Covers: [F-RGN-06] [F-RGN-07] Enter confirms a valid selection only; Space captures everything; ~ the monitor
#[test]
fn enter_space_and_tilde() {
    // Enter completes a big enough selection; backtick and tilde take the whole display
    let ctx = ctx_adjust();
    let selected = selected_state(&ctx);
    assert_eq!(
        run_from(&[key("Enter")], &ctx, Some(selected)).1,
        vec![complete(rect(200.0, 200.0, 100.0, 100.0), None)]
    );
    assert!(run(&[key("Enter")], &ctx).1.is_empty());
    assert_eq!(run(&[key("~")], &ctx).1, vec![complete(ctx.display_bounds, None)]);
    assert_eq!(run(&[key("`")], &ctx).1, vec![complete(ctx.display_bounds, None)]);
}

/// Covers: [F-RGN-09] [F-RGN-10] Delete clears, Tab selects the region tool, Ctrl+H toggles the toolbar
#[test]
fn delete_tab_and_ctrl_h() {
    let ctx = ctx_adjust();
    let selected = selected_state(&ctx);
    assert_eq!(run_from(&[key("Delete")], &ctx, Some(selected)).0.selection, None);
    assert!(
        run(&[down_b(0.0, 0.0, Button::Middle), key("Tab")], &ctx)
            .0
            .region_tool
    );
    let (toggled, _) = run(&[key_at("h", Phase::Down, 1000.0, false, true), key("h")], &ctx);
    // Only the Ctrl+H press toggled; a plain h did nothing
    assert!(!toggled.toolbar_visible);
}

/// Covers: [F-RGN-09] Escape asks before it cancels, once per press, and a finished selection stays; a drag in progress just ends
#[test]
fn escape_asks_and_ends_a_drag() {
    let ctx = ctx_adjust();
    let selected = selected_state(&ctx);
    let (first, effects) = run_from(
        &[
            key_at("Escape", Phase::Down, 1000.0, false, false),
            key_at("Escape", Phase::Up, 1000.0, false, false),
        ],
        &ctx,
        Some(selected),
    );
    assert!(first.selection.is_some());
    assert_eq!(effects, vec![Effect::AskCancel]);
    // The button is still down: the drag ends and nothing is asked
    let (dragged, effects) = run(
        &[
            down(100.0, 100.0),
            mv(300.0, 300.0),
            key_at("Escape", Phase::Down, 1000.0, false, false),
        ],
        &ctx,
    );
    assert_eq!((dragged.selection, dragged.mode), (None, Mode::Idle));
    assert!(effects.is_empty());
}

/// Covers: [F-RGN-08] [FS-05-12] arrow keys move the OS cursor by 1 px (Shift 10 px) when it can be warped
#[test]
fn arrows_warp_the_cursor() {
    // With cursor warp the arrows request a warp of 1 px, or 10 px with Shift
    let ctx = ctx_adjust();
    let (start, _) = run(&[mv(100.0, 100.0)], &ctx);
    assert_eq!(
        reduce(&start, &key("ArrowRight"), &ctx).effects,
        vec![Effect::WarpCursor(p(101.0, 100.0))]
    );
    let shifted = key_at("ArrowDown", Phase::Down, 1000.0, true, false);
    assert_eq!(
        reduce(&start, &shifted, &ctx).effects,
        vec![Effect::WarpCursor(p(100.0, 110.0))]
    );
}

/// Covers: [F-RGN-08] [FS-05-12] without cursor warp a virtual crosshair moves inside the overlay and follows an active creation
#[test]
fn arrows_without_warp_move_a_virtual_crosshair() {
    // Without cursor warp the arrows move a virtual crosshair and extend the selection
    let ctx = make_ctx(|c| c.cursor_warp = false, |o| o.quick_capture = false);
    let events = [
        mv(100.0, 100.0),
        down(100.0, 100.0),
        key("ArrowRight"),
        key_at("ArrowDown", Phase::Down, 1000.0, true, false),
    ];
    let (state, _) = run(&events, &ctx);
    assert_eq!(state.pointer, p(101.0, 110.0));
    assert_eq!(state.selection, Some(rect(100.0, 100.0, 1.0, 10.0)));
}

/// Covers: [F-RGN-18] the wheel turns the magnifier on and changes its pixel count by two (odd, 3..35)
#[test]
fn wheel_changes_the_magnifier_count() {
    // The wheel turns the magnifier on and changes its pixel count to an odd value
    let ctx = make_ctx(
        |_| {},
        |o| {
            o.show_magnifier = false;
            o.magnifier_pixel_count = 15;
        },
    );
    let (state, _) = run(&[Event::Wheel { delta_y: 120.0 }], &ctx);
    assert!(state.magnifier_on);
    assert_eq!(state.magnifier_count % 2, 1);
    assert!((3..=35).contains(&state.magnifier_count));
    assert_ne!(state.magnifier_count, 15);
}

/// Covers: [F-RGN-10] number keys capture the matching monitor; a missing monitor does nothing
#[test]
fn number_keys_capture_a_monitor() {
    let second = rect(1000.0, 0.0, 1000.0, 800.0);
    let ctx = make_ctx(
        |c| c.displays = vec![rect(0.0, 0.0, 1000.0, 800.0), second],
        |_| {},
    );
    assert_eq!(run(&[key("2")], &ctx).1, vec![complete(second, None)]);
    assert!(run(&[key("0")], &ctx).1.is_empty());
}

/// Covers: [F-RGN-10] Insert starts a selection at the crosshair and the next Insert finishes it
#[test]
fn insert_acts_as_the_left_button() {
    // Insert starts a selection like a left press and finishes it like a release
    let ctx = make_ctx(|c| c.windows.clear(), |_| {});
    let (started, _) = run(&[mv(100.0, 100.0), key("Insert")], &ctx);
    assert_eq!(started.mode, Mode::Creating);
    let (finished, _) = run_from(&[mv(300.0, 250.0), key("Insert")], &ctx, Some(started));
    assert_eq!(finished.mode, Mode::Idle);
    assert_eq!(finished.selection, Some(rect(100.0, 100.0, 200.0, 150.0)));
}

/// The Studio's pick on the default context (one window at 100,100 300x200 on a 1000x800 display).
fn ctx_studio() -> OverlayContext {
    make_ctx(|c| c.mode = SelectMode::StudioSource, |_| {})
}

/// A drag of the left button.
fn studio_drag(from: (f64, f64), to: (f64, f64)) -> [Event; 4] {
    [
        mv(from.0, from.1),
        down(from.0, from.1),
        mv(to.0, to.1),
        up(to.0, to.1),
    ]
}

/// U-U04-1: drags of an area: towards the top left, outside the display, past the opposite edge, too small.
/// Covers: [F-RL-REC-08]
#[test]
fn a_studio_area_is_normalized_clamped_flipped_and_at_least_32_px() {
    let ctx = ctx_studio();
    type Drag = ((f64, f64), (f64, f64));
    let area = |drags: &[Drag]| {
        let events: Vec<Event> = drags
            .iter()
            .flat_map(|(from, to)| studio_drag(*from, *to))
            .collect();
        let (state, effects) = run(&events, &ctx);
        // An area waits to be confirmed
        assert_eq!(effects, []);
        state.selection.unwrap()
    };
    let drawn = ((700.0, 500.0), (500.0, 400.0));
    assert_eq!(area(&[drawn]), rect(500.0, 400.0, 200.0, 100.0));
    // Moved far beyond the right and lower edge
    assert_eq!(
        area(&[drawn, ((600.0, 450.0), (5000.0, 5000.0))]),
        rect(800.0, 700.0, 200.0, 100.0)
    );
    // The left handle dragged past the right edge
    assert_eq!(
        area(&[drawn, ((500.0, 450.0), (900.0, 450.0))]),
        rect(700.0, 400.0, 200.0, 100.0)
    );
    // 10 px become 32, when drawn and when resized
    assert_eq!(
        area(&[((500.0, 400.0), (510.0, 410.0))]),
        rect(500.0, 400.0, 32.0, 32.0)
    );
    assert_eq!(
        area(&[drawn, ((700.0, 450.0), (510.0, 450.0))]),
        rect(500.0, 400.0, 32.0, 100.0)
    );
}

/// A click takes the window under it, or the display beside every window; an area ends with Enter. Covers: [F-RL-REC-08]
#[test]
fn a_studio_click_takes_a_window_or_the_display_and_enter_the_area() {
    let ctx = ctx_studio();
    let done = |events: &[Event]| run(events, &ctx).1;
    assert_eq!(
        done(&[mv(150.0, 150.0), down(150.0, 150.0), up(150.0, 150.0)]),
        [complete(rect(100.0, 100.0, 300.0, 200.0), Some("w1"))]
    );
    assert_eq!(
        done(&[mv(600.0, 600.0), down(600.0, 600.0), up(600.0, 600.0)]),
        [complete(rect(0.0, 0.0, 1000.0, 800.0), None)]
    );
    // A drag that starts on a window is an area too
    let mut events = studio_drag((150.0, 150.0), (250.0, 250.0)).to_vec();
    events.push(key("Enter"));
    assert_eq!(done(&events), [complete(rect(150.0, 150.0, 100.0, 100.0), None)]);
}
