//! F3: the four task windows have the layout of the Electron ones: S-PIPE-01 After capture, S-PIPE-02 Before upload,
//! S-PIPE-03 After upload and S-UPL-04 Text upload (owner rule: the Electron window size, the same regions and controls in the
//! same place and order, within 4 px).
//!
//! Spec: the `$TS` components `packages/ui-dom/src/pipeline/after-capture.tsx` (S-PIPE-01), `before-upload.tsx` (S-PIPE-02),
//! `packages/ui-dom/src/upload/after-upload-window.tsx` (S-PIPE-03) and `entry-windows.tsx:156` (`TextUploadWindow`, S-UPL-04),
//! drawn with the kit CSS of `docs/design/v2/sharex-design.html`: `.dlg-head` padding 18 / 20 / 6 and a 44 px `.tile` (html:455,
//! html:240), `.dlg-body` padding 12 / 20 / 16 (html:456), `.dlg-foot` 59 px with a 1 px top border, the panel colour and its
//! buttons at the right end (html:457), `.seg.full` tabs (html:344), `.preview` with its `.size` badge in the bottom right
//! corner (kit css `.preview .size`), `.v` / `.h` gap 8 px (html:249).
//!
//! The numbers below are read from the Electron pictures `target/parity/electron/s-pipe-01.dark.png` (1040 x 680),
//! `s-pipe-02.dark.png` (900 x 560), `s-pipe-03.dark.png` (940 x 580) and `s-upl-04.dark.png` (680 x 560) with a pixel scan, and
//! agree with the CSS above (for example S-PIPE-01: left pane 440 px wide with its 1 px divider at x 439, tile at (20, 27),
//! segmented tabs (20, 106) 400 x 34, file name field (20, 563) 357 x 34, copy button (385, 563) 34 x 34, footer bar 59 px high
//! from y 621, preview (464, 16) 560 x 648 with the badge pill's right edge at x 1013 and bottom at y 653). They are written out
//! by hand, never read from the code under test.
//!
//! How it is measured: each window is drawn through its own `show_*` function on a root area that starts at (0, 0) and is as big
//! as the window (the size the shell opens the kind with), so the numbers are window coordinates. Positions of controls come from
//! their AccessKit nodes (the stable ids), what the window paints (head tile, footer bar, badge, text) from the shapes of the
//! frame. Every difference is collected, so a red run lists all of them.
//!
//! Covers: [F3][S-PIPE-01][S-PIPE-02][S-PIPE-03][S-UPL-04]
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::epaint::{RectShape, TextShape};
use egui::{Color32, Pos2, Rect, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_contracts::ids::TaskId;
use sx_feature_tasks::TASKS_EN;
use sx_feature_tasks::model::{ResultInfo, TaskRecord, TaskState};
use sx_feature_tasks::ui::after_upload::{AfterUploadState, AfterUploadView, show_after_upload, view_of};
use sx_feature_tasks::ui::logic::{Destination, window_after_capture_flags};
use sx_feature_tasks::ui::model::{
    AfterCaptureView, BeforeUploadView, FileExistsView, PreviewImage, UploadConfirmKind, UploadConfirmView,
};
use sx_feature_tasks::ui::render::{
    Draw, show_after_capture, show_before_upload, show_file_exists, show_upload_confirm,
};
use sx_feature_tasks::ui::state::{AfterCaptureState, BeforeUploadState, ConfirmState, FileExistsState};
use sx_feature_tasks::ui::upload_windows::{
    ClipboardContent, UrlPurpose, show_clipboard_upload, show_text_upload, show_url_upload,
};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_shell::kinds::ViewportKind;
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// How far a position or a size may be from the Electron one, in px.
const TOL: f32 = 4.0;
/// `--sx-color-bg-panel`, dark theme (html:110): the footer bar.
const PANEL: Color32 = Color32::from_rgb(0x19, 0x1A, 0x1E);
/// `--sx-color-bg-card`, dark theme (html:111): a card.
const CARD: Color32 = Color32::from_rgb(0x1F, 0x20, 0x25);
/// `--sx-color-bg-inset`, dark theme (html:114): the list of formats and the segmented tabs.
const INSET: Color32 = Color32::from_rgb(0x10, 0x11, 0x14);
/// `--sx-color-control-border`, dark theme: the frame of a field at rest.
const CONTROL_BORDER: Color32 = Color32::from_rgb(0x34, 0x35, 0x3D);
/// `--sx-accent`, the default accent.
const ACCENT: Color32 = Color32::from_rgb(0x09, 0xAA, 0xFF);

// ------------------------------------------------------------------------------------------------------ the rig

/// What a test draws.
enum Scene {
    After(AfterCaptureView, AfterCaptureState),
    Before(BeforeUploadView, BeforeUploadState),
    Uploaded(AfterUploadView, AfterUploadState),
    Text(String),
    Clipboard(ClipboardContent),
    Url(UrlPurpose, String),
    Exists(FileExistsView, FileExistsState),
    Confirm(UploadConfirmView, ConfirmState),
}

/// The scene, the translator and the shapes of the last frame.
struct Rig {
    scene: Scene,
    i18n: I18n,
    theme: Theme,
    /// The shapes of the root layer in the last frame, with nested lists unpacked.
    shapes: Vec<Shape>,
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

/// The English texts of the features the windows read.
fn catalogs() -> I18n {
    let mut i18n = I18n::new();
    // The catalogs the windows draw their texts from
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("tasks", TASKS_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

/// A 1 x 1 PNG, written once under the build's scratch folder so the image loader has a real file to decode.
const PNG_1X1: [u8; 70] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00,
    0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05,
    0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42,
    0x60, 0x82,
];

/// A picture of the capture, 320 x 200 as far as the badge says.
fn picture() -> PreviewImage {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("f3-window-shot.png");
    std::fs::write(&path, PNG_1X1).unwrap();
    PreviewImage {
        path: path.to_string_lossy().into_owned(),
        width: Some(320),
        height: Some(200),
    }
}

/// S-PIPE-01 as the Electron picture shows it: `shot.png`, "Save image to file" ticked.
fn after_capture() -> Scene {
    let view = AfterCaptureView {
        image: Some(picture()),
        file_name: "shot.png".into(),
        after_capture: "SaveImageToFile".into(),
        after_upload: "None".into(),
        destinations: Vec::new(),
        current_destination: None,
    };
    let state = AfterCaptureState::new(&view);
    Scene::After(view, state)
}

/// The eight destinations of the Electron picture of S-PIPE-02, the third (a custom uploader) selected.
fn destinations() -> Vec<Destination> {
    vec![
        Destination::new("image:Imgur", "Imgur", None),
        Destination::new("image:Vgyme", "vgy.me", None),
        Destination::new("image:Custom1", "Custom", Some("Mock host")),
        Destination::new("image:SendSpace", "SendSpace", None),
        Destination::new("image:ImgFish", "img.fish", None),
        Destination::new("image:Uguu", "Uguu", None),
        Destination::new("image:TransferSh", "transfer.sh", None),
        Destination::new("image:Custom2", "Custom", Some("Mock host")),
    ]
}

/// S-PIPE-02 as the Electron picture shows it.
fn before_upload() -> Scene {
    let view = BeforeUploadView {
        file_name: "shot.png".into(),
        destinations: destinations(),
        current: Some("image:Custom1".into()),
        image: Some(picture()),
    };
    let state = BeforeUploadState::new(&view);
    Scene::Before(view, state)
}

/// S-PIPE-03 as the Electron picture shows it: an uploaded picture with a local copy, nine formats.
fn after_upload() -> Scene {
    // A finished upload with a URL and a local file, so the window offers every format of a picture
    let mut record = TaskRecord::blank(TaskId(1), "shot.png");
    record.state = TaskState::Completed;
    record.file_path = Some("/s/shot.png".into());
    record.result = ResultInfo {
        url: Some("http://127.0.0.1:57365/i/shot.png".into()),
        show_window: true,
        ..ResultInfo::default()
    };
    let mut view = view_of(&record);
    view.preview = Some(picture());
    let state = AfterUploadState::new(&view);
    Scene::Uploaded(view, state)
}

/// S-UPL-04 as the Electron picture shows it: no text yet.
fn text_upload() -> Scene {
    Scene::Text(String::new())
}

/// The window of `kind` with `scene` drawn in it, at the size the shell opens it with, drawn twice so icons and images are
/// loaded.
fn open(scene: Scene, kind: ViewportKind) -> Harness<'static, Rig> {
    let (w, h) = kind.default_size();
    let rig = Rig {
        scene,
        i18n: catalogs(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        shapes: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(Vec2::new(w as f32, h as f32))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                // The theme, the icons and the fonts, as the shell installs them once
                rig.theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                // The real window's root ui starts at (0, 0) and fills the window; the harness insets its own ui by 8 points, so
                // the window is drawn in a child that has the whole area
                let area = Rect::from_min_size(Pos2::ZERO, ui.ctx().content_rect().size());
                let mut window = ui.new_child(egui::UiBuilder::new().max_rect(area));
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                };
                // The dialog of the scene, drawn by its own function
                match &mut rig.scene {
                    Scene::After(view, state) => drop(show_after_capture(&mut window, &draw, view, state)),
                    Scene::Before(view, state) => drop(show_before_upload(&mut window, &draw, view, state)),
                    Scene::Uploaded(view, state) => drop(show_after_upload(&mut window, &draw, view, state)),
                    Scene::Text(text) => drop(show_text_upload(&mut window, &draw, text)),
                    Scene::Clipboard(content) => {
                        // The answer is not read here; it holds only flags, so there is nothing to drop
                        let _ = show_clipboard_upload(&mut window, &draw, content, false, &mut false);
                    }
                    Scene::Url(purpose, value) => drop(show_url_upload(&mut window, &draw, *purpose, value)),
                    Scene::Exists(view, state) => drop(show_file_exists(&mut window, &draw, view, state)),
                    Scene::Confirm(view, state) => drop(show_upload_confirm(&mut window, &draw, view, state)),
                }
                // The shapes are handed over at the end of the pass, so read them before the frame ends
                let layer = window.layer_id();
                let mut shapes = Vec::new();
                window.ctx().graphics(|g| {
                    // The window's widgets are all in the root layer
                    if let Some(list) = g.get(layer) {
                        list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                    }
                });
                rig.shapes = shapes;
            },
            rig,
        );
    harness.run();
    harness.run();
    harness
}

// ------------------------------------------------------------------------------------------------------ measuring

/// The box of the node with the stable id `id`, when the window drew one that has a box.
fn node(h: &Harness<'static, Rig>, id: &str) -> Option<Rect> {
    h.query_by(|n| n.author_id() == Some(id))
        .and_then(|n| n.accesskit_node().bounding_box())
        .map(|b| {
            Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            )
        })
}

