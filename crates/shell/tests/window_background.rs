//! F3: every window the shell opens is painted on the theme's window background, not on the bare clear colour (S-PIPE-01,
//! S-PIPE-02, S-PIPE-03, S-UPL-04 and S-TOOL-28 are the windows seen black in `target/parity/rust/*.dark.png`).
//!
//! Spec: the Electron window is `.win { background: var(--sx-color-bg-app) }` (`docs/design/v2/sharex-design.html:430`), which is
//! `#131417` in the dark theme (html:109) and `#F2F3F6` in the light theme (html:147); the content of a window is drawn on it.
//! The numbers are written out by hand, not read from the theme.
//!
//! How it is measured: the shell opens each kind with a probe as its content, through the real `Shell::ui_frame`. The probe is
//! drawn in the root ui of an OS window (the pretend eframe of `window_sizes.rs` runs each viewport as a root ui with no panel
//! and no window frame, as eframe does) and reads the shapes that were painted in its layer *before* it drew anything: what the
//! shell itself put under the content. The colour under a point is the topmost opaque rectangle that contains it. The harness
//! has no renderer, so a window with nothing under its content is a window whose pixels are the clear colour (black in the
//! parity pictures).
//!
//! The control is the main window placeholder, which the shell fills with the background today.
//!
//! Covers: [F3][F-APP-01]

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod support;

use egui::{
    Color32, Context, Pos2, RawInput, Rect, Shape, Ui, Vec2, ViewportId, ViewportIdMap, ViewportInfo,
};
use std::cell::RefCell;
use std::rc::Rc;
use support::shell_with;
use sx_kernel::scheduler::FakeClock;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_shell::{Shell, ViewportKind};

/// `--sx-color-bg-app`, dark theme (html:109).
const BG_APP_DARK: Color32 = Color32::from_rgb(0x13, 0x14, 0x17);
/// `--sx-color-bg-app`, light theme (html:147).
const BG_APP_LIGHT: Color32 = Color32::from_rgb(0xF2, 0xF3, 0xF6);

/// The windows seen black: S-PIPE-01, S-PIPE-02, S-PIPE-03, S-UPL-04, S-TOOL-28.
const BLACK_WINDOWS: [ViewportKind; 5] = [
    ViewportKind::AfterCapture,
    ViewportKind::BeforeUpload,
    ViewportKind::AfterUpload,
    ViewportKind::TextUpload,
    ViewportKind::NetworkMonitor,
];

/// What the probe saw when its window drew it.
struct Capture {
    /// The area the content may draw in (the whole window).
    area: Rect,
    /// The shapes painted in the window's layer before the content drew anything.
    before: Vec<Shape>,
    /// Where the content's own label went.
    label: Rect,
}

/// Window content that draws one label and remembers what was under it.
struct Probe {
    seen: Rc<RefCell<Option<Capture>>>,
    /// It asks for a see-through window, as the frame of the recorder does.
    see_through: bool,
}

/// Adds `shape` to `out`, unpacking nested lists.
fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
    // A list holds more shapes: unpack it, everything else is kept as it is
    if let Shape::Vec(inner) = shape {
        inner.iter().for_each(|s| flatten(s, out));
    } else {
        out.push(shape.clone());
    }
}

/// The shapes painted so far in the layer of `ui`.
fn painted_so_far(ui: &Ui) -> Vec<Shape> {
    let layer = ui.layer_id();
    let mut shapes = Vec::new();
    ui.ctx().graphics(|g| {
        // The window's content and whatever the shell put under it are in the root layer of the window
        if let Some(list) = g.get(layer) {
            list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
        }
    });
    shapes
}

impl WindowContent for Probe {
    fn configure(&self, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        builder.with_transparent(self.see_through)
    }

    fn show(&mut self, ui: &mut Ui, _cx: &mut WindowCx<'_>) {
        // What is under the content: everything painted before the first widget
        let before = painted_so_far(ui);
        let area = ui.max_rect();
        let label = ui.label("probe").rect;
        *self.seen.borrow_mut() = Some(Capture { area, before, label });
    }
}

