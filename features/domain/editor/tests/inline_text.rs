//! The Text tool on the real editor window with real clicks: the button goes down in one frame and up in a later one, as a hand
//! does it. Spec: owner review 2026-12-28 #2 (draw a box, type into it, long text goes to the next line) and #3 (choosing another
//! tool ends the text at once), on top of [F-ED-08] and [F-ED-25] (a click elsewhere finishes a text and starts the next).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_annotations::{Annotation, AnnotationType, Kind, text_inset};
use sx_editor_core::EditorTool;
use sx_feature_editor::ui::EditorWindow;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::TestKernel;
use sx_kernel::{KernelBuilder, ReadView};
use sx_raster::RgbaImage;
use sx_shell::intents::Intents;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The size of the picture: it fits the 1400 x 900 window at 100 %.
const PICTURE: (u32, u32) = (800, 600);

/// The window and what it needs to draw.
struct Rig {
    window: EditorWindow,
    theme: Theme,
    i18n: I18n,
    view: ReadView,
    intents: Intents,
    _kernel: TestKernel,
}

/// The editor window with a white picture and the tool `tool`.
fn editor(tool: EditorTool) -> Harness<'static, Rig> {
    // 1. A window with the picture and the tool
    let mut window = EditorWindow::new(false);
    let (w, h) = PICTURE;
    window
        .state_mut()
        .load_picture(RgbaImage::new(w, h, vec![255; (w * h * 4) as usize]).unwrap());
    window.state_mut().core.set_active_tool(tool);
    // 2. The strings, then the harness around the window
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
        .unwrap();
    let kernel = TestKernel::with(KernelBuilder::new()).start().unwrap();
    let rig = Rig {
        window,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
        view: kernel.view(),
        intents: Intents::default(),
        _kernel: kernel,
    };
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 900.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, rig: &mut Rig| {
                rig.theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                let mut cx = WindowCx {
                    theme: &rig.theme,
                    view: &rig.view,
                    i18n: &rig.i18n,
                    intents: &mut rig.intents,
                };
                rig.window.show(ui, &mut cx);
            },
            rig,
        );
    h.input_mut().focused = true;
    h.run_steps(3);
    h
}

/// Where a point of the picture is on the screen.
fn on_screen(h: &mut Harness<'_, Rig>, x: f64, y: f64) -> Pos2 {
    let canvas = h.get_by(|n| n.author_id() == Some("editor-canvas")).rect().min;
    let view = h.state_mut().window.state_mut().viewport();
    pos2(
        canvas.x + x.mul_add(view.zoom, view.offset_x) as f32,
        canvas.y + y.mul_add(view.zoom, view.offset_y) as f32,
    )
}

/// The left button goes down or up at `pos`, then two frames.
fn button(h: &mut Harness<'_, Rig>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(pos));
    h.run_steps(1);
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    });
    h.run_steps(2);
}

/// Presses at one point of the picture and lets go at another (the same one for a click).
fn drag(h: &mut Harness<'_, Rig>, from: (f64, f64), to: (f64, f64)) {
    let (start, end) = (on_screen(h, from.0, from.1), on_screen(h, to.0, to.1));
    button(h, start, true);
    button(h, end, false);
}

/// Presses and releases the button with this id, in different frames.
fn press_button(h: &mut Harness<'_, Rig>, id: &str) {
    let pos = h.get_by(|n| n.author_id() == Some(id)).rect().center();
    button(h, pos, true);
    button(h, pos, false);
}

/// Types into whatever has the keyboard.
fn type_text(h: &mut Harness<'_, Rig>, text: &str) {
    h.event(Event::Text(text.to_owned()));
    h.run_steps(2);
}

/// The rectangle of the open text box; `None` when none is open.
fn box_rect(h: &Harness<'_, Rig>) -> Option<egui::Rect> {
    h.query_by(|n| n.author_id() == Some("inline-text"))
        .map(|n| n.rect())
}

/// The annotations of the document.
fn annotations(h: &mut Harness<'_, Rig>) -> Vec<Annotation> {
    h.state_mut().window.state_mut().core.annotations().to_vec()
}

/// The words of a text annotation.
fn words(a: &Annotation) -> &str {
    // Only texts are looked at here
    let Kind::Text { text, .. } = &a.kind else {
        panic!("a text was expected, got {:?}", a.kind);
    };
    text
}

