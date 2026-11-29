use super::*;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect<Physical> {
    Rect::new(x, y, w, h)
}

/// A white frame of `w` x `h` pixels.
fn white(w: u32, h: u32) -> RgbaImage {
    RgbaImage {
        width: w,
        height: h,
        data: vec![255; (w * h * 4) as usize].into(),
    }
}

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// Draws a rectangle from (10,10) to (60,50) with the rectangle tool.
fn draw_rectangle(a: &mut Annotator) {
    a.choose(EditorTool::Rectangle);
    a.press(pt(10.0, 10.0), false, false);
    a.drag(pt(40.0, 30.0), false, false);
    a.release(pt(60.0, 50.0), false, false);
}

/// Covers: [F-RGN-19][S-CAP-01] the toolbar offers every capture-time tool, in the editor's order
#[test]
fn every_capture_tool_is_an_editor_tool() {
    let names: Vec<&str> = annotation_tools().iter().map(|t| t.name()).collect();
    assert_eq!(
        names,
        [
            "Rectangle",
            "Ellipse",
            "Arrow",
            "Line",
            "Freehand",
            "Text",
            "Step",
            "Blur",
            "Pixelate",
            "Highlight"
        ]
    );
}

/// Covers: [F-RGN-19] the toolbar shows no tool as pressed while the rectangle-region tool is active
#[test]
fn the_region_tool_presses_no_annotation_tool() {
    assert_eq!(active_annotation_tool(true, EditorTool::Arrow), None);
    assert_eq!(
        active_annotation_tool(false, EditorTool::Arrow),
        Some(EditorTool::Arrow)
    );
}

/// Covers: [F-RGN-19] the bar sits under the selection, above it near the bottom edge, and at the bottom centre otherwise
#[test]
fn the_toolbar_follows_the_selection() {
    let display = rect(0.0, 0.0, 1000.0, 800.0);
    // 1. No selection, or a gesture in progress: bottom centre
    let centred = toolbar_position(None, display, true);
    assert_eq!(
        (centred.left, centred.top, centred.bottom),
        (290.0, None, Some(12.0))
    );
    let busy = toolbar_position(Some(rect(100.0, 100.0, 200.0, 100.0)), display, false);
    assert_eq!(busy.bottom, Some(12.0));
    // 2. Under the selection with a gap for the nodes
    let under = toolbar_position(Some(rect(100.0, 100.0, 200.0, 100.0)), display, true);
    assert_eq!((under.left, under.top), (100.0, Some(224.0)));
    // 3. Kept on the display at the right edge
    let right = toolbar_position(Some(rect(900.0, 100.0, 90.0, 100.0)), display, true);
    assert_eq!(right.left, 580.0);
    // 4. Near the bottom edge it moves above the selection
    let flipped = toolbar_position(Some(rect(100.0, 700.0, 200.0, 90.0)), display, true);
    assert_eq!(flipped.top, Some(636.0));
}

/// Covers: [F-RGN-19][FS-05-04] a drawn rectangle changes the rendered frame and undo takes it back
#[test]
// Drawing a shape renders annotated pixels and undo returns to the original
fn a_drawn_shape_renders_and_undo_removes_it() {
    // Draw, render, undo
    let frame = white(100, 80);
    let mut a = Annotator::new(&frame).unwrap();
    assert!(a.render().is_none(), "nothing drawn keeps the original texture");
    draw_rectangle(&mut a);
    assert_eq!(a.count(), 1);
    assert!(a.can_undo());
    let drawn = a.render().unwrap();
    assert_eq!((drawn.width, drawn.height), (100, 80));
    assert_ne!(&drawn.data[..], &frame.data[..]);
    a.undo();
    assert_eq!(a.count(), 0);
    assert!(a.render().is_none());
}

/// Covers: [FS-05-04] the confirmed result is the selected part of the annotated frame
#[test]
fn flatten_crops_the_annotated_frame_to_the_selection() {
    let mut a = Annotator::new(&white(100, 80)).unwrap();
    // 1. Nothing drawn: the plain crop is used
    assert!(a.flatten(rect(0.0, 0.0, 50.0, 40.0)).is_none());
    draw_rectangle(&mut a);
    // 2. The size is the selection's and the stroke is inside it
    let part = a.flatten(rect(5.0, 5.0, 60.0, 50.0)).unwrap();
    assert_eq!((part.width, part.height), (60, 50));
    assert!(
        part.data.chunks(4).any(|p| p[..3] != [255, 255, 255]),
        "the stroke is in the crop"
    );
    // 3. A selection outside the frame leaves nothing
    assert!(a.flatten(rect(200.0, 200.0, 10.0, 10.0)).is_none());
    // 4. A selection running off the frame is clamped to it
    let clamped = a.flatten(rect(90.0, 70.0, 50.0, 50.0)).unwrap();
    assert_eq!((clamped.width, clamped.height), (10, 10));
}

/// Covers: [F-RGN-19] the text tool asks for a box on release and the typed text becomes an annotation; blank text creates nothing
#[test]
// Releasing the text tool asks for a box; blank text adds nothing
fn the_text_tool_opens_a_box_and_commits_the_text() {
    // Text tool flow
    let mut a = Annotator::new(&white(200, 100)).unwrap();
    a.choose(EditorTool::Text);
    a.press(pt(20.0, 30.0), false, false);
    let draft = a
        .release(pt(20.0, 30.0), false, false)
        .expect("the text box opens on release");
    assert_eq!(draft.point, pt(20.0, 30.0));
    a.commit_text(&draft, "   ");
    assert_eq!(a.count(), 0);
    a.commit_text(&draft, "Hello");
    assert_eq!(a.count(), 1);
}

/// Covers: [F-RGN-19] Escape first ends a shape in progress; Ctrl+Z (undo) works on committed shapes only
#[test]
// Escape cancels only an in-progress shape
fn escape_ends_the_shape_in_progress_only() {
    // Cancel an in-progress shape
    let mut a = Annotator::new(&white(100, 80)).unwrap();
    assert!(!a.cancel_interaction());
    a.choose(EditorTool::Rectangle);
    a.press(pt(10.0, 10.0), false, false);
    a.drag(pt(30.0, 30.0), false, false);
    assert!(a.is_interacting());
    assert!(a.cancel_interaction());
    assert!(!a.is_interacting());
    assert_eq!(a.count(), 0);
}

/// Covers: [F-RGN-19] returning to the region tool selects; picking an action later restores the last drawing tool
#[test]
// Choosing the region tool remembers the last drawing tool
fn the_last_drawing_tool_comes_back() {
    // Tool memory
    let mut a = Annotator::new(&white(10, 10)).unwrap();
    a.choose(EditorTool::Ellipse);
    a.choose_region();
    assert_eq!(a.tool(), EditorTool::Select);
    a.ensure_drawing_tool();
    assert_eq!(a.tool(), EditorTool::Ellipse);
}

/// Covers: [F-RGN-19][PS-15] a frame that is not a picture builds no annotator, so the plain overlay still works
#[test]
fn a_zero_frame_builds_no_annotator() {
    assert!(Annotator::new(&white(0, 0)).is_none());
}