/// A desktop context (`embed_viewports` off, as eframe sets it) whose renderer runs the content of an immediate viewport as the
/// root ui of an OS window of the size the shell asked for (as in `window_sizes.rs`, with the size added).
fn desktop_context() -> Context {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    // The pretend eframe: one pass of the viewport, which runs its content
    Context::set_immediate_viewport_renderer(move |ctx, viewport| {
        let (mut content, id) = (viewport.viewport_ui_cb, viewport.ids.this);
        // The window exists (eframe only gets here with one), and egui looks its state up in the input
        let mut viewports = ViewportIdMap::default();
        viewports.insert(
            id,
            ViewportInfo {
                native_pixels_per_point: Some(1.0),
                ..ViewportInfo::default()
            },
        );
        // The window is as big as the shell asked for
        let size = viewport.builder.inner_size.unwrap_or(Vec2::new(800.0, 600.0));
        let input = RawInput {
            viewport_id: id,
            viewports,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..RawInput::default()
        };
        ctx.run_ui(input, |ui| content(ui)).drop_without_applying_deltas();
    });
    ctx
}

/// One frame of `shell` in the root window; `created` lists the windows eframe has made by now.
fn frame(ctx: &Context, shell: &mut Shell, created: &[ViewportId]) {
    // eframe lists every window it knows; one it made has its scale set
    let mut viewports = ViewportIdMap::default();
    viewports.insert(ViewportId::ROOT, ViewportInfo::default());
    // The windows that exist
    for window in created {
        viewports.insert(
            *window,
            ViewportInfo {
                native_pixels_per_point: Some(1.0),
                ..ViewportInfo::default()
            },
        );
    }
    let input = RawInput {
        viewport_id: ViewportId::ROOT,
        viewports,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.ui_frame(ui));
    // The textures are not painted here
    output.textures_delta.clear();
}

/// Opens `kind` in a real shell (dark or light) with the probe as its content and returns what the probe saw.
fn open(kind: ViewportKind, dark: bool) -> Capture {
    open_with(kind, dark, false)
}

/// [`open`], with a probe that asks for a see-through window or not.
fn open_with(kind: ViewportKind, dark: bool, see_through: bool) -> Capture {
    let ctx = desktop_context();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    shell.set_dark(dark);
    let seen = Rc::new(RefCell::new(None));
    shell
        .windows_mut()
        .register(
            kind,
            Box::new(Probe {
                seen: Rc::clone(&seen),
                see_through,
            }),
        )
        .expect("first registration of the kind");
    shell.push_intent(Intent::OpenViewport(kind));
    // 1. The shell opens the window: eframe has not made it yet, so this pass declares it hidden
    frame(&ctx, &mut shell, &[]);
    // 2. The window exists now: this pass draws the content
    let window = ViewportId::from_hash_of(kind.id());
    frame(&ctx, &mut shell, &[window]);
    let taken = seen.borrow_mut().take();
    taken.unwrap_or_else(|| panic!("the window {} never drew its content", kind.id()))
}

/// The colour painted under `point` by `shapes`: the topmost opaque rectangle that contains it.
fn colour_beneath(shapes: &[Shape], point: Pos2) -> Option<Color32> {
    // From the top of the paint order down; a see-through rectangle shows what is below it
    shapes.iter().rev().find_map(|shape| {
        // Only rectangles are backgrounds
        if let Shape::Rect(r) = shape {
            // Found: it contains the point and hides what is below it
            return (r.rect.contains(point) && r.fill.a() == 255).then_some(r.fill);
        }
        None
    })
}