/// The area a laid-out text covers.
fn text_rect(t: &TextShape) -> Rect {
    t.galley.rect.translate(t.pos.to_vec2())
}

/// The first painted text that is exactly `text` and whose middle is inside `region`.
fn text_in(h: &Harness<'static, Rig>, text: &str, region: Rect) -> Option<Rect> {
    h.state().shapes.iter().find_map(|s| {
        // A text shape with this text in the asked part of the window
        if let Shape::Text(t) = s {
            let at = text_rect(t);
            return (t.galley.text() == text && region.contains(at.center())).then_some(at);
        }
        None
    })
}

/// The first painted text that starts with `start` and whose middle is inside `region`.
fn text_starting_in(h: &Harness<'static, Rig>, start: &str, region: Rect) -> Option<Rect> {
    h.state().shapes.iter().find_map(|s| {
        // A text shape that starts with this text in the asked part of the window
        if let Shape::Text(t) = s {
            let at = text_rect(t);
            return (t.galley.text().starts_with(start) && region.contains(at.center())).then_some(at);
        }
        None
    })
}

/// Every rectangle shape the frame painted.
fn rects(h: &Harness<'static, Rig>) -> Vec<RectShape> {
    h.state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only the rectangles
            if let Shape::Rect(r) = s {
                return Some(r.clone());
            }
            None
        })
        .collect()
}

/// The first painted rectangle that `keep` accepts.
fn rect_where(h: &Harness<'static, Rig>, keep: impl Fn(&RectShape) -> bool) -> Option<Rect> {
    rects(h).into_iter().find(|r| keep(r)).map(|r| r.rect)
}

/// The frame of the field whose AccessKit node has the id `id`: the smallest 1 px frame in the field border colour that holds the
/// node (the node itself is the inner text edit, without the frame and its padding).
fn field_frame(h: &Harness<'static, Rig>, id: &str) -> Option<Rect> {
    let inner = node(h, id)?;
    rects(h)
        .into_iter()
        .filter(|r| r.stroke.width > 0.0 && r.stroke.color == CONTROL_BORDER && r.rect.contains_rect(inner))
        .map(|r| r.rect)
        .min_by(|a, b| a.area().total_cmp(&b.area()))
}

/// A painted, filled rectangle of the colour `fill` whose size is `size` (within 4 px) and whose top left corner is near `at`.
fn filled(h: &Harness<'static, Rig>, fill: Color32, size: Vec2, at: Pos2) -> Option<Rect> {
    rect_where(h, |r| {
        // Colour, size and place all have to match
        r.fill == fill
            && (r.rect.size() - size).abs().max_elem() <= TOL
            && (r.rect.min - at).abs().max_elem() <= TOL
    })
}

/// The window's 44 px head tile: a filled rounded square of 44 x 44 px near x 20 above y 120, and whether it holds an icon.
fn head_tile(h: &Harness<'static, Rig>) -> Option<(Rect, bool)> {
    let tile = rect_where(h, |r| {
        // A filled, rounded square of 44 px at the left margin, in the head of the window
        r.fill.a() > 0
            && r.corner_radius.nw > 0
            && (r.rect.size() - Vec2::splat(44.0)).abs().max_elem() <= TOL
            && (r.rect.left() - 20.0).abs() <= TOL
            && r.rect.top() < 120.0
    })?;
    // The icon is a textured rectangle in the middle of the tile
    let icon = rects(h)
        .iter()
        .any(|r| r.brush.is_some() && (r.rect.center() - tile.center()).abs().max_elem() <= TOL);
    Some((tile, icon))
}

/// What the head of a window has to show.
struct Head {
    /// The window, for failure messages.
    name: &'static str,
    /// The top of the 44 px tile (the tile is centred on the title and subtitle block).
    tile_top: f32,
    /// The title.
    title: &'static str,
    /// The start of the subtitle.
    subtitle: &'static str,
}

/// One measure of a rectangle.
#[derive(Clone, Copy)]
enum Part {
    Left,
    Top,
    Right,
    Width,
    Height,
    Bottom,
    MidX,
    MidY,
}

impl Part {
    /// The number this part stands for in `r`, and its name for failure messages.
    fn of(self, r: Rect) -> (f32, &'static str) {
        // One measure per variant
        match self {
            Part::Left => (r.left(), "left"),
            Part::Top => (r.top(), "top"),
            Part::Right => (r.right(), "right edge"),
            Part::Width => (r.width(), "width"),
            Part::Height => (r.height(), "height"),
            Part::Bottom => (r.bottom(), "bottom edge"),
            Part::MidX => (r.center().x, "middle x"),
            Part::MidY => (r.center().y, "middle y"),
        }
    }
}

/// The collected differences of one window.
#[derive(Default)]
struct Diff(Vec<String>);

impl Diff {
    /// Every `(part, want)` of `got` is within 4 px; a missing `got` (`None`) is one difference, a NaN is a difference too.
    fn place(&mut self, what: &str, got: Option<Rect>, wants: &[(Part, f32)]) {
        // Not there: say so once and stop
        let Some(rect) = got else {
            self.0.push(format!("{what}: not found"));
            return;
        };
        // There: compare each measure (a comparison with NaN is false, so a NaN is a difference as well)
        for (part, want) in wants {
            let (value, name) = part.of(rect);
            let within = (value - want).abs() <= TOL;
            // Outside the tolerance (a NaN is outside it too): record how far
            if !within {
                self.0.push(format!("{what} {name}: {value:.1}, Electron {want}"));
            }
        }
    }

    /// A number (a gap, a centre) is within 4 px of `want`; `None` is a difference.
    fn near(&mut self, what: &str, got: Option<f32>, want: f32) {
        // Not there: say so; there: compare
        match got {
            None => self.0.push(format!("{what}: not found")),
            Some(value) if (value - want).abs() <= TOL => {}
            Some(value) => self.0.push(format!("{what}: {value:.1}, Electron {want}")),
        }
    }

    /// The left edge and the top of `got`.
    fn at(&mut self, what: &str, got: Option<Rect>, left: f32, top: f32) {
        self.place(what, got, &[(Part::Left, left), (Part::Top, top)]);
    }

    /// The left edge, the top, the width and the height of `got`.
    fn bounds(&mut self, what: &str, got: Option<Rect>, want: [f32; 4]) {
        self.place(
            what,
            got,
            &[
                (Part::Left, want[0]),
                (Part::Top, want[1]),
                (Part::Width, want[2]),
                (Part::Height, want[3]),
            ],
        );
    }

    /// A condition that does not come down to one number.
    fn holds(&mut self, what: &str, ok: bool, detail: impl FnOnce() -> String) {
        // A broken condition is recorded with its detail
        if !ok {
            self.0.push(format!("{what}: {}", detail()));
        }
    }

    /// Fails the test with every recorded difference.
    fn finish(self, window: &str) {
        assert!(
            self.0.is_empty(),
            "{window} differs from the Electron window in {} places:\n{}",
            self.0.len(),
            self.0.join("\n")
        );
    }
}

