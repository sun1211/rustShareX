//! Region overlay behaviour: pure decisions from the overlay's reported state.
//!
//! Original: `RegionCaptureWindow.RunCaptureAction`, `RunAnnotationCaptureAction`, the pointer handlers.
//! Ported from: `$TS features/capture/region-actions.ts`, `domain/rules/regions.ts`, `region-annotation.ts`.

use sx_geometry::{Physical, Rect};

/// Pointer input is ignored for this long after the overlay opens (accidental clicks).
pub const REGION_INPUT_DELAY_MS: u64 = 500;
/// A press on a hovered window turns into a rubber-band drag after moving this many pixels.
pub const PENDING_HOVER_DRAG_THRESHOLD: f64 = 4.0;
/// `RegionCaptureOptions.MinimumSize`.
pub const MINIMUM_REGION_SIZE: f64 = 5.0;

/// Smallest side of an area the Studio records (X19).
pub const MINIMUM_AREA_SIZE: f64 = 32.0;

/// `area` with both sides at least [`MINIMUM_AREA_SIZE`] and on whole pixels, moved back when it leaves `bounds`.
pub fn grow_to_minimum_area(area: Rect<Physical>, bounds: Rect<Physical>) -> Rect<Physical> {
    // One axis: position and size
    let axis = |at: f64, size: f64, low: f64, room: f64| {
        let size = size.round().max(MINIMUM_AREA_SIZE).min(room);
        (at.round().min(low + room - size).max(low), size)
    };
    let (x, width) = axis(area.x, area.width, bounds.x, bounds.width);
    let (y, height) = axis(area.y, area.height, bounds.y, bounds.height);
    Rect::new(x, y, width, height)
}

/// Whether a region is at least the minimum size in both directions.
pub fn is_region_big_enough(width: f64, height: f64) -> bool {
    width >= MINIMUM_REGION_SIZE && height >= MINIMUM_REGION_SIZE
}

/// The configured actions of the extra mouse buttons (stored as names; unknown names do nothing).
#[derive(Clone, Debug, Default)]
pub struct RegionActionOptions {
    /// Right click.
    pub right_click: String,
    /// Middle click.
    pub middle_click: String,
    /// X1 (back) button.
    pub x1_click: String,
    /// X2 (forward) button.
    pub x2_click: String,
}

/// A mouse button with a configurable action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    /// Right.
    Right,
    /// Middle.
    Middle,
    /// X1.
    X1,
    /// X2.
    X2,
}

/// The configured action name of a button.
pub fn action_for_button(button: MouseButton, options: &RegionActionOptions) -> &str {
    // One option per button
    match button {
        MouseButton::Right => &options.right_click,
        MouseButton::Middle => &options.middle_click,
        MouseButton::X1 => &options.x1_click,
        MouseButton::X2 => &options.x2_click,
    }
}

/// Which tool family is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    /// The rectangle tool.
    Region,
    /// The annotation tools.
    Annotation,
}

/// What the overlay does for an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionActionOutcome {
    /// Nothing.
    Nothing,
    /// Cancel the capture.
    CancelCapture,
    /// Clear the selection.
    ClearSelection,
    /// Delete the annotation under the pointer.
    DeleteAnnotation,
    /// Switch the active tool family.
    ActivateTool(ToolKind),
    /// Capture the whole virtual screen.
    CaptureFullscreen,
    /// Capture the monitor under the pointer.
    CaptureActiveMonitor,
    /// Capture the last region.
    CaptureLastRegion,
}

/// What the overlay reports.
#[derive(Clone, Copy, Debug)]
pub struct RegionActionContext {
    /// A selection of at least the minimum size exists.
    pub has_valid_selection: bool,
    /// The pointer is inside that selection.
    pub pointer_inside_selection: bool,
    /// The rectangle tool (true) or the annotation tools (false) are active.
    pub region_tool_active: bool,
}

/// `RunCaptureAction`.
pub fn plan_region_action(action: &str, ctx: RegionActionContext) -> RegionActionOutcome {
    let removable = ctx.has_valid_selection && ctx.pointer_inside_selection;
    // One outcome per action name; "None" and names this build does not know do nothing
    match action {
        "CancelCapture" => RegionActionOutcome::CancelCapture,
        // Remove the selection under the pointer first; with nothing to remove the capture is cancelled
        "RemoveShapeCancelCapture" if removable => RegionActionOutcome::ClearSelection,
        "RemoveShapeCancelCapture" => RegionActionOutcome::CancelCapture,
        "RemoveShape" if removable => RegionActionOutcome::ClearSelection,
        // Toggle between the rectangle tool and the annotation tools
        "SwapToolType" if ctx.region_tool_active => RegionActionOutcome::ActivateTool(ToolKind::Annotation),
        "SwapToolType" => RegionActionOutcome::ActivateTool(ToolKind::Region),
        "CaptureFullscreen" => RegionActionOutcome::CaptureFullscreen,
        "CaptureActiveMonitor" => RegionActionOutcome::CaptureActiveMonitor,
        "CaptureLastRegion" => RegionActionOutcome::CaptureLastRegion,
        _ => RegionActionOutcome::Nothing,
    }
}