/// The two themes with the background the spec gives each.
fn themes() -> [(&'static str, bool, Color32); 2] {
    [("dark", true, BG_APP_DARK), ("light", false, BG_APP_LIGHT)]
}

/// The fill name for a failure message.
fn describe(found: Option<Color32>) -> String {
    // Nothing painted at all is the interesting case: the window shows the clear colour
    match found {
        Some(colour) => format!("{colour:?}"),
        None => "nothing painted".to_owned(),
    }
}

/// Covers: [F3][F-APP-01] control: the shell paints the main window's placeholder on `--sx-color-bg-app`, in both themes.
///
/// This holds today, so the red tests below are about the windows that get nothing, not about how the colour is read.
#[test]
fn the_main_window_placeholder_is_painted_on_the_theme_background() {
    // The placeholder has no registered content: the shell draws its own, one label
    for (name, dark, want) in themes() {
        let ctx = Context::default();
        let mut shell = shell_with(&ctx, &FakeClock::new());
        shell.set_dark(dark);
        let mut shapes = Vec::new();
        let mut viewports = ViewportIdMap::default();
        viewports.insert(ViewportId::ROOT, ViewportInfo::default());
        let input = RawInput {
            viewport_id: ViewportId::ROOT,
            viewports,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 720.0))),
            ..RawInput::default()
        };
        // The textures are not painted here
        ctx.run_ui(input, |ui| {
            shell.ui_frame(ui);
            shapes = painted_so_far(ui);
        })
        .drop_without_applying_deltas();
        // The placeholder's label and what is under it
        let (index, at) = shapes
            .iter()
            .enumerate()
            .find_map(|(i, s)| {
                // The text shape of the label
                if let Shape::Text(t) = s {
                    return (t.galley.text() == "ShareX")
                        .then(|| (i, t.pos + t.galley.rect.center().to_vec2()));
                }
                None
            })
            .expect("the placeholder draws its label");
        let found = colour_beneath(&shapes[..index], at);
        assert_eq!(
            found,
            Some(want),
            "{name}: under the main window's label at {at:?} is {}",
            describe(found)
        );
    }
}

/// Covers: [F3][F-APP-01] `.win { background: var(--sx-color-bg-app) }`: under a window's content the shell has painted the theme
/// background, in both themes.
///
/// Today the shell paints nothing under the content of a window it opens, so the five windows below show the clear colour.
#[test]
fn the_content_of_every_window_sits_on_the_theme_background() {
    let mut wrong = Vec::new();
    // Every window seen black, in both themes
    for kind in BLACK_WINDOWS {
        for (name, dark, want) in themes() {
            let seen = open(kind, dark);
            // Under the middle of the content's own label
            let at = seen.label.center();
            let found = colour_beneath(&seen.before, at);
            // A window with another colour under its content, or none
            if found != Some(want) {
                wrong.push(format!(
                    "{} ({}) {name}: under the content at {at:?} is {}, want {want:?}; {} shapes painted before the content",
                    kind.id(),
                    kind.spec().root,
                    describe(found),
                    seen.before.len()
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "windows without the background:\n{}",
        wrong.join("\n")
    );
}

/// Covers: [F3][F-APP-01] `.win { background: var(--sx-color-bg-app) }`: the background fills the whole window, corner to corner,
/// not only the part the content happens to draw on.
///
/// Probed at the four corners (1 px in) and the middle of the window, in both themes.
#[test]
fn every_window_is_filled_with_the_theme_background_from_corner_to_corner() {
    let mut wrong = Vec::new();
    // Every window seen black, in both themes
    for kind in BLACK_WINDOWS {
        for (name, dark, want) in themes() {
            let seen = open(kind, dark);
            let area = seen.area;
            // The corners, 1 px inside, and the centre
            let points = [
                area.left_top() + Vec2::new(1.0, 1.0),
                area.right_top() + Vec2::new(-1.0, 1.0),
                area.left_bottom() + Vec2::new(1.0, -1.0),
                area.right_bottom() + Vec2::new(-1.0, -1.0),
                area.center(),
            ];
            // Every point that is not on the theme background
            let bad: Vec<String> = points
                .iter()
                .filter(|p| colour_beneath(&seen.before, **p) != Some(want))
                .map(|p| format!("{p:?}: {}", describe(colour_beneath(&seen.before, *p))))
                .collect();
            // A window with any point off the background
            if !bad.is_empty() {
                wrong.push(format!(
                    "{} {name}: window {area:?}, want {want:?} at {} of 5 probe points: {bad:?}",
                    kind.id(),
                    bad.len()
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "windows not filled:\n{}", wrong.join("\n"));
}

/// A see-through window shows what is behind it: the frame around a recorded region lies on the recorded pixels, so any
/// background in it would be in the recording.
/// Covers: [F-RL-REC-01][F-APP-01]
#[test]
fn a_see_through_window_gets_no_background() {
    let seen = open_with(ViewportKind::RecorderBorder, true, true);
    let found = colour_beneath(&seen.before, seen.area.center());
    assert_eq!(found, None, "the shell painted {}", describe(found));
}