/// The head of a window (`.dlg-head`): a 44 px tile at x 20 with an icon, the title 78 px from the left (20 + 44 + 14) with its
/// line box 24 px from y 18, the subtitle at the same x two px under the title (its first line at y 44).
fn check_head(d: &mut Diff, h: &Harness<'static, Rig>, head: &Head) {
    // The tile: 44 x 44 at x 20, with an icon in it
    match head_tile(h) {
        None => d.0.push(format!(
            "{} head tile: no filled 44 x 44 rounded square at x 20",
            head.name
        )),
        Some((tile, icon)) => {
            d.at("head tile", Some(tile), 20.0, head.tile_top);
            d.holds("head tile icon", icon, || "the tile holds no icon".into());
        }
    }
    // The title: anywhere in the top 70 px, its left edge at 78 and its middle at 30 (a 24 px line box from y 18)
    let top_strip = Rect::from_min_max(Pos2::ZERO, Pos2::new(2000.0, 70.0));
    let title = text_in(h, head.title, top_strip);
    d.place(
        &format!("title \"{}\"", head.title),
        title,
        &[(Part::Left, 78.0), (Part::MidY, 30.0)],
    );
    // The subtitle: the same left edge, its first line starts 44 px from the top
    let below_title = Rect::from_min_max(Pos2::new(0.0, 30.0), Pos2::new(2000.0, 120.0));
    let subtitle = text_starting_in(h, head.subtitle, below_title);
    d.place(
        &format!("subtitle \"{}...\"", head.subtitle),
        subtitle,
        &[(Part::Left, 78.0), (Part::Top, 44.0)],
    );
}

/// The footer bar (`.dlg-foot`): a panel-coloured bar `width` x 59 px at the bottom of the window.
fn check_footer_bar(d: &mut Diff, h: &Harness<'static, Rig>, width: f32, window_height: f32) {
    // The bar: panel fill, 59 px high, from the left edge, ending at the bottom of the window
    let bar = rect_where(h, |r| {
        // A panel-coloured rectangle as wide as the pane and about 59 px high
        r.fill == PANEL && (r.rect.width() - width).abs() <= TOL && (r.rect.height() - 59.0).abs() <= TOL
    });
    d.bounds("footer bar", bar, [0.0, window_height - 59.0, width, 59.0]);
}

/// The buttons of a footer: the main button ends at `right_edge`, both are 34 px high on the footer's middle (12 px padding, so
/// their top is `top`), and Cancel is directly left of the main button with the 8 px gap. Widths depend on the text, so they are
/// not compared.
fn check_footer_buttons(d: &mut Diff, cancel: Option<Rect>, main: Option<Rect>, top: f32, right_edge: f32) {
    // The main button at the right end, at the footer's height; Cancel on the same line
    let line = [(Part::Top, top), (Part::Height, 34.0)];
    d.place(
        "main button",
        main,
        &[(Part::Right, right_edge), line[0], line[1]],
    );
    d.place("cancel button", cancel, &line);
    // Cancel ends 8 px before the main button starts
    let gap = main.zip(cancel).map(|(m, c)| m.left() - c.right());
    d.near("gap between cancel and the main button", gap, 8.0);
}

/// The Electron picture's preview: `[left, top, width, height]` of the preview surface, and its size badge: a pill 22 px high
/// whose right edge is 10 px inside the surface's right edge and whose bottom is 10 px above its bottom edge.
fn check_preview(d: &mut Diff, h: &Harness<'static, Rig>, want: [f32; 4], badge: &str) {
    d.bounds("preview", node(h, "s-pipe-preview"), want);
    // The badge text: right edge 19 px inside the surface (10 px offset, 9 px pill padding), vertically 22 px above its bottom
    let right = want[0] + want[2];
    let bottom = want[1] + want[3];
    let region = Rect::from_min_max(Pos2::new(want[0], want[1]), Pos2::new(right, bottom));
    let text = text_in(h, badge, region);
    d.place(
        &format!("size badge text \"{badge}\" (inside the preview)"),
        text,
        &[(Part::Right, right - 19.0), (Part::MidY, bottom - 22.0)],
    );
    // The pill under the text: a filled rounded rectangle 22 px high that holds the text, ending 10 px from the corner
    let pill = text.and_then(|t| {
        rect_where(h, |r| {
            r.fill.a() > 0 && r.rect.contains_rect(t) && (r.rect.height() - 22.0).abs() <= TOL
        })
    });
    d.place(
        "size badge pill (a filled rectangle 22 px high around the text)",
        pill,
        &[(Part::Right, right - 10.0)],
    );
}

/// A 1 px divider at `x` that runs over most of the window's height: a thin rectangle or a vertical line.
fn check_divider(d: &mut Diff, h: &Harness<'static, Rig>, x: f32, window_height: f32) {
    // A rectangle at most 2 px wide at x, or a line segment at x, that is at least 80 % of the window high
    let tall = window_height * 0.8;
    let rect = rects(h)
        .iter()
        .any(|r| r.rect.width() <= 2.0 && r.rect.height() >= tall && (r.rect.center().x - x).abs() <= TOL);
    // A segment is vertical at x when both ends are at x and it is long enough
    let line = h.state().shapes.iter().any(|s| {
        // Only line segments count
        if let Shape::LineSegment { points, .. } = s {
            return (points[0].x - x).abs() <= TOL
                && (points[1].x - x).abs() <= TOL
                && (points[0].y - points[1].y).abs() >= tall;
        }
        false
    });
    d.holds("divider", rect || line, || {
        format!("no 1 px vertical line at x {x} over the height of the window")
    });
}

// ------------------------------------------------------------------------------------------------------ control

/// Covers: [F3][S-PIPE-01][S-PIPE-02][S-PIPE-03][S-UPL-04] Control (green today): the four windows open at the Electron window size (the pictures are 1040 x 680, 900 x 560, 940 x 580
/// and 680 x 560), and the buttons the windows have today are 34 px high with Cancel left of the main button. If this were red
/// the measuring below would be wrong, not the windows.
#[test]
fn control_the_windows_have_the_electron_size_and_34_px_buttons() {
    let mut d = Diff::default();
    // The size of each kind, from the Electron pictures
    for (kind, want) in [
        (ViewportKind::AfterCapture, (1040, 680)),
        (ViewportKind::BeforeUpload, (900, 560)),
        (ViewportKind::AfterUpload, (940, 580)),
        (ViewportKind::TextUpload, (680, 560)),
    ] {
        d.holds(
            &format!("{kind:?} window size"),
            kind.default_size() == want,
            || format!("{:?}, Electron {want:?}", kind.default_size()),
        );
    }
    let after = open(after_capture(), ViewportKind::AfterCapture);
    let before = open(before_upload(), ViewportKind::BeforeUpload);
    let text = open(text_upload(), ViewportKind::TextUpload);
    let uploaded = open(after_upload(), ViewportKind::AfterUpload);
    // One check per window with a Cancel and a main button: both 34 px high, Cancel strictly left of the main button
    for (name, h, first, second) in [
        (
            "after capture",
            &after,
            "s-pipe-after-cancel",
            "s-pipe-after-continue",
        ),
        (
            "before upload",
            &before,
            "s-pipe-before-cancel",
            "s-pipe-before-upload",
        ),
        ("text upload", &text, "s-upl-text-cancel", "s-upl-text-upload"),
    ] {
        let (a, b) = (node(h, first), node(h, second));
        d.place(&format!("{name} cancel button"), a, &[(Part::Height, 34.0)]);
        d.place(&format!("{name} main button"), b, &[(Part::Height, 34.0)]);
        let ordered = a.zip(b).is_some_and(|(a, b)| a.right() <= b.left());
        d.holds(&format!("{name} order"), ordered, || {
            format!("{a:?} is not left of {b:?}")
        });
    }
    // The Close button of the after-upload window is 34 px high as well
    let close = node(&uploaded, "s-pipe-afterupload-close");
    d.place("after upload close button", close, &[(Part::Height, 34.0)]);
    d.finish("control");
}

// ------------------------------------------------------------------------------------------------------ S-PIPE-01

/// Covers: [F3][S-PIPE-01] The head of S-PIPE-01 (after-capture.tsx:83 `PanelHead icon="image"`): tile (20, 27) 44 x 44, "After capture" at x 78 with its
/// middle at y 30, and the subtitle "Review the captured content and choose what happens next." (`$TS`
/// `packages/i18n/src/en.ts:94`) at x 78 from y 44.
///
/// Today the window has no tile, the title and subtitle start at the left edge (x 488 next to a 480 px preview) and the
/// subtitle is a different sentence ("Change what happens to this capture. ...").
#[test]
fn after_capture_head_has_the_tile_the_title_and_the_electron_subtitle() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    let mut d = Diff::default();
    // What the head of this window shows in the Electron picture, checked in one go
    let head = Head {
        name: "after capture",
        tile_top: 27.0,
        title: "After capture",
        subtitle: "Review the captured content and choose what happens next.",
    };
    check_head(&mut d, &h, &head);
    d.finish("S-PIPE-01 head");
}