/// `RunAnnotationCaptureAction`: in annotation mode the remove actions work on the annotation under the pointer.
pub fn plan_annotation_action(
    action: &str,
    annotation_under_pointer: bool,
    ctx: RegionActionContext,
) -> RegionActionOutcome {
    // Only the two remove actions change meaning; everything else is the same as in region mode
    match action {
        "RemoveShapeCancelCapture" if annotation_under_pointer => RegionActionOutcome::DeleteAnnotation,
        "RemoveShapeCancelCapture" => RegionActionOutcome::CancelCapture,
        "RemoveShape" if annotation_under_pointer => RegionActionOutcome::DeleteAnnotation,
        "RemoveShape" => RegionActionOutcome::Nothing,
        _ => plan_region_action(action, ctx),
    }
}

/// What a left-button press does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressAction {
    /// Resize the selection.
    Resize,
    /// Move the selection.
    Move,
    /// Take the hovered window as the selection.
    AdoptHover,
    /// Start a new rectangle.
    Create,
}

/// The state a press is decided from.
#[derive(Clone, Copy, Debug)]
pub struct PressState {
    /// The pointer is on a resize node.
    pub on_resize_node: bool,
    /// A valid selection exists.
    pub has_valid_selection: bool,
    /// The pointer is inside the selection.
    pub pointer_inside_selection: bool,
    /// A hovered window exists.
    pub hover_is_valid: bool,
}

/// The left-button press handler. Order matters: a resize node, then moving a valid selection, then the hover.
pub fn decide_press_action(s: PressState) -> PressAction {
    // Resize handles come first
    if s.on_resize_node {
        return PressAction::Resize;
    }
    // Pressing inside a valid selection moves it
    if s.has_valid_selection && s.pointer_inside_selection {
        return PressAction::Move;
    }
    // A hovered window becomes the selection
    if s.hover_is_valid {
        return PressAction::AdoptHover;
    }
    PressAction::Create
}

/// A press on a hovered window becomes a drag once the pointer moved this far.
pub fn hover_press_becomes_drag(press: (f64, f64), point: (f64, f64)) -> bool {
    (point.0 - press.0).hypot(point.1 - press.1) >= PENDING_HOVER_DRAG_THRESHOLD
}

/// What the selection becomes after a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseSelection {
    /// Unchanged.
    Keep,
    /// The hovered window.
    UseHover,
    /// Nothing.
    Clear,
}

/// What happens next after a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseNext {
    /// The capture finishes right away (QuickCapture).
    Complete,
    /// The user adjusts the selection first.
    Adjust,
}

/// The release state.
#[derive(Clone, Copy, Debug)]
pub struct ReleaseState {
    /// Selection width.
    pub width: f64,
    /// Selection height.
    pub height: f64,
    /// A hovered window exists.
    pub hover_is_valid: bool,
    /// The hovered window is big enough.
    pub hover_big_enough: bool,
    /// QuickCapture is on.
    pub quick_capture: bool,
}

/// The release handler: selections under 5 px fall back to the hovered window, then QuickCapture decides.
pub fn decide_release(s: ReleaseState) -> (ReleaseSelection, ReleaseNext) {
    let big_enough = is_region_big_enough(s.width, s.height);
    // 1. Too small a rectangle (a click): use the hovered window, or nothing
    let selection = if big_enough {
        ReleaseSelection::Keep
    } else if s.hover_is_valid {
        ReleaseSelection::UseHover
    } else {
        ReleaseSelection::Clear
    };
    // 2. After that, is there a valid selection?
    let valid = selection == ReleaseSelection::Keep
        || (selection == ReleaseSelection::UseHover && s.hover_big_enough);
    // Only a valid selection with QuickCapture completes
    let next = if valid && s.quick_capture {
        ReleaseNext::Complete
    } else {
        ReleaseNext::Adjust
    };
    (selection, next)
}

/// The capture-time annotation tools in toolbar order.
pub const REGION_ANNOTATION_TOOLS: [&str; 10] = [
    "Rectangle",
    "Ellipse",
    "Arrow",
    "Line",
    "Freehand",
    "Text",
    "Step",
    "Blur",
    "Pixelate",
    "Highlight",
];