/// Covers: [F-ED-08] owner review #2: after a real click the box stays open and takes the typed words
#[test]
fn a_click_with_the_text_tool_leaves_an_open_box_that_takes_the_typing() {
    let mut h = editor(EditorTool::Text);
    drag(&mut h, (100.0, 250.0), (100.0, 250.0));
    assert!(box_rect(&h).is_some(), "no text box after the click");
    type_text(&mut h, "hello");
    // A click elsewhere finishes it
    drag(&mut h, (400.0, 500.0), (400.0, 500.0));
    let list = annotations(&mut h);
    assert_eq!(list.iter().map(words).collect::<Vec<_>>(), ["hello"]);
}

/// Covers: [F-ED-08] owner review #2: a drag draws the box: the input is as wide as the box and starts at its corner
#[test]
fn a_drag_draws_the_box_the_text_goes_into() {
    let mut h = editor(EditorTool::Text);
    let (from, to) = (on_screen(&mut h, 100.0, 200.0), on_screen(&mut h, 400.0, 320.0));
    drag(&mut h, (100.0, 200.0), (400.0, 320.0));
    let shown = box_rect(&h).expect("the drawn box is open");
    let wanted = egui::Rect::from_two_pos(from, to);
    // The input fills the drawn box (1 px for rounding)
    assert!(
        (shown.min - wanted.min).length() <= 1.5 && (shown.max - wanted.max).length() <= 1.5,
        "the input is at {shown:?}, the drawn box at {wanted:?}"
    );
}

/// Covers: [F-ED-08] owner review #2: the box shows while it is drawn, before the button is up
#[test]
fn the_box_shows_while_it_is_drawn() {
    // The outline is a rectangle shape of the drawn size on the canvas
    let outline = |h: &Harness<'_, Rig>, want: egui::Rect| {
        h.output().shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width > 0.0
                && (r.rect.min - want.min).length() <= 1.5
                && (r.rect.max - want.max).length() <= 1.5)
        })
    };
    let mut h = editor(EditorTool::Text);
    let (from, to) = (on_screen(&mut h, 100.0, 200.0), on_screen(&mut h, 400.0, 320.0));
    let want = egui::Rect::from_two_pos(from, to);
    button(&mut h, from, true);
    assert!(!outline(&h, want));
    h.event(Event::PointerMoved(to));
    h.run_steps(2);
    assert!(outline(&h, want), "nothing shows the box during the drag");
    assert!(box_rect(&h).is_none(), "the input waits for the release");
}

/// Covers: [F-ED-08] owner review #2: a drag from the bottom right to the top left draws the same box
#[test]
fn a_box_can_be_drawn_backwards() {
    let mut h = editor(EditorTool::Text);
    let corner = on_screen(&mut h, 100.0, 200.0);
    // From the bottom right to the top left
    drag(&mut h, (400.0, 320.0), (100.0, 200.0));
    let shown = box_rect(&h).expect("the drawn box is open");
    assert!(
        (shown.min - corner).length() <= 1.5,
        "the input starts at {:?}",
        shown.min
    );
}

/// Covers: [F-ED-08] owner review #2: too many words for one line go to the next line, in the finished text too: it keeps the width
/// of the drawn box and is as tall as its lines
#[test]
fn long_text_wraps_inside_the_drawn_box_and_the_finished_text_keeps_its_width() {
    let mut h = editor(EditorTool::Text);
    drag(&mut h, (100.0, 200.0), (400.0, 260.0));
    let line = box_rect(&h).unwrap().height();
    type_text(
        &mut h,
        "one two three four five six seven eight nine ten eleven twelve",
    );
    let shown = box_rect(&h).unwrap();
    // The input did not get wider; it got taller, because the words are on several lines
    assert!(
        (shown.width() - 300.0).abs() <= 1.5,
        "the input is {} wide",
        shown.width()
    );
    assert!(shown.height() > line, "the input stayed {line} high");
    h.key_press_modifiers(Modifiers::CTRL, Key::Enter);
    h.run_steps(2);
    let list = annotations(&mut h);
    assert_eq!(list.len(), 1);
    let (a, size) = (&list[0], font_size(&list[0]));
    assert_eq!(
        (a.start_point.x, a.end_point.x),
        (100.0, 400.0),
        "the drawn width is kept"
    );
    // At least two lines of text and the padding fit into the box
    let height = a.end_point.y - a.start_point.y - 2.0 * text_inset(a.stroke_width);
    assert!(height >= 2.0 * size, "{height} is less than two lines of {size}");
}