/// Covers: [F3][S-PIPE-01] The panes of S-PIPE-01 (after-capture.tsx:81-128, `SIDE_PANE_STYLE` 440 px with a 1 px right border, then `.p16.grow` around
/// the `PreviewSurface`): the preview is on the RIGHT, (464, 16) 560 x 648 (440 + gap 8 + padding 16, 16 from the top and the
/// bottom, 16 from the right edge), the divider at x 439, the size badge a dark pill in the preview's bottom right corner.
///
/// Today the preview is on the LEFT, 480 x 300 at (0, 0), and its size is plain text under the picture.
#[test]
fn after_capture_has_the_preview_on_the_right_and_the_left_pane_440_px_wide() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    let mut d = Diff::default();
    check_preview(&mut d, &h, [464.0, 16.0, 560.0, 648.0], "320 × 200");
    check_divider(&mut d, &h, 439.0, 680.0);
    // Side: the controls of the left pane end inside its 440 px, so the preview is to the right of them
    let name = node(&h, "s-pipe-after-name");
    d.holds(
        "name field side",
        name.is_some_and(|r| r.right() <= 440.0),
        || format!("{name:?} is not inside the left pane (x < 440)"),
    );
    d.finish("S-PIPE-01 panes");
}

/// Covers: [F3][S-PIPE-01] The left column of S-PIPE-01 (after-capture.tsx:86-114): the segmented tabs (20, 106) 400 x 34 with three 130 x 28 segments
/// (x 23, 155, 287), then ONE column of check rows 26 px apart from y 156 that scrolls (the 20 rows do not fit above the file
/// name: the list's viewport ends at y 525), then the label "File name" (y 539) and the 357 x 34 field at (20, 563) with the
/// 34 x 34 copy icon button after it at x 385.
///
/// Today the tabs are underlined text, the flags are in TWO columns, the field is 304 px wide and the copy button is a text
/// button in the footer row.
#[test]
fn after_capture_left_column_stacks_tabs_one_scrolling_list_name_field_and_copy_button() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    let mut d = Diff::default();
    // The segmented control: its inset frame and the three equal segments
    let seg = filled(&h, INSET, Vec2::new(400.0, 34.0), Pos2::new(20.0, 106.0));
    d.holds("segmented tabs frame", seg.is_some(), || {
        "no 400 x 34 inset-coloured frame at (20, 106)".into()
    });
    // The segments are 130 px wide, 2 px apart, inside the 2 px padding of the frame
    for (name, left) in [("capture", 23.0), ("destinations", 155.0), ("upload", 287.0)] {
        d.bounds(
            &format!("tab {name}"),
            node(&h, &format!("s-pipe-after-tab-{name}")),
            [left, 109.0, 130.0, 28.0],
        );
    }
    // The list is one column of rows 26 px apart with the left edge at x 22 and the first row's middle at y 165. Only the rows
    // inside the list's viewport (y 154 to 525, the first 14) are checked; the other six are reached by scrolling, which the
    // file name field at y 563 proves below: 20 rows in a list that grew would push it far down.
    for (i, flag) in window_after_capture_flags().iter().enumerate().take(14) {
        let row = node(&h, &make_id(&["pipe", "after", "flag", flag]));
        let middle = 165.0 + 26.0 * i as f32;
        d.place(
            &format!("row {i} ({flag})"),
            row,
            &[(Part::Left, 22.0), (Part::MidY, middle)],
        );
    }
    // The name: its label above the field, the field and the icon button beside it, all on the 20 px margin
    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(440.0, 680.0));
    d.at("file name label", text_in(&h, "File name", whole), 20.0, 539.0);
    d.bounds(
        "file name field",
        field_frame(&h, "s-pipe-after-name"),
        [20.0, 563.0, 357.0, 34.0],
    );
    d.bounds(
        "copy image button",
        node(&h, "s-pipe-after-copy"),
        [385.0, 563.0, 34.0, 34.0],
    );
    d.finish("S-PIPE-01 left column");
}

/// Covers: [F3][S-PIPE-01] The footer of S-PIPE-01 (after-capture.tsx:116-124, `.dlg-foot`): a panel-coloured bar 440 px wide and 59 px high at the
/// bottom (y 621), Cancel (198, 634) and the main button "Continue" (279, 634) 34 px high at the right end (the right edge at
/// 419 = 440 - 1 - 20, 8 px between the two), with the key hint "Enter" inside Continue.
///
/// Today there is no bar, the row holds Copy image, Cancel and Continue at x 488 and the main button has no key hint.
#[test]
fn after_capture_footer_bar_has_cancel_and_continue_at_the_right() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    let mut d = Diff::default();
    // The bar, the two buttons at its right end, and the key hint inside the main button
    check_footer_bar(&mut d, &h, 440.0, 680.0);
    let main = node(&h, "s-pipe-after-continue");
    check_footer_buttons(&mut d, node(&h, "s-pipe-after-cancel"), main, 634.0, 419.0);
    let hint = main.and_then(|c| text_in(&h, "Enter", c));
    d.holds("Enter key hint", hint.is_some(), || {
        "no \"Enter\" painted inside the Continue button".into()
    });
    d.finish("S-PIPE-01 footer");
}

// ------------------------------------------------------------------------------------------------------ S-PIPE-02

/// Covers: [F3][S-PIPE-02] The head of S-PIPE-02 (before-upload.tsx:78): tile (20, 36) 44 x 44 (centred on the 80 px high title and three-line
/// prompt), "Before upload" at x 78 with its middle at y 30, the prompt "shot.png is about to be uploaded to Custom [Mock host].
/// You may choose a different destination." at x 78 from y 44.
///
/// Today there is no tile and the text starts at x 0.
#[test]
fn before_upload_head_has_the_tile_the_title_and_the_prompt() {
    let h = open(before_upload(), ViewportKind::BeforeUpload);
    let mut d = Diff::default();
    // What the head of this window shows in the Electron picture, checked in one go
    let head = Head {
        name: "before upload",
        tile_top: 36.0,
        title: "Before upload",
        subtitle: "shot.png is about to be uploaded to Custom [Mock host].",
    };
    check_head(&mut d, &h, &head);
    d.finish("S-PIPE-02 head");
}

/// Covers: [F3][S-PIPE-02] The body and the panes of S-PIPE-02 (before-upload.tsx:77-96, `SIDE_PANE_STYLE` 400 px): a `Card` "Destination" (20, 124)
/// 359 x 272 with the heading at x 61, middle y 151, and the eight radios in ONE column 26 px apart (the first one's middle at
/// y 186, the circle's left edge at x 39), the preview on the right at (424, 16) 460 x 528, the divider at x 399.
///
/// Today the radios are 42 px apart with no card around them, and the preview is on the left, 480 x 300.
#[test]
fn before_upload_has_the_destination_card_the_radios_and_the_preview_on_the_right() {
    let h = open(before_upload(), ViewportKind::BeforeUpload);
    let mut d = Diff::default();
    // The card: a bordered card-coloured frame, about as wide as the left pane
    let card = rect_where(&h, |r| {
        r.fill == CARD && r.stroke.width > 0.0 && r.rect.width() > 300.0 && r.rect.width() < 420.0
    });
    d.bounds("destination card", card, [20.0, 124.0, 359.0, 272.0]);
    // Its heading, next to the 16 px icon
    let heading = text_in(
        &h,
        "Destination",
        Rect::from_min_max(Pos2::new(40.0, 120.0), Pos2::new(400.0, 170.0)),
    );
    d.place(
        "card heading \"Destination\"",
        heading,
        &[(Part::Left, 61.0), (Part::MidY, 151.0)],
    );
    // The radios: one column, each row's middle 26 px under the one before
    for (i, destination) in destinations().iter().enumerate() {
        let row = node(&h, &make_id(&["pipe", "before", "dest", &destination.id]));
        let middle = 186.0 + 26.0 * i as f32;
        d.place(
            &format!("radio {i}"),
            row,
            &[(Part::Left, 39.0), (Part::MidY, middle)],
        );
    }
    check_preview(&mut d, &h, [424.0, 16.0, 460.0, 528.0], "320 × 200");
    check_divider(&mut d, &h, 399.0, 560.0);
    d.finish("S-PIPE-02 body and panes");
}

/// Covers: [F3][S-PIPE-02] The footer of S-PIPE-02 (before-upload.tsx:88-94): a panel bar 400 px wide and 59 px high from y 501, Cancel (200, 514) and
/// the main button "Upload" (281, 514) 34 px high whose right edge is at 379 (400 - 1 - 20).
///
/// Today there is no bar and the buttons sit right under the radios at x 0.
#[test]
fn before_upload_footer_bar_has_cancel_and_upload_at_the_right() {
    let h = open(before_upload(), ViewportKind::BeforeUpload);
    let mut d = Diff::default();
    // The bar, then the two buttons at its right end
    check_footer_bar(&mut d, &h, 400.0, 560.0);
    let main = node(&h, "s-pipe-before-upload");
    check_footer_buttons(&mut d, node(&h, "s-pipe-before-cancel"), main, 514.0, 379.0);
    d.finish("S-PIPE-02 footer");
}

// ------------------------------------------------------------------------------------------------------ S-PIPE-03