/// Whether the overlay offers annotation tools: the capture kind allows it and the disable setting is off.
pub fn is_region_annotation_enabled(allow_annotation: bool, disabled_by_setting: bool) -> bool {
    allow_annotation && !disabled_by_setting
}

/// `clampToVirtualScreen`: the region inside the screen, `None` when nothing remains.
pub fn clamp_to_virtual_screen(
    region: Rect<Physical>,
    virtual_screen: Rect<Physical>,
) -> Option<Rect<Physical>> {
    let clipped = region.intersect(&virtual_screen);
    (!clipped.is_empty()).then_some(clipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTX: RegionActionContext = RegionActionContext {
        has_valid_selection: true,
        pointer_inside_selection: true,
        region_tool_active: true,
    };

    fn options() -> RegionActionOptions {
        RegionActionOptions {
            right_click: "RemoveShapeCancelCapture".into(),
            middle_click: "SwapToolType".into(),
            x1_click: "CaptureFullscreen".into(),
            x2_click: "CaptureActiveMonitor".into(),
        }
    }

    /// U-U04-1: the smallest area is 32 px and stays on its display. Covers: [F-RL-REC-08]
    #[test]
    fn an_area_grows_to_32_pixels_inside_its_display() {
        let display = Rect::new(-300.0, 0.0, 300.0, 200.0);
        let grown = |x, y, w, h| grow_to_minimum_area(Rect::new(x, y, w, h), display);
        assert_eq!(
            grown(-200.0, 50.0, 10.0, 10.0),
            Rect::new(-200.0, 50.0, 32.0, 32.0)
        );
        // At the right and lower edge there is no room to grow into
        assert_eq!(
            grown(-10.0, 190.0, 10.0, 10.0),
            Rect::new(-32.0, 168.0, 32.0, 32.0)
        );
        // A larger one keeps its size, on whole pixels
        assert_eq!(
            grown(-200.4, 50.0, 100.2, 33.0),
            Rect::new(-200.0, 50.0, 100.0, 33.0)
        );
    }

    /// Covers: [FS-05-03]
    #[test]
    fn maps_each_mouse_button_to_its_configured_action() {
        // Ported: capture.test.ts "maps each mouse button to its configured action"
        let o = options();
        assert_eq!(
            action_for_button(MouseButton::Right, &o),
            "RemoveShapeCancelCapture"
        );
        assert_eq!(action_for_button(MouseButton::Middle, &o), "SwapToolType");
        assert_eq!(action_for_button(MouseButton::X1, &o), "CaptureFullscreen");
        assert_eq!(action_for_button(MouseButton::X2, &o), "CaptureActiveMonitor");
    }

    /// Covers: [FS-05-03]
    #[test]
    fn runs_each_action() {
        // Ported: capture.test.ts "runs each action: remove selection, cancel, swap tools, …"
        use RegionActionOutcome as O;
        let outside = RegionActionContext {
            pointer_inside_selection: false,
            ..CTX
        };
        let none = RegionActionContext {
            has_valid_selection: false,
            ..CTX
        };
        assert_eq!(plan_region_action("None", CTX), O::Nothing);
        assert_eq!(plan_region_action("CancelCapture", CTX), O::CancelCapture);
        assert_eq!(
            plan_region_action("RemoveShapeCancelCapture", CTX),
            O::ClearSelection
        );
        assert_eq!(
            plan_region_action("RemoveShapeCancelCapture", outside),
            O::CancelCapture
        );
        assert_eq!(
            plan_region_action("RemoveShapeCancelCapture", none),
            O::CancelCapture
        );
        assert_eq!(plan_region_action("RemoveShape", CTX), O::ClearSelection);
        assert_eq!(plan_region_action("RemoveShape", outside), O::Nothing);
        assert_eq!(
            plan_region_action("SwapToolType", CTX),
            O::ActivateTool(ToolKind::Annotation)
        );
        let swapped = RegionActionContext {
            region_tool_active: false,
            ..CTX
        };
        assert_eq!(
            plan_region_action("SwapToolType", swapped),
            O::ActivateTool(ToolKind::Region)
        );
        assert_eq!(plan_region_action("CaptureFullscreen", CTX), O::CaptureFullscreen);
        assert_eq!(
            plan_region_action("CaptureActiveMonitor", CTX),
            O::CaptureActiveMonitor
        );
        assert_eq!(plan_region_action("CaptureLastRegion", CTX), O::CaptureLastRegion);
        // A name from a newer ShareX, and the empty name, do nothing
        assert_eq!(plan_region_action("SomethingNew", CTX), O::Nothing);
        assert_eq!(plan_region_action("", CTX), O::Nothing);
    }

    /// Covers: [F-RGN-09]
    #[test]
    fn annotation_mode_removes_the_annotation_first() {
        // Ported: capture.test.ts "in annotation mode the remove actions delete the annotation under the pointer first"
        use RegionActionOutcome as O;
        assert_eq!(
            plan_annotation_action("RemoveShapeCancelCapture", true, CTX),
            O::DeleteAnnotation
        );
        assert_eq!(
            plan_annotation_action("RemoveShapeCancelCapture", false, CTX),
            O::CancelCapture
        );
        assert_eq!(
            plan_annotation_action("RemoveShape", true, CTX),
            O::DeleteAnnotation
        );
        assert_eq!(plan_annotation_action("RemoveShape", false, CTX), O::Nothing);
        assert_eq!(
            plan_annotation_action("CaptureFullscreen", false, CTX),
            O::CaptureFullscreen
        );
    }

    /// Covers: [FS-05-10]
    #[test]
    fn decides_a_press() {
        // Order matters: resize node, then move, then hover, else a new rectangle
        let base = PressState {
            on_resize_node: false,
            has_valid_selection: false,
            pointer_inside_selection: false,
            hover_is_valid: false,
        };
        let all = PressState {
            on_resize_node: true,
            has_valid_selection: true,
            pointer_inside_selection: true,
            hover_is_valid: true,
        };
        assert_eq!(decide_press_action(all), PressAction::Resize);
        let inside = PressState {
            on_resize_node: false,
            ..all
        };
        assert_eq!(decide_press_action(inside), PressAction::Move);
        let hover = PressState {
            pointer_inside_selection: false,
            ..inside
        };
        assert_eq!(decide_press_action(hover), PressAction::AdoptHover);
        assert_eq!(decide_press_action(base), PressAction::Create);
    }

    /// Covers: [FS-05-10]
    #[test]
    fn a_hover_press_becomes_a_drag_after_4_pixels() {
        assert!(!hover_press_becomes_drag((0.0, 0.0), (3.0, 0.0)));
        assert!(hover_press_becomes_drag((0.0, 0.0), (4.0, 0.0)));
        assert!(hover_press_becomes_drag((0.0, 0.0), (3.0, 3.0)));
    }

    /// Covers: [FS-05-10]
    #[test]
    fn a_small_release_falls_back_to_the_hovered_window() {
        // Ported: capture.test.ts "a release under 5 px falls back to the hovered window; QuickCapture completes right away"
        let mk = |w, h, hv, hb, q| {
            decide_release(ReleaseState {
                width: w,
                height: h,
                hover_is_valid: hv,
                hover_big_enough: hb,
                quick_capture: q,
            })
        };
        use {ReleaseNext::*, ReleaseSelection::*};
        assert_eq!(mk(300.0, 200.0, true, true, true), (Keep, Complete));
        assert_eq!(mk(300.0, 200.0, true, true, false), (Keep, Adjust));
        assert_eq!(mk(4.0, 200.0, true, true, true), (UseHover, Complete));
        assert_eq!(mk(4.0, 200.0, true, false, true), (UseHover, Adjust));
        assert_eq!(mk(2.0, 2.0, false, false, true), (Clear, Adjust));
        // Boundary: exactly 5 is big enough
        assert!(is_region_big_enough(5.0, 5.0));
        assert!(!is_region_big_enough(5.0, 4.9));
    }

    /// Covers: [F-RGN-19]
    #[test]
    fn annotation_tools_and_switches() {
        // Ported: capture.test.ts "offers the drawing tools and is off when the capture kind or the setting disables it"
        assert_eq!(REGION_ANNOTATION_TOOLS[0], "Rectangle");
        assert_eq!(REGION_ANNOTATION_TOOLS[9], "Highlight");
        assert_eq!(
            [
                is_region_annotation_enabled(true, false),
                is_region_annotation_enabled(false, false),
                is_region_annotation_enabled(true, true)
            ],
            [true, false, false]
        );
        let screen = Rect::<Physical>::new(0.0, 0.0, 100.0, 100.0);
        assert_eq!(
            clamp_to_virtual_screen(Rect::new(90.0, 0.0, 50.0, 10.0), screen),
            Some(Rect::new(90.0, 0.0, 10.0, 10.0))
        );
        assert_eq!(
            clamp_to_virtual_screen(Rect::new(200.0, 0.0, 5.0, 5.0), screen),
            None
        );
    }
}