/// The font size of a text annotation.
fn font_size(a: &Annotation) -> f64 {
    // Only texts are looked at here
    let Kind::Text { font_size, .. } = &a.kind else {
        panic!("a text was expected, got {:?}", a.kind);
    };
    *font_size
}

/// Covers: [F-ED-25] owner review #2: a wrapped text that is edited again keeps the width of its box
#[test]
fn editing_a_wrapped_text_keeps_its_width() {
    let mut h = editor(EditorTool::Text);
    // A box too narrow for the words, so they wrap
    drag(&mut h, (100.0, 200.0), (400.0, 260.0));
    type_text(&mut h, "one two three four five six seven eight nine ten");
    h.key_press_modifiers(Modifiers::CTRL, Key::Enter);
    h.run_steps(2);
    // A double click on the text opens it again
    let at = on_screen(&mut h, 130.0, 225.0);
    button(&mut h, at, true);
    button(&mut h, at, false);
    button(&mut h, at, true);
    button(&mut h, at, false);
    assert!(box_rect(&h).is_some(), "the double click opens the text");
    type_text(&mut h, " more");
    h.key_press_modifiers(Modifiers::CTRL, Key::Enter);
    h.run_steps(2);
    let list = annotations(&mut h);
    assert_eq!(list.len(), 1);
    assert!(words(&list[0]).contains("more"));
    assert_eq!((list[0].start_point.x, list[0].end_point.x), (100.0, 400.0));
}

/// Covers: [F-ED-05] owner review #3: choosing Step closes the text input at once, keeps the typed words, and the very first click
/// places a step
#[test]
fn choosing_another_tool_ends_the_text_and_the_first_click_uses_that_tool() {
    let mut h = editor(EditorTool::Text);
    drag(&mut h, (100.0, 250.0), (100.0, 250.0));
    type_text(&mut h, "note");
    // Step is chosen while the input is open
    press_button(&mut h, "tb-Step");
    assert!(
        box_rect(&h).is_none(),
        "the text input is still open after Step was chosen"
    );
    drag(&mut h, (500.0, 400.0), (500.0, 400.0));
    let types: Vec<AnnotationType> = annotations(&mut h)
        .iter()
        .map(Annotation::annotation_type)
        .collect();
    assert_eq!(types, [AnnotationType::Text, AnnotationType::Number]);
    assert!(box_rect(&h).is_none(), "the click with Step opened a text input");
}

/// Covers: [F-ED-05] owner review #3: an empty input leaves nothing behind when another tool is chosen
#[test]
fn choosing_another_tool_with_an_empty_text_adds_no_text() {
    let mut h = editor(EditorTool::Text);
    drag(&mut h, (100.0, 250.0), (100.0, 250.0));
    // Nothing was typed when Step is chosen
    press_button(&mut h, "tb-Step");
    assert!(box_rect(&h).is_none());
    drag(&mut h, (100.0, 250.0), (100.0, 250.0));
    let types: Vec<AnnotationType> = annotations(&mut h)
        .iter()
        .map(Annotation::annotation_type)
        .collect();
    assert_eq!(types, [AnnotationType::Number]);
}

/// Covers: [F-ED-08] Escape in the text input finishes the text; it does not leave the editor
#[test]
fn escape_in_the_input_finishes_the_text_only() {
    let mut h = editor(EditorTool::Text);
    drag(&mut h, (100.0, 250.0), (100.0, 250.0));
    type_text(&mut h, "kept");
    // Escape belongs to the input
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(box_rect(&h).is_none());
    assert_eq!(
        annotations(&mut h).iter().map(words).collect::<Vec<_>>(),
        ["kept"]
    );
    assert!(
        h.query_by(|n| n.author_id() == Some("s-ed-04")).is_none(),
        "Escape asked to leave"
    );
    assert!(
        h.state_mut().intents.drain().is_empty(),
        "Escape closed the editor"
    );
}

/// Covers: [F-ED-05] owner review #3: a press on a toolbar button belongs to the button: nothing is drawn on the picture behind it
#[test]
fn a_press_on_a_tool_button_draws_nothing_behind_the_toolbar() {
    let mut h = editor(EditorTool::Step);
    press_button(&mut h, "tb-Rectangle");
    assert_eq!(
        h.state_mut().window.state_mut().core.active_tool(),
        EditorTool::Rectangle
    );
    assert_eq!(
        annotations(&mut h),
        [],
        "the press on the toolbar placed a step under it"
    );
}