/// Covers: [F3][S-PIPE-03] The head of S-PIPE-03 (after-upload-window.tsx:80, `PanelHead icon="circle-check" tone="success"`): tile (20, 19) 44 x 44,
/// "Upload complete" at x 78 with its middle at y 30, the result text (monospace) at x 78 from y 44.
///
/// Today there is no tile and the text starts at x 0.
#[test]
fn after_upload_head_has_the_tile_the_title_and_the_result() {
    let h = open(after_upload(), ViewportKind::AfterUpload);
    let mut d = Diff::default();
    // What the head of this window shows in the Electron picture, checked in one go
    let head = Head {
        name: "after upload",
        tile_top: 19.0,
        title: "Upload complete",
        subtitle: "http://127.0.0.1:57365/i/shot.png",
    };
    check_head(&mut d, &h, &head);
    d.finish("S-PIPE-03 head");
}

/// Covers: [F3][S-PIPE-03] The formats list of S-PIPE-03 (after-upload-window.tsx:82-94): the caption "CLIPBOARD FORMATS" (upper case, 11 px, an icon
/// in front, text at x 40, top y 90), the list frame (20, 118) 591 x 303 with the rows 35 px apart (first row's middle at y 140,
/// left edge x 25, right edge x 606), each row with the group badge centred at x 74, the format name at x 123 and the value at
/// x 282, and then the button row: small (28 px) buttons from x 20 that wrap, "Open containing folder" on a second row 34 px
/// under the first (y 435, y 469).
///
/// Today the caption is mixed case at x 0, the rows are 36 px apart and 624 px wide, each row is ONE text ("Links   Full URL
/// http://..."), and the five buttons are 34 px high on one row.
#[test]
fn after_upload_lists_the_formats_in_a_frame_and_wraps_the_small_buttons() {
    let h = open(after_upload(), ViewportKind::AfterUpload);
    let mut d = Diff::default();
    // The caption of the list
    let caption_strip = Rect::from_min_max(Pos2::new(20.0, 80.0), Pos2::new(400.0, 116.0));
    d.at(
        "caption \"CLIPBOARD FORMATS\"",
        text_in(&h, "CLIPBOARD FORMATS", caption_strip),
        40.0,
        90.0,
    );
    // The frame of the list
    let frame = rect_where(&h, |r| {
        r.fill == INSET && r.stroke.width > 0.0 && r.rect.width() > 500.0
    });
    d.bounds("list frame", frame, [20.0, 118.0, 591.0, 303.0]);
    // The rows inside the frame (the ninth is cut off by it and reached by scrolling): middle 140 + 35 * index, left 25, right 606
    let ids = [
        "url",
        "forumimage",
        "htmlimage",
        "wikiimage",
        "forumlinkedimage",
        "htmllinkedimage",
        "wikilinkedimage",
        "filepath",
    ];
    // One check per row, from the top
    for (i, id) in ids.iter().enumerate() {
        let row = node(&h, &format!("s-pipe-afterupload-row-{id}"));
        let middle = 140.0 + 35.0 * i as f32;
        d.place(
            &format!("row {i} ({id})"),
            row,
            &[(Part::MidY, middle), (Part::Left, 25.0), (Part::Right, 606.0)],
        );
    }
    // The columns of the first row: the group badge, the format name and the value are three texts
    let first = Rect::from_min_max(Pos2::new(25.0, 123.0), Pos2::new(606.0, 157.0));
    let badge = text_in(&h, "Links", first);
    d.place("row 0 group badge \"Links\"", badge, &[(Part::MidX, 74.0)]);
    let name = text_in(&h, "Full URL", first);
    d.place("row 0 format name \"Full URL\"", name, &[(Part::Left, 123.0)]);
    let value = text_in(&h, "http://127.0.0.1:57365/i/shot.png", first);
    d.place("row 0 value (the URL)", value, &[(Part::Left, 282.0)]);
    // The buttons are 28 px high; the first row starts at x 20 and y 435, the fifth is wrapped to the second row at y 469
    let copy_image = node(&h, "s-pipe-afterupload-copyimage");
    d.at("copy image button", copy_image, 20.0, 435.0);
    // The buttons that share the first row
    for id in ["copyimage", "copy", "openlink", "openfile"] {
        let button = node(&h, &format!("s-pipe-afterupload-{id}"));
        d.place(
            &format!("{id} button"),
            button,
            &[(Part::Top, 435.0), (Part::Height, 28.0)],
        );
    }
    d.at(
        "open containing folder button",
        node(&h, "s-pipe-afterupload-openfolder"),
        20.0,
        469.0,
    );
    d.finish("S-PIPE-03 formats and buttons");
}

/// Covers: [F3][S-PIPE-03] The footer and the panes of S-PIPE-03 (after-upload-window.tsx:78-103): the left column grows to x 632 with its divider at
/// x 631, the footer bar 632 x 59 from y 521 with Close (right edge 611 = 632 - 1 - 20, top 534) 34 px high at the right end,
/// the preview on the right in a 300 px pane: (656, 16) 268 x 548 with the badge in its corner.
///
/// Today the preview is 300 x 300 at x 632 with its size under it, Close is a left-aligned button under the others.
#[test]
fn after_upload_has_the_footer_bar_with_close_and_the_preview_on_the_right() {
    let h = open(after_upload(), ViewportKind::AfterUpload);
    let mut d = Diff::default();
    // The bar with Close, the preview pane and the divider between the two columns
    check_footer_bar(&mut d, &h, 632.0, 580.0);
    let close = node(&h, "s-pipe-afterupload-close");
    d.place(
        "close button",
        close,
        &[(Part::Right, 611.0), (Part::Top, 534.0), (Part::Height, 34.0)],
    );
    check_preview(&mut d, &h, [656.0, 16.0, 268.0, 548.0], "320 × 200");
    check_divider(&mut d, &h, 631.0, 580.0);
    d.finish("S-PIPE-03 footer and preview");
}

// ------------------------------------------------------------------------------------------------------ S-UPL-04

/// Covers: [F3][S-UPL-04] The head of S-UPL-04 (entry-windows.tsx:162, `HeadContent icon="file-text"`): tile (20, 18) 44 x 44, "Text upload" at x 78 with
/// its middle at y 30, "Enter or paste the text you want to upload." at x 78 from y 44.
///
/// Today there is no tile and the text starts at x 0.
#[test]
fn text_upload_head_has_the_tile_the_title_and_the_prompt() {
    let h = open(text_upload(), ViewportKind::TextUpload);
    let mut d = Diff::default();
    // What the head of this window shows in the Electron picture, checked in one go
    let head = Head {
        name: "text upload",
        tile_top: 18.0,
        title: "Text upload",
        subtitle: "Enter or paste the text you want to upload.",
    };
    check_head(&mut d, &h, &head);
    d.finish("S-UPL-04 head");
}

/// Covers: [F3][S-UPL-04] The body of S-UPL-04 (entry-windows.tsx:170-171, `TextArea fillMinHeight 240`, then the count line): the text area fills the
/// window's width and height: its frame (20, 80) 640 x 375 (20 px margins, from the head to 14 px above the count line), the
/// count "0 character(s)" under it with its right edge at x 660 and its middle at y 477.
///
/// Today the area is 462 x 206 at x 0 and the count is left-aligned under it.
#[test]
fn text_upload_area_fills_the_window_and_the_count_is_right_aligned_under_it() {
    let h = open(text_upload(), ViewportKind::TextUpload);
    let mut d = Diff::default();
    // The frame of the area: the smallest field frame around the multi-line input node
    let frame = field_frame(&h, "s-upl-text-input");
    d.bounds("text area frame", frame, [20.0, 80.0, 640.0, 375.0]);
    // The count line, right aligned under the area
    let count = text_in(
        &h,
        "0 character(s)",
        Rect::from_min_max(Pos2::new(0.0, 440.0), Pos2::new(680.0, 500.0)),
    );
    d.place(
        "character count \"0 character(s)\"",
        count,
        &[(Part::Right, 660.0), (Part::MidY, 477.0)],
    );
    d.finish("S-UPL-04 body");
}

/// Covers: [F3][S-UPL-04] The footer of S-UPL-04 (entry-windows.tsx:163-168, `Dialog windowed` footer): a panel bar 680 x 59 from y 501, Cancel (505, 514)
/// and the main button "Upload" (586, 514) 34 px high (disabled while the text is empty) with its right edge at 660.
///
/// Today there is no bar and both buttons sit at x 0 right under the count line.
#[test]
fn text_upload_footer_bar_has_cancel_and_upload_at_the_right() {
    let h = open(text_upload(), ViewportKind::TextUpload);
    let mut d = Diff::default();
    // The bar, then the two buttons at its right end
    check_footer_bar(&mut d, &h, 680.0, 560.0);
    let main = node(&h, "s-upl-text-upload");
    check_footer_buttons(&mut d, node(&h, "s-upl-text-cancel"), main, 514.0, 660.0);
    d.finish("S-UPL-04 footer");
}

// ------------------------------------------------------------------------------------------------------ S-UPL-01, S-UPL-02, S-UPL-03

/// Whether a textured rectangle (an icon) is painted in the middle of `button`.
fn has_icon(h: &Harness<'static, Rig>, button: Option<Rect>) -> bool {
    // An icon is a rectangle with a texture brush; it is inside the button's box
    button.is_some_and(|b| {
        rects(h)
            .iter()
            .any(|r| r.brush.is_some() && b.contains(r.rect.center()))
    })
}

/// Covers: [UI-S-01-09] S-UPL-01 (entry-windows.tsx `ClipboardUploadWindow`, old picture 620 x 500, clipboard holds text): the head has the tile (20, 18)
/// 44 x 44, "Clipboard upload" at x 78 and the summary under it; the read-only text box is the mono box 580 x 260 at (20, 80); the footer
/// bar is 620 x 59 from y 441 with *Cancel* and *Upload* (cloud-upload icon, primary) ending at x 600.
#[test]
fn clipboard_upload_has_the_head_the_mono_box_and_the_footer_of_the_old_window() {
    let h = open(
        Scene::Clipboard(ClipboardContent::Text("hello clipboard".into())),
        ViewportKind::ClipboardUpload,
    );
    let mut d = Diff::default();
    // The head: tile, title, summary line
    let head = Head {
        name: "clipboard upload",
        tile_top: 18.0,
        title: "Clipboard upload",
        subtitle: "Clipboard content: Text, Length: 15",
    };
    check_head(&mut d, &h, &head);
    // The text box: an inset-filled 580 x 260 frame at (20, 80)
    let frame = rect_where(&h, |r| {
        r.fill == INSET && (r.rect.size() - Vec2::new(580.0, 260.0)).abs().max_elem() <= TOL
    });
    d.bounds("text box", frame, [20.0, 80.0, 580.0, 260.0]);
    // The footer: the bar, then Cancel and Upload with its icon
    check_footer_bar(&mut d, &h, 620.0, 500.0);
    let (cancel, main) = (
        node(&h, "s-upl-clipboard-cancel"),
        node(&h, "s-upl-clipboard-upload"),
    );
    check_footer_buttons(&mut d, cancel, main, 454.0, 600.0);
    d.holds("Upload icon", has_icon(&h, main), || {
        "the Upload button has no icon".into()
    });
    d.finish("S-UPL-01");
}

/// Covers: [UI-S-01-10] S-UPL-02 (`UrlUploadWindow` purpose upload, old picture 620 x 260): head tile (20, 18), "URL upload" and "URL to download and upload"; the
/// label "URL" is 6 px above the field frame, which is (20, 104) 580 x 34; the footer bar is 620 x 59 from y 201 with *Cancel* and *Upload* ending at x 600.
#[test]
fn url_upload_has_the_head_the_labelled_field_and_the_footer_of_the_old_window() {
    let h = open(
        Scene::Url(UrlPurpose::Upload, "https://example.com/picture.png".into()),
        ViewportKind::UrlUpload,
    );
    let mut d = Diff::default();
    // The head
    let head = Head {
        name: "url upload",
        tile_top: 18.0,
        title: "URL upload",
        subtitle: "URL to download and upload",
    };
    check_head(&mut d, &h, &head);
    // The label above the field and the field's frame
    let label = text_in(
        &h,
        "URL",
        Rect::from_min_max(Pos2::new(0.0, 70.0), Pos2::new(620.0, 110.0)),
    );
    d.place("label \"URL\"", label, &[(Part::Left, 20.0), (Part::Top, 80.0)]);
    d.bounds(
        "field",
        field_frame(&h, "s-upl-url-input"),
        [20.0, 104.0, 580.0, 34.0],
    );
    // The footer
    check_footer_bar(&mut d, &h, 620.0, 260.0);
    let (cancel, main) = (node(&h, "s-upl-url-cancel"), node(&h, "s-upl-url-submit"));
    check_footer_buttons(&mut d, cancel, main, 214.0, 600.0);
    d.finish("S-UPL-02");
}

/// Covers: [UI-S-01-11] S-UPL-03 (`UrlUploadWindow` purpose shorten, old picture 620 x 260): the head has the tile and the title "Shorten URL" centred on it (middle y 40) and no subtitle; the field and the footer
/// are where S-UPL-02 has them; the main button says "Shorten".
#[test]
fn shorten_url_has_a_head_without_a_subtitle_and_a_shorten_button() {
    let h = open(
        Scene::Url(UrlPurpose::Shorten, "https://example.com/a/very/long/url".into()),
        ViewportKind::UrlUpload,
    );
    let mut d = Diff::default();
    // The tile and the title; there is no subtitle line
    d.at("head tile", head_tile(&h).map(|(t, _)| t), 20.0, 18.0);
    let top_strip = Rect::from_min_max(Pos2::ZERO, Pos2::new(2000.0, 70.0));
    d.place(
        "title \"Shorten URL\"",
        text_in(&h, "Shorten URL", top_strip),
        &[(Part::Left, 78.0), (Part::MidY, 40.0)],
    );
    d.holds(
        "subtitle",
        text_in(
            &h,
            "URL to shorten",
            Rect::from_min_max(Pos2::new(0.0, 30.0), Pos2::new(2000.0, 120.0)),
        )
        .is_none(),
        || "the old Shorten URL head has no subtitle".into(),
    );
    // The field and the footer
    d.bounds(
        "field",
        field_frame(&h, "s-upl-url-input"),
        [20.0, 104.0, 580.0, 34.0],
    );
    check_footer_bar(&mut d, &h, 620.0, 260.0);
    let (cancel, main) = (node(&h, "s-upl-url-cancel"), node(&h, "s-upl-url-submit"));
    check_footer_buttons(&mut d, cancel, main, 214.0, 600.0);
    d.holds(
        "main button text",
        text_in(
            &h,
            "Shorten",
            Rect::from_min_max(Pos2::new(400.0, 200.0), Pos2::new(620.0, 260.0)),
        )
        .is_some(),
        || "the main button does not say Shorten".into(),
    );
    d.finish("S-UPL-03");
}

// ------------------------------------------------------------------------------------------------------ S-PIPE-04

/// S-PIPE-04 as the old picture shows it: `shot.png` exists, the name field holds "shot (copy)", the unique name is "shot (0).png".
fn file_exists() -> Scene {
    let view = FileExistsView {
        path: "/Users/e2e/Screenshots/0000-00/shot.png".into(),
        stem: "shot".into(),
        extension: ".png".into(),
        unique_name: "shot (0).png".into(),
    };
    let mut state = FileExistsState::new(&view);
    state.name = "shot (copy)".into();
    Scene::Exists(view, state)
}

/// Covers: [UI-S-01-12] S-PIPE-04 (`file-exists.tsx`, old picture 580 x 540): the head has the amber tile, "A file with this name already exists" and "Choose a new file
/// name or select how ShareX should continue."; the path chip is (20, 80) 540 x 40; the label "New file name" is at y 134 and the mono field (20, 158) 540 x 34;
/// the four action rows are 540 x 62 at y 206, 276, 346 and 416 (8 px apart), the first one (*Use new name*) is the accent card with the key cap Enter, the last
/// (*Cancel*) has the key cap Esc and the line "Do not save"; there is no footer.
#[test]
fn file_exists_has_the_head_the_path_chip_the_field_and_four_action_rows_of_the_old_window() {
    let h = open(file_exists(), ViewportKind::FileExists);
    let mut d = Diff::default();
    // The head
    let head = Head {
        name: "file exists",
        tile_top: 18.0,
        title: "A file with this name already exists",
        subtitle: "Choose a new file name or select how ShareX should continue.",
    };
    check_head(&mut d, &h, &head);
    // The path chip, the label and the field
    d.bounds(
        "path chip",
        node(&h, "s-pipe-exists-path"),
        [20.0, 80.0, 540.0, 40.0],
    );
    let label = text_in(
        &h,
        "New file name",
        Rect::from_min_max(Pos2::new(0.0, 125.0), Pos2::new(580.0, 158.0)),
    );
    d.place(
        "label \"New file name\"",
        label,
        &[(Part::Left, 20.0), (Part::Top, 134.0)],
    );
    d.bounds(
        "name field",
        field_frame(&h, "s-pipe-exists-name"),
        [20.0, 158.0, 540.0, 34.0],
    );
    // The four rows
    for (which, top) in [
        ("rename", 206.0),
        ("overwrite", 276.0),
        ("unique", 346.0),
        ("cancel", 416.0),
    ] {
        d.bounds(
            &format!("row {which}"),
            node(&h, &format!("s-pipe-exists-{which}")),
            [20.0, top, 540.0, 62.0],
        );
    }
    // The texts of the rows: titles, the file each ends with, the key caps
    let window = Rect::from_min_max(Pos2::ZERO, Pos2::new(580.0, 540.0));
    // Each text has to be painted somewhere in the window
    for text in [
        "Use new name",
        "shot (copy).png",
        "Overwrite",
        "shot.png",
        "Use unique name",
        "shot (0).png",
        "Cancel",
        "Do not save",
        "Enter",
        "Esc",
    ] {
        d.holds(
            &format!("text \"{text}\""),
            text_in(&h, text, window).is_some(),
            || "not painted".into(),
        );
    }
    d.finish("S-PIPE-04");
}

/// Covers: [UI-S-01-13] S-PIPE-04 (`file-exists.tsx`: `word-break: break-all`): a path longer than the chip breaks at the edge of the chip, not at a hyphen:
/// the first line has as many characters as fit in the 490 px between the icon and the right padding (68 monospace characters of 7.2 px), and the
/// chip grows by one 18 px line.
#[test]
fn file_exists_breaks_a_long_path_at_the_edge_of_the_chip() {
    // A real temporary path: it has hyphens where a word-wrap would break early
    let path = "/var/folders/x4/ngbm_xys5t92wmtd148t7g7c0000gn/T/sharex-e2e-1558-0/Screenshots/shot.png";
    let view = FileExistsView {
        path: path.into(),
        stem: "shot".into(),
        extension: ".png".into(),
        unique_name: "shot (2).png".into(),
    };
    let state = FileExistsState::new(&view);
    let h = open(Scene::Exists(view, state), ViewportKind::FileExists);
    // The painted path: one text shape with two rows
    let shape = h
        .state()
        .shapes
        .iter()
        .find_map(|s| {
            // The text shape that holds the whole path
            if let Shape::Text(t) = s {
                return (t.galley.text() == path).then(|| t.clone());
            }
            None
        })
        .expect("the path was painted");
    let first = shape.galley.rows[0].glyphs.len();
    assert!(
        (67..=69).contains(&first),
        "the first line holds {first} characters, not 68"
    );
    assert_eq!(shape.galley.rows.len(), 2, "rows of the path");
    // The chip is 2 + 20 + 2 x 18 = 58 px high
    let chip = node(&h, "s-pipe-exists-path").expect("the chip");
    assert!(
        (chip.height() - 58.0).abs() <= TOL,
        "the chip is {} high, not 58",
        chip.height()
    );
}

// ------------------------------------------------------------------------------------------------------ S-PIPE-05 / S-PIPE-06

/// The footer buttons of the upload confirmation, measured in the old pictures (440 x 260): the band is 59 px from y 201, the buttons are 34 px high from y 214
/// and the main one ends at x 420.
fn check_confirm_footer(d: &mut Diff, h: &Harness<'static, Rig>) {
    check_footer_bar(d, h, 440.0, 260.0);
    check_footer_buttons(
        d,
        node(h, "s-pipe-confirm-cancel"),
        node(h, "s-pipe-confirm-ok"),
        214.0,
        420.0,
    );
}

/// The "Don't show this message again." row of the old pictures: the 16 px box at (20, 81) and the label 47 px from the left.
fn check_confirm_checkbox(d: &mut Diff, h: &Harness<'static, Rig>) {
    // The box: the painted 16 x 16 square near the top left of the body (the node of the row also holds the label)
    let square = rect_where(h, |r| {
        // About 16 x 16 and in the body's first row
        (r.rect.size() - Vec2::splat(16.0)).abs().max_elem() <= 1.0
            && r.rect.left() < 40.0
            && r.rect.top() > 70.0
    });
    d.bounds("checkbox", square, [20.0, 81.0, 16.0, 16.0]);
    let label = text_in(
        h,
        "Don't show this message again.",
        Rect::from_min_max(Pos2::new(0.0, 70.0), Pos2::new(440.0, 110.0)),
    );
    d.place("checkbox label", label, &[(Part::Left, 47.0), (Part::MidY, 89.0)]);
}

/// Covers: [UI-S-01-14] S-PIPE-05 (`upload-confirm.tsx` large file, old picture 440 x 260): the amber tile at (20, 18), the 17 px title "You are attempting to upload a large file." 78 px from the left,
/// the size line under it, the checkbox row at y 81 and the footer band with *Cancel* and *Continue* ending at x 420.
#[test]
fn large_file_confirm_has_the_head_the_checkbox_and_the_footer_of_the_old_window() {
    // The data of the old picture: a size of 0.0 MB over a limit of 0 MB
    let view = UploadConfirmView {
        kind: UploadConfirmKind::LargeFile,
        size_bytes: Some(0),
        limit_mb: Some(0),
        count: None,
    };
    let h = open(
        Scene::Confirm(view, ConfirmState::default()),
        ViewportKind::UploadConfirm,
    );
    let mut d = Diff::default();
    // The head, the checkbox row and the footer, each compared with the old picture
    let head = Head {
        name: "large file",
        tile_top: 18.0,
        title: "You are attempting to upload a large file.",
        subtitle: "File size: 0.0 MB (warning limit: 0 MB)",
    };
    check_head(&mut d, &h, &head);
    check_confirm_checkbox(&mut d, &h);
    check_confirm_footer(&mut d, &h);
    d.holds(
        "main button text",
        text_in(
            &h,
            "Continue",
            Rect::from_min_max(Pos2::new(300.0, 200.0), Pos2::new(440.0, 260.0)),
        )
        .is_some(),
        || "the main button does not say Continue".into(),
    );
    d.finish("S-PIPE-05");
}

/// Covers: [UI-S-01-15] S-PIPE-06 (`upload-confirm.tsx` multi upload, old picture 440 x 260): the accent tile at (20, 18) and the title alone, centred on the tile (middle y 40);
/// the checkbox row and the footer are where S-PIPE-05 has them; the main button says *Upload* and has the cloud-upload icon.
#[test]
fn multi_upload_confirm_has_a_head_without_a_subtitle_and_an_upload_button_with_its_icon() {
    let view = UploadConfirmView {
        kind: UploadConfirmKind::MultiUpload,
        size_bytes: None,
        limit_mb: None,
        count: Some(11),
    };
    let h = open(
        Scene::Confirm(view, ConfirmState::default()),
        ViewportKind::UploadConfirm,
    );
    let mut d = Diff::default();
    // The tile and the title; there is no subtitle line
    d.at("head tile", head_tile(&h).map(|(t, _)| t), 20.0, 18.0);
    let top_strip = Rect::from_min_max(Pos2::ZERO, Pos2::new(2000.0, 70.0));
    d.place(
        "title",
        text_in(&h, "Are you sure you want to upload 11 files?", top_strip),
        &[(Part::Left, 78.0), (Part::MidY, 40.0)],
    );
    check_confirm_checkbox(&mut d, &h);
    check_confirm_footer(&mut d, &h);
    d.holds(
        "main button icon",
        has_icon(&h, node(&h, "s-pipe-confirm-ok")),
        || "the Upload button has no icon".into(),
    );
    d.finish("S-PIPE-06");
}

// ------------------------------------------------------------------------------------------------------ S-08

/// `$TS packages/i18n/src/en.ts` `afterCapture.*` in the order of `WINDOW_AFTER_CAPTURE_FLAGS` (after-capture.tsx:36: every
/// task but the two that open a window).
const OLD_CAPTURE_LABELS: [&str; 20] = [
    "Beautify image",
    "Add image effects",
    "Open in image editor",
    "Copy image to clipboard",
    "Pin to screen",
    "Print image",
    "Save image to file",
    "Save image to file as...",
    "Save thumbnail image to file",
    "Perform actions",
    "Copy file to clipboard",
    "Copy file path to clipboard",
    "Copy folder path to clipboard",
    "Show file in explorer",
    "Analyze image",
    "Scan QR code",
    "Recognize text (OCR)",
    "Show \"Before upload\" window",
    "Upload image to host",
    "Delete file locally",
];

/// The text shape whose text holds `part`, the first one painted.
fn painted(h: &Harness<'static, Rig>, part: &str) -> Option<TextShape> {
    h.state().shapes.iter().find_map(|s| {
        // Only text shapes, and only the one with the asked words
        if let Shape::Text(t) = s {
            return t.galley.text().contains(part).then(|| t.clone());
        }
        None
    })
}

/// The font of the section that draws the first character of `part` in `text`.
fn font_of(text: &TextShape, part: &str) -> Option<egui::FontId> {
    let at = text.galley.text().find(part)?;
    text.galley
        .job
        .sections
        .iter()
        .find(|s| s.byte_range.start.0 <= at && at < s.byte_range.end.0)
        .map(|s| s.format.font_id.clone())
}

/// Covers: [UI-S-08-01] The after-capture list reads as `$TS`: its labels, in order, are the `afterCapture.*` words, so the
/// image editor task is "Open in image editor" (no "Annotate image") and the explorer task is "Show file in explorer".
#[test]
fn the_after_capture_list_has_the_old_labels() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    // Every flag row with its height on screen, so the order is the drawn one
    let mut rows: Vec<(f64, String)> = h
        .query_all_by(|n| {
            n.author_id()
                .is_some_and(|id| id.starts_with("s-pipe-after-flag-"))
        })
        .map(|n| {
            let node = n.accesskit_node();
            (node.bounding_box().unwrap().y0, node.label().unwrap_or_default())
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let labels: Vec<String> = rows.into_iter().map(|(_, label)| label).collect();
    assert_eq!(labels, OLD_CAPTURE_LABELS);
}

/// Covers: [UI-S-08-02] The preview picture sits in the middle of its card (`.preview { place-items: center }`): in the three
/// pipeline windows the two centres differ by at most 1 px.
#[test]
fn the_preview_picture_is_in_the_middle_of_its_card() {
    let mut off = Vec::new();
    // Each window of the card that has a preview
    for (name, scene, kind) in [
        ("S-PIPE-01", after_capture(), ViewportKind::AfterCapture),
        ("S-PIPE-02", before_upload(), ViewportKind::BeforeUpload),
        ("S-PIPE-03", after_upload(), ViewportKind::AfterUpload),
    ] {
        let h = open(scene, kind);
        // Both the card and the picture must be on screen
        let (Some(card), Some(picture)) = (node(&h, "s-pipe-preview"), node(&h, "s-pipe-preview-image"))
        else {
            off.push(format!("{name}: no preview"));
            continue;
        };
        let gap = picture.center() - card.center();
        // More than 1 px off in either direction
        if gap.x.abs() > 1.0 || gap.y.abs() > 1.0 {
            off.push(format!("{name}: the picture is {gap:?} from the card's middle"));
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}

/// Covers: [UI-S-08-03] The before-upload prompt draws the file name and the destination in bold and the rest regular
/// (before-upload.tsx:40 `renderEmphasis`).
#[test]
fn the_before_upload_prompt_has_the_file_and_destination_in_bold() {
    let h = open(before_upload(), ViewportKind::BeforeUpload);
    // The prompt is one text whose sections carry the fonts
    let prompt = painted(&h, "is about to be uploaded").unwrap();
    let family = |part: &str| font_of(&prompt, part).map(|f| f.family);
    let bold = Some(sx_ui_kit::fonts::weight_family(700));
    assert_eq!(family("shot.png"), bold, "file name");
    assert_eq!(family("Custom ["), bold, "destination");
    assert_ne!(family("is about"), bold, "the sentence around them");
}

/// Covers: [UI-S-08-04] The after-capture list overflows and shows the old window's classic scroll bar: in the old picture a
/// 15 px track (grey 45) from x 404, y 154..525, with an 8 px handle (grey 107) at x 408 from y 157.
#[test]
fn the_overflowing_after_capture_list_shows_the_old_scroll_bar() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    let mut d = Diff::default();
    // The track first, then the handle inside it
    let track = rect_where(&h, |r| {
        r.fill == Color32::from_gray(45) && (r.rect.width() - 15.0).abs() < 0.5
    });
    d.place(
        "track",
        track,
        &[(Part::Left, 404.0), (Part::Top, 154.0), (Part::Bottom, 525.0)],
    );
    let handle = rect_where(&h, |r| {
        r.fill == Color32::from_gray(107) && (r.rect.width() - 8.0).abs() < 0.5
    });
    d.place("handle", handle, &[(Part::Left, 408.0), (Part::Top, 157.0)]);
    d.finish("S-PIPE-01");
}

/// Covers: [UI-S-08-05] A long format name wraps inside its 150 px column instead of running into the value
/// (after-upload-window.tsx:25 `width: 150`), and the value is 12 px monospace cut with an ellipsis (`mono small ellipsis`).
#[test]
fn a_long_format_name_wraps_and_a_long_value_ends_in_an_ellipsis() {
    let h = open(after_upload(), ViewportKind::AfterUpload);
    // The name column starts at x 123 (row left 25 + 10 + the 78 px badge + 10)
    let name = painted(&h, "Linked Thumbnail for Forums").unwrap();
    assert_eq!(name.galley.rows.len(), 2, "the long name takes two lines");
    assert!(
        text_rect(&name).right() <= 123.0 + 150.0,
        "{:?}",
        text_rect(&name)
    );
    let value = painted(&h, "[url=").unwrap();
    assert_eq!(
        font_of(&value, "[url=").map(|f| (f.family, f.size)),
        Some((egui::FontFamily::Monospace, 12.0))
    );
    assert!(value.galley.elided, "the long value ends in an ellipsis");
}

/// Covers: [UI-S-08-06] The format rows look as `.li` and `.badge.outline`: an outlined 78 x 22 pill at x 35, and the selected
/// row has the 3 px accent bar at its left edge (x 25) with its name in the normal text colour.
#[test]
fn format_rows_have_outlined_badges_and_an_accent_bar_on_the_selected_one() {
    let h = open(after_upload(), ViewportKind::AfterUpload);
    let (accent, text) = (h.state().theme.accent.start, h.state().theme.palette().text);
    // The pills: outlined, unfilled, one column wide
    let pills = rects(&h)
        .into_iter()
        .filter(|r| {
            r.stroke.color == CONTROL_BORDER
                && r.fill.a() == 0
                && (r.rect.size() - Vec2::new(78.0, 22.0)).abs().max_elem() < 0.5
                && (r.rect.left() - 35.0).abs() < 1.0
        })
        .count();
    assert!(pills >= 7, "an outlined badge per row, found {pills}");
    let bar = rect_where(&h, |r| {
        r.fill == accent && (r.rect.width() - 3.0).abs() < 0.5 && (r.rect.left() - 25.0).abs() < 1.0
    });
    assert!(bar.is_some(), "no accent bar on the selected row");
    let selected = painted(&h, "Full URL").unwrap();
    let colour = selected.galley.job.sections[0].format.color;
    assert_eq!(colour, text, "the selected name keeps the text colour");
}

/// Covers: [UI-S-08-07] The preview's size badge is always dark with white text (preview-surface.tsx:89
/// `rgba(15,16,20,.78)` / `#fff`).
#[test]
fn the_size_badge_is_dark_with_white_text() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    // 78 % of 255 is 199
    let dark = Color32::from_rgba_unmultiplied(15, 16, 20, 199);
    assert!(rect_where(&h, |r| r.fill == dark).is_some(), "no dark pill");
    let size = painted(&h, "320").unwrap();
    assert_eq!(size.galley.job.sections[0].format.color, Color32::WHITE);
}

/// Covers: [UI-S-08-08] Monospace where `$TS` has it, at 12 px (`.mono`): the after-capture file name field and the result
/// URL under "Upload complete".
#[test]
fn the_file_name_and_the_result_url_are_12_px_monospace() {
    let mono = Some((egui::FontFamily::Monospace, 12.0));
    let h = open(after_capture(), ViewportKind::AfterCapture);
    // The name alone, without its extension: list rows scrolled out of view are painted there too, so match the whole text
    let typed = h
        .state()
        .shapes
        .iter()
        .find_map(|s| {
            // Only the text that is exactly the name
            if let Shape::Text(t) = s {
                return (t.galley.text() == "shot").then(|| t.clone());
            }
            None
        })
        .unwrap();
    assert_eq!(
        font_of(&typed, "shot").map(|f| (f.family, f.size)),
        mono,
        "file name"
    );
    let h = open(after_upload(), ViewportKind::AfterUpload);
    let url = h
        .state()
        .shapes
        .iter()
        .find_map(|s| {
            // The result line is the URL alone, above the list (the rows are lower)
            if let Shape::Text(t) = s {
                return (t.galley.text().starts_with("http://") && text_rect(t).top() < 90.0)
                    .then(|| t.clone());
            }
            None
        })
        .unwrap();
    assert_eq!(
        font_of(&url, "http").map(|f| (f.family, f.size)),
        mono,
        "result URL"
    );
}

/// Covers: [UI-S-08-09] The "Destination" card heading is `.card-h`: 15 px at weight 600 with its icon in the accent colour
/// (surfaces.tsx:80 `tone="accent"`).
#[test]
fn the_destination_card_heading_is_semibold_with_an_accent_icon() {
    let h = open(before_upload(), ViewportKind::BeforeUpload);
    let title = painted(&h, "Destination").unwrap();
    assert_eq!(
        font_of(&title, "Destination").map(|f| (f.family, f.size)),
        Some((sx_ui_kit::fonts::weight_family(600), 15.0))
    );
    let accent = h.state().theme.accent.start;
    // A picture shape (it has a texture brush), 16 px, on the title's line
    let middle = text_rect(&title).center().y;
    let icon = rects(&h).into_iter().find(|r| {
        r.brush.is_some() && (r.rect.width() - 16.0).abs() < 0.5 && (r.rect.center().y - middle).abs() <= TOL
    });
    assert_eq!(icon.map(|r| r.fill), Some(accent), "the heading icon's tint");
}

/// Covers: [UI-S-08-10] No focus halo on *Upload* at rest, although it holds the focus so Enter answers it.
#[test]
fn the_upload_button_has_no_ring_at_rest() {
    let h = open(before_upload(), ViewportKind::BeforeUpload);
    let button = node(&h, "s-pipe-before-upload").unwrap();
    let accent = h.state().theme.accent.start;
    // A ring is an accent stroke around the button
    let ring = rect_where(&h, |r| {
        r.stroke.width > 0.0
            && r.stroke.color == accent
            && r.rect.expand(3.0).contains_rect(button)
            && r.rect.width() < 160.0
    });
    assert_eq!(ring, None);
}

/// Covers: [UI-S-08-11] The 13 px subtitle breaks where the old picture breaks it: "happens" is the last word of the first
/// line (`docs/old_screenshot/s-pipe-01`: CoreText tracks SF by -0.08 px at 13 px).
#[test]
fn the_after_capture_subtitle_breaks_after_happens() {
    let h = open(after_capture(), ViewportKind::AfterCapture);
    let subtitle = painted(&h, "Review the captured").unwrap();
    let first = subtitle.galley.rows[0].text();
    assert_eq!(
        first.trim_end(),
        "Review the captured content and choose what happens"
    );
}
