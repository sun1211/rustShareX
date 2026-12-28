//! LAY-HIST: the two history windows have the layout of the Electron pictures (owner rule: the Electron window size, the same
//! regions, paddings and controls in the same place, within 4 px). S-HIST-01 History and S-HIST-02 Image history.
//!
//! Spec: the `$TS` components `packages/ui-dom/src/history/history-window.tsx` and `image-history-window.tsx`, drawn with the
//! kit CSS of `docs/design/v2/sharex-design.html` (`.toolbar` padding 6 / 10 and gap 4, `.btn.sm` 28 px with 10 px sides and a 6 px
//! gap, `.input` 34 px, `.table` th 8 / 12 and td 7 / 12, `.p16`, `.preview.noimg`, `.hist-cell`, `.badge`,
//! `.overlay-card` with `.dlg-head` 18 / 20 / 6, `.dlg-body` 12 / 20 / 16 and `.dlg-foot` 12 / 20).
//!
//! The numbers below are read from the Electron pictures `target/parity/electron/s-hist-01.dark.png` (1300 x 700) and
//! `s-hist-02.dark.png` (1100 x 720) with a pixel scan and agree with the CSS above. S-HIST-01: toolbar 46 px plus its 1 px
//! border (line at y 46), search box (10, 6) 34 px high ending at x 824, five 28 px buttons from y 9 with 4 px between them and the
//! last one ending at x 1290, column header 34 px plus its border (line at y 81), rows 33 px from y 82, the date text at x 64, the
//! file name at x 336 and the URL at x 580, the side column 300 px wide with its 1 px line at x 1000 and a bordered card at
//! (1017, 63) 267 x 621 holding the centred icon and "Select an item to preview". S-HIST-02: tiles 250 x 184 from (8, 55) with
//! 12 px gaps, a 32 px header and a 150 px picture, a star pill 32 x 22 on the favourite and a 32 px play circle on the video.
//! They are written out by hand, never read from the code under test.
//!
//! Conflicts between the design and the Electron pictures (the picture wins for positions): the design draws the grid with
//! `.p16` (16 px) where the picture has 8 px; the design's search box is 360 px wide where the picture's grows to 814 px.
//!
//! How it is measured: each window is drawn through its own `WindowContent::show` on a root area that starts at (0, 0) and is as
//! big as the window (the size the shell opens the kind with), so the numbers are window coordinates. Controls are found by their
//! AccessKit ids, what the window paints (bands, lines, texts, badges) by the shapes of the frame. Every difference is collected,
//! so a red run lists all of them.
//!
//! Covers: [F-HIST-01][F-HIST-02][S-HIST-01][S-HIST-02]
#![cfg(feature = "ui")]
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::epaint::{RectShape, TextShape};
use egui::{Color32, Pos2, Rect, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_history::ui::{HistoryWindow, ImageHistoryWindow};
use sx_feature_history::{HISTORY_EN, History};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer, KernelBuilder};
use sx_platform::history_db::HistoryItem;
use sx_shell::intents::{Intent, Intents};
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// How far a position or a size may be from the Electron one, in px.
const TOL: f32 = 4.0;

// Dark tokens of the design file (html:108-125), the colours the Electron pictures were scanned for.
/// `--sx-color-bg-app`: the list and the grid.
const APP: Color32 = Color32::from_rgb(19, 20, 23);
/// `--sx-color-bg-toolbar`.
const TOOLBAR: Color32 = Color32::from_rgb(22, 23, 26);
/// `--sx-color-bg-panel`: the column header and the side column.
const PANEL: Color32 = Color32::from_rgb(25, 26, 30);
/// `--sx-color-bg-card`: a tile.
const CARD: Color32 = Color32::from_rgb(31, 32, 37);
/// `--sx-color-bg-inset`: the preview and a tile's picture.
const INSET: Color32 = Color32::from_rgb(16, 17, 20);
/// `--sx-color-border`.
const BORDER: Color32 = Color32::from_rgb(42, 43, 50);
/// `--sx-color-border-strong`: the frame of an overlay card.
const BORDER_STRONG: Color32 = Color32::from_rgb(64, 66, 76);
/// `--sx-color-control-border`: the frame of a field.
const CONTROL_BORDER: Color32 = Color32::from_rgb(52, 53, 61);
/// `--sx-color-bg-panel`, light theme.
const PANEL_LIGHT: Color32 = Color32::from_rgb(250, 250, 252);
/// `--sx-color-bg-inset`, light theme: the preview card.
const INSET_LIGHT: Color32 = Color32::from_rgb(236, 238, 242);

// ------------------------------------------------------------------------------------------------------ the rig

/// Stands in for the settings feature: the slice the windows read.
struct Settings;

impl Feature for Settings {
    fn id(&self) -> &'static str {
        "settings-standin"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, AppConfigView::default())
    }
}

/// The window, the kernel behind it and the shapes of the last frame.
struct Rig {
    window: Box<dyn WindowContent>,
    k: TestKernel,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
    /// The shapes of every layer in the last frame (the window and its overlays), nested lists unpacked.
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

/// One stored row.
fn row(name: &str, path: &str, kind: &str, url: &str, day: u32) -> HistoryItem {
    HistoryItem {
        file_name: name.into(),
        file_path: path.into(),
        date_time: format!("2024-01-{day:02}T12:00:00"),
        item_type: kind.into(),
        url: url.into(),
        ..HistoryItem::default()
    }
}

/// The rows of the Electron pictures (`visual-history.test.ts`): a favourite picture, a link, a text, a video and six pictures,
/// newest first.
fn seeded() -> Vec<HistoryItem> {
    let mut rows = Vec::new();
    // Six pictures, the oldest rows
    for i in 1..=6u32 {
        rows.push(row(
            &format!("Capture_{i}.png"),
            &format!("/pics/Capture_{i}.png"),
            "Image",
            &format!("https://i.example.com/{i}.png"),
            i,
        ));
    }
    rows.push(row("Recording.mp4", "/pics/Recording.mp4", "File", "", 7));
    rows.push(row("notes.txt", "/docs/notes.txt", "Text", "", 8));
    rows.push(row("", "", "URL", "https://example.com/page", 9));
    // The newest row is the favourite picture
    let mut fav = row("Favourite.png", "/pics/Favourite.png", "Image", "", 10);
    fav.tags.insert("Favorite".to_owned(), None);
    rows.push(fav);
    rows
}

impl Rig {
    /// The kernel with the seeded rows (`rows` of them, newest first in the window) and the window of `image`.
    fn new(image: bool, mode: Mode, rows: &[HistoryItem]) -> Self {
        // The platform has the rows in its in-memory history database
        let p = fake_platform();
        // One insert per row, oldest first, so the newest row has the highest id
        for r in rows {
            p.history.add(r).unwrap();
        }
        // The kernel runs the history feature on that platform
        let k = TestKernel::with(KernelBuilder::new().add(Settings).add(History::new(&p)))
            .platform(p)
            .start()
            .unwrap();
        // The English texts the window draws
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "shell", sx_shell::SHELL_EN).unwrap();
        // The catalogue says "Stats" as the old toolbar does (it said "Statistics" before S-12)
        i18n.add_resource("en", "history", HISTORY_EN).unwrap();
        // The image window and the list window are different contents
        let window: Box<dyn WindowContent> = if image {
            Box::new(ImageHistoryWindow::default())
        } else {
            Box::new(HistoryWindow::default())
        };
        Self {
            window,
            k,
            theme: Theme::new(mode, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
            shapes: Vec::new(),
        }
    }

    /// One frame: the window draws in a child that has the whole area, then its intents reach the kernel.
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        sx_ui_kit::fonts::install(ui.ctx());
        // The real window's root ui starts at (0, 0) and fills the window; the harness insets its own ui by 8 points
        let area = Rect::from_min_size(Pos2::ZERO, ui.ctx().content_rect().size());
        let mut window = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let view = self.k.view();
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(&mut window, &mut cx);
        // The shapes are handed over at the end of the pass, so read them before the frame ends: the window's own layer and the
        // layers of its overlays
        let ctx = window.ctx().clone();
        let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
        layers.push(window.layer_id());
        let mut shapes = Vec::new();
        ctx.graphics(|g| {
            // Every layer that has a paint list
            for layer in &layers {
                // A layer without shapes has no list
                if let Some(list) = g.get(*layer) {
                    list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                }
            }
        });
        self.shapes = shapes;
        // Each intent is a command to run, like the shell would send it
        for intent in self.intents.drain() {
            // Only commands matter here
            if let Intent::Run(request) = intent {
                self.k.dispatch(request).unwrap();
                self.k.settle().unwrap();
            }
        }
    }
}

/// The window of `image` at the size the shell opens it with, drawn until icons and rows are in.
fn open(image: bool, mode: Mode) -> Harness<'static, Rig> {
    open_with(image, mode, &seeded())
}

/// Like [`open`] with other rows.
fn open_with(image: bool, mode: Mode, rows: &[HistoryItem]) -> Harness<'static, Rig> {
    // The window kind decides the size the shell opens it with
    let kind = if image {
        ViewportKind::ImageHistory
    } else {
        ViewportKind::History
    };
    let (w, h) = kind.default_size();
    // The window is drawn through the rig, with the focus on, until the rows and icons are in
    let mut harness = Harness::builder()
        .with_size(Vec2::new(w as f32, h as f32))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), Rig::new(image, mode, rows));
    harness.input_mut().focused = true;
    harness.run_steps(8);
    harness
}

/// Clicks the node `id` and lets the window answer.
fn click(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(6);
}

/// Clicks the node `id` with the right button (the pointer rests on it first, as it does for a user).
fn secondary_click(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).hover();
    h.run_steps(2);
    h.get_by(|n| n.author_id() == Some(id)).click_secondary();
    h.run_steps(6);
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

/// The first painted text that is exactly `text`.
fn text(h: &Harness<'static, Rig>, text: &str) -> Option<Rect> {
    h.state().shapes.iter().find_map(|s| {
        // A text shape with exactly this text
        if let Shape::Text(t) = s {
            return (t.galley.text() == text).then(|| text_rect(t));
        }
        None
    })
}

/// The first painted text that starts with `start`.
fn text_starting(h: &Harness<'static, Rig>, start: &str) -> Option<Rect> {
    h.state().shapes.iter().find_map(|s| {
        // A text shape that starts with this text
        if let Shape::Text(t) = s {
            return t.galley.text().starts_with(start).then(|| text_rect(t));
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

/// A painted rectangle of the colour `fill` whose size is `size` and whose top left corner is at `at`, both within 4 px.
fn filled(h: &Harness<'static, Rig>, fill: Color32, size: Vec2, at: Pos2) -> Option<Rect> {
    rects(h)
        .into_iter()
        .find(|r| {
            // Colour, size and place all have to match
            r.fill == fill
                && (r.rect.size() - size).abs().max_elem() <= TOL
                && (r.rect.min - at).abs().max_elem() <= TOL
        })
        .map(|r| r.rect)
}

/// A painted 1 px line (a filled rectangle at most 1.5 px thick) of the colour `color` that is `length` long and starts at `at`.
fn line(h: &Harness<'static, Rig>, color: Color32, horizontal: bool, length: f32, at: Pos2) -> Option<Rect> {
    rects(h)
        .into_iter()
        .find(|r| {
            // The thin side is 1 px, the long side is the length, and the start is near
            let (thin, long) = if horizontal {
                (r.rect.height(), r.rect.width())
            } else {
                (r.rect.width(), r.rect.height())
            };
            r.fill == color
                && thin <= 1.5
                && (long - length).abs() <= TOL
                && (r.rect.min - at).abs().max_elem() <= TOL
        })
        .map(|r| r.rect)
}

/// The frame of the field whose AccessKit node has the id `id`: the smallest 1 px frame in the field border colour (or the accent while focused) that holds the
/// node (the node itself is the inner text edit, without the frame and its padding).
fn field_frame(h: &Harness<'static, Rig>, id: &str) -> Option<Rect> {
    let inner = node(h, id)?;
    rects(h)
        .into_iter()
        .filter(|r| {
            // A field's frame has the control border, or the accent border while the field has the focus
            let accent = h.state().theme.accent.start;
            r.stroke.width > 0.0
                && (r.stroke.color == CONTROL_BORDER || r.stroke.color == accent)
                && r.rect.contains_rect(inner)
        })
        .map(|r| r.rect)
        .min_by(|a, b| a.area().total_cmp(&b.area()))
}

/// Whether a textured rectangle (an icon) is painted whose middle is within 4 px of `centre` and that is `side` px wide.
fn icon_at(h: &Harness<'static, Rig>, centre: Pos2, side: f32) -> bool {
    rects(h).iter().any(|r| {
        // An icon is a textured rectangle
        r.brush.is_some()
            && (r.rect.center() - centre).abs().max_elem() <= TOL
            && (r.rect.width() - side).abs() <= TOL
    })
}

/// One measure of a rectangle.
#[derive(Clone, Copy)]
enum Part {
    Left,
    Top,
    Right,
    Bottom,
    Width,
    Height,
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
            Part::Bottom => (r.bottom(), "bottom edge"),
            Part::Width => (r.width(), "width"),
            Part::Height => (r.height(), "height"),
            Part::MidX => (r.center().x, "middle x"),
            Part::MidY => (r.center().y, "middle y"),
        }
    }
}

/// The collected differences of one window.
#[derive(Default)]
struct Diff(Vec<String>);

impl Diff {
    /// Every `(part, want)` of `got` is within `tol` px; a missing `got` (`None`) is one difference, a NaN is a difference too.
    fn place_within(&mut self, what: &str, got: Option<Rect>, tol: f32, wants: &[(Part, f32)]) {
        // Not there: say so once and stop
        let Some(rect) = got else {
            self.0.push(format!("{what}: not found"));
            return;
        };
        // There: compare each measure (a comparison with NaN is false, so a NaN is a difference as well)
        for (part, want) in wants {
            let (value, name) = part.of(rect);
            let within = (value - want).abs() <= tol;
            // Outside the tolerance (a NaN is outside it too): record how far
            if !within {
                self.0.push(format!("{what} {name}: {value:.1}, Electron {want}"));
            }
        }
    }

    /// [`Self::place_within`] with the 4 px tolerance.
    fn place(&mut self, what: &str, got: Option<Rect>, wants: &[(Part, f32)]) {
        self.place_within(what, got, TOL, wants);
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

/// The ids of the toolbar buttons of the history window, left to right, and the widths the Electron picture has for them (icon,
/// label and the 10 px sides: 101, 97, 74, 82, 92 px).
const TOOLS: [(&str, f32); 5] = [
    ("s-hist-tool-advanced", 101.0),
    ("s-hist-tool-favorites", 97.0),
    ("s-hist-tool-stats", 74.0),
    ("s-hist-tool-import", 82.0),
    ("s-hist-tool-settings", 92.0),
];

/// The toolbar of a window `width` wide: the band and its border, the search box, the buttons.
fn check_toolbar(d: &mut Diff, h: &Harness<'static, Rig>, width: f32, tools: &[(&str, f32)]) {
    // The band is toolbar-coloured, 46 px high, with a 1 px line under it (so the toolbar is 47 px)
    d.holds(
        "toolbar band",
        filled(h, TOOLBAR, Vec2::new(width, 46.0), Pos2::ZERO).is_some(),
        || format!("no {width} x 46 toolbar-coloured band at (0, 0)"),
    );
    d.holds(
        "toolbar border",
        line(h, BORDER, true, width, Pos2::new(0.0, 46.0)).is_some(),
        || format!("no 1 px border line {width} long at y 46"),
    );
    // The search box: its frame starts at (10, 6) and is 34 px high; it ends 4 px before the first button
    let search = field_frame(h, "s-hist-search");
    d.place(
        "search box",
        search,
        &[(Part::Left, 10.0), (Part::Top, 6.0), (Part::Height, 34.0)],
    );
    // The buttons: each 28 px high from y 9, widths of the Electron picture, 4 px apart, the last one 10 px from the edge
    let mut previous: Option<Rect> = search;
    // One check per button, left to right
    for (id, want_width) in tools {
        let button = node(h, id);
        d.place(
            id,
            button,
            &[(Part::Top, 9.0), (Part::Height, 28.0), (Part::Width, *want_width)],
        );
        // 4 px between neighbours (the search box is the first neighbour)
        let gap = button.zip(previous).map(|(b, p)| b.left() - p.right());
        d.holds(
            &format!("gap before {id}"),
            gap.is_some_and(|g| (g - 4.0).abs() <= 2.0),
            || format!("{gap:?}, Electron 4"),
        );
        previous = button;
    }
    d.place_within(
        "last toolbar button",
        previous,
        2.0,
        &[(Part::Right, width - 10.0)],
    );
    // Every button has an icon in front of its label: a 16 px glyph 10 px inside the button
    for (id, _) in tools {
        // A button that is not there was reported above
        if let Some(b) = node(h, id) {
            d.holds(
                &format!("icon of {id}"),
                icon_at(h, Pos2::new(b.left() + 10.0 + 8.0, b.center().y), 16.0),
                || "no 16 px glyph 10 px inside the button".into(),
            );
        }
    }
}

// ------------------------------------------------------------------------------------------------------ S-HIST-01

/// Covers: [F-HIST-01][S-HIST-01] the window draws no heading of its own (the count is in the native window title), the toolbar
/// starts the window at y 0, and its search box and five labelled buttons sit where the Electron picture has them.
#[test]
fn history_toolbar_matches_the_electron_picture() {
    let h = open(false, Mode::Dark);
    let mut d = Diff::default();
    // No painted heading: the toolbar's top is the window's top
    d.holds("heading", text_starting(&h, "History (").is_none(), || {
        "the window paints a `History (N items)` heading; the count belongs to the native window title".into()
    });
    check_toolbar(&mut d, &h, 1300.0, &TOOLS);
    d.finish("History toolbar");
}

/// Covers: [F-HIST-01][S-HIST-01] the column header is 34 px of panel colour with its 1 px line under it, the three titles are
/// small uppercase text at x 64, 336 and 580, and the rows are 33 px high from y 82 with the date, name and URL at the same x.
#[test]
fn history_list_header_and_rows_match_the_electron_picture() {
    let mut h = open(false, Mode::Dark);
    let mut d = Diff::default();
    // The header band: panel colour, 34 px, from y 47, as wide as the list (1000 px); its border line at y 81
    d.bounds(
        "column header band",
        filled(&h, PANEL, Vec2::new(1000.0, 34.0), Pos2::new(0.0, 47.0)),
        [0.0, 47.0, 1000.0, 34.0],
    );
    d.holds(
        "column header border",
        line(&h, BORDER, true, 1000.0, Pos2::new(0.0, 81.0)).is_some(),
        || "no 1 px line 1000 long at y 81".into(),
    );
    // The titles: uppercase, their left edges at 64, 336 and 580, centred in the header (y 64)
    for (title, x) in [("DATE", 64.0), ("FILE NAME", 336.0), ("URL", 580.0)] {
        d.place(
            &format!("header title {title}"),
            text(&h, title),
            &[(Part::Left, x), (Part::MidY, 64.0)],
        );
    }
    // Rows: 33 px apart from y 82; the first row (newest) is the favourite picture
    for i in 0..3usize {
        d.place(
            &format!("row {i}"),
            node(&h, &format!("s-hist-row-{i}")),
            &[
                (Part::Left, 0.0),
                (Part::Top, 82.0 + 33.0 * i as f32),
                (Part::Height, 33.0),
            ],
        );
    }
    // Row 0: the type icon (16 px at x 12) and the cells; row 1 is the link, with its URL in the third column
    d.holds(
        "type icon of row 0",
        icon_at(&h, Pos2::new(20.0, 98.0), 16.0),
        || "no 16 px icon centred at (20, 98)".into(),
    );
    d.place(
        "date of row 0",
        text_starting(&h, "2024-01-10 12:00"),
        &[(Part::Left, 64.0), (Part::MidY, 98.0)],
    );
    d.place(
        "name of row 0",
        text(&h, "Favourite.png"),
        &[(Part::Left, 336.0), (Part::MidY, 98.0)],
    );
    d.place(
        "URL of row 1",
        text(&h, "https://example.com/page"),
        &[(Part::Left, 580.0), (Part::MidY, 131.0)],
    );
    // A click selects the row: the row is filled with the accent's subtle tint over its whole width
    click(&mut h, "s-hist-row-4");
    let accent = h.state().theme.accent.subtle;
    let selected = rects(&h)
        .into_iter()
        .find(|r| r.fill == accent && r.rect.height() >= 32.0);
    d.place(
        "selected row fill",
        selected.map(|r| r.rect),
        &[
            (Part::Left, 0.0),
            (Part::Top, 82.0 + 33.0 * 4.0),
            (Part::Width, 1000.0),
        ],
    );
    d.finish("History list");
}

/// Covers: [F-HIST-01][S-HIST-01] the side column is 300 px wide with a 1 px line on its left, 16 px of padding and a bordered
/// card of 267 x 621 px at (1017, 63) holding the centred icon and "Select an item to preview"; the same in the light theme.
#[test]
fn history_preview_column_matches_the_electron_picture() {
    let mut d = Diff::default();
    // Both themes of the one layout
    for (mode, panel, inset) in [
        (Mode::Dark, PANEL, INSET),
        (Mode::Light, PANEL_LIGHT, INSET_LIGHT),
    ] {
        let h = open(false, mode);
        let theme = format!("{mode:?}");
        // The column: panel-coloured, from the line at x 1000 to the window's right edge, below the toolbar
        d.holds(
            &format!("{theme}: side column"),
            filled(&h, panel, Vec2::new(299.0, 653.0), Pos2::new(1001.0, 47.0)).is_some(),
            || "no 299 x 653 panel-coloured rectangle at (1001, 47)".into(),
        );
        d.holds(
            &format!("{theme}: side column line"),
            rects(&h).iter().any(|r| {
                // A 1 px wide, 653 px high line at x 1000
                r.rect.width() <= 1.5
                    && (r.rect.height() - 653.0).abs() <= TOL
                    && (r.rect.left() - 1000.0).abs() <= 2.0
            }),
            || "no 1 px line 653 high at x 1000".into(),
        );
        // The card: inset fill and a 1 px border, 16 px inside the column on every side
        let card = rects(&h)
            .into_iter()
            .find(|r| r.fill == inset && r.stroke.width > 0.0 && r.rect.width() > 200.0)
            .map(|r| r.rect);
        d.bounds(
            &format!("{theme}: preview card"),
            card,
            [1017.0, 63.0, 267.0, 621.0],
        );
        // Its content: the 36 px icon centred at (1150, 360) and the text centred at (1150, 395)
        d.holds(
            &format!("{theme}: preview icon"),
            icon_at(&h, Pos2::new(1150.0, 360.0), 36.0),
            || "no 36 px icon centred at (1150, 360)".into(),
        );
        d.place(
            &format!("{theme}: preview text"),
            text(&h, "Select an item to preview"),
            &[(Part::MidX, 1150.0), (Part::MidY, 395.0)],
        );
    }
    d.finish("History preview column");
}

/// Covers: [F-HIST-01][S-HIST-01] with no rows the list region (x 0 to 1000) holds the empty block, centred on x 500 and starting 32 px
/// under the toolbar's line (`.empty` padding), while the preview column keeps its place.
#[test]
fn history_empty_state_sits_in_the_list_region() {
    let h = open_with(false, Mode::Dark, &[]);
    let mut d = Diff::default();
    // The 36 px icon: centred in the list region, 32 px of padding under the toolbar (y 47 + 32 = 79 to 115)
    d.holds("empty icon", icon_at(&h, Pos2::new(500.0, 97.0), 36.0), || {
        "no 36 px icon centred at (500, 97)".into()
    });
    d.place("empty text", text(&h, "No history items"), &[(Part::MidX, 500.0)]);
    // The preview card is where it is with rows
    let card = rects(&h)
        .into_iter()
        .find(|r| r.fill == INSET && r.stroke.width > 0.0 && r.rect.width() > 200.0)
        .map(|r| r.rect);
    d.bounds("preview card", card, [1017.0, 63.0, 267.0, 621.0]);
    d.finish("History empty state");
}

/// Covers: [F-HIST-04][S-HIST-01] the advanced filters live in the side column, above a preview that keeps 150 px: the heading at
/// x 1017 with the reset button at its right end, fields 267 px wide, the preview card under them.
#[test]
fn history_advanced_panel_sits_in_the_side_column() {
    let mut h = open(false, Mode::Dark);
    click(&mut h, "s-hist-tool-advanced");
    let mut d = Diff::default();
    // The heading row is 28 px high from y 63 (`.h.between` with a 28 px ghost icon button), the heading centred in it
    d.place(
        "heading",
        text(&h, "Advanced filters"),
        &[(Part::Left, 1017.0), (Part::MidY, 77.0)],
    );
    // The reset button: 28 px, at the right end of the heading row (right edge 1283)
    d.place(
        "reset button",
        node(&h, "s-hist-adv-reset"),
        &[
            (Part::Top, 63.0),
            (Part::Right, 1283.0),
            (Part::Height, 28.0),
            (Part::Width, 28.0),
        ],
    );
    // The file name field is as wide as the column's content (267 px), 12 px of gap under its label and the heading row
    d.place(
        "file name field",
        field_frame(&h, "s-hist-adv-name"),
        &[(Part::Left, 1017.0), (Part::Width, 267.0)],
    );
    d.place(
        "URL field",
        field_frame(&h, "s-hist-adv-url"),
        &[(Part::Left, 1017.0), (Part::Width, 267.0)],
    );
    // The preview card keeps 150 px and sits at the bottom of the column (the column's bottom padding is 16)
    let card = rects(&h)
        .into_iter()
        .find(|r| r.fill == INSET && r.stroke.width > 0.0 && r.rect.width() > 200.0)
        .map(|r| r.rect);
    d.place(
        "preview card",
        card,
        &[(Part::Left, 1017.0), (Part::Width, 267.0), (Part::Height, 150.0)],
    );
    d.finish("History advanced panel");
}

// ------------------------------------------------------------------------------------------------------ S-HIST-02

/// The ids of the toolbar buttons of the image history window and the widths of the Electron picture (97, 74, 82, 92 px).
const IMAGE_TOOLS: [(&str, f32); 4] = [
    ("s-hist-tool-favorites", 97.0),
    ("s-hist-tool-stats", 74.0),
    ("s-hist-tool-import", 82.0),
    ("s-hist-tool-settings", 92.0),
];

/// Covers: [F-HIST-02][S-HIST-02] the image history has the same toolbar without Advanced, and no heading of its own.
#[test]
fn image_history_toolbar_matches_the_electron_picture() {
    // The window over the seeded rows, and its differences collected
    let h = open(true, Mode::Dark);
    let mut d = Diff::default();
    // No painted heading, no Advanced button, then the shared toolbar
    d.holds("heading", text_starting(&h, "Image History (").is_none(), || {
        "the window paints an `Image History (N items)` heading".into()
    });
    d.holds(
        "no Advanced button",
        node(&h, "s-hist-tool-advanced").is_none(),
        || "the image history window has an Advanced button".into(),
    );
    check_toolbar(&mut d, &h, 1100.0, &IMAGE_TOOLS);
    d.finish("Image history toolbar");
}

/// Covers: [F-HIST-02][S-HIST-02] the tiles are 250 x 184 px (1 px border, a 32 px header, a 150 px picture), start at (8, 55) with
/// 12 px between them, four to a row in 1100 px; the header text starts 8 px inside the tile.
#[test]
fn image_history_tiles_match_the_electron_picture() {
    let h = open(true, Mode::Dark);
    let mut d = Diff::default();
    // The first row: x 8, 270, 532, 794; the second row 12 px under the first (y 55 + 184 + 12 = 251)
    for i in 0..8usize {
        let (col, line) = ((i % 4) as f32, (i / 4) as f32);
        d.bounds(
            &format!("tile {i}"),
            node(&h, &format!("s-hist-tile-{i}")),
            [8.0 + 262.0 * col, 55.0 + 196.0 * line, 250.0, 184.0],
        );
    }
    // Inside the first tile: header 32 px under the border, then the picture 150 px
    d.bounds(
        "tile 0 header",
        node(&h, "s-hist-tile-0-title"),
        [9.0, 56.0, 248.0, 32.0],
    );
    d.bounds(
        "tile 0 picture",
        node(&h, "s-hist-tile-0-picture"),
        [9.0, 88.0, 248.0, 150.0],
    );
    d.place(
        "tile 0 name",
        text(&h, "Favourite.png"),
        &[(Part::Left, 17.0), (Part::MidY, 72.0)],
    );
    // A tile is a card: card fill, border, picture on the inset colour
    d.holds(
        "tile frame",
        rects(&h).iter().any(|r| {
            // A 250 x 184 rectangle with a card fill and a border at (8, 55)
            r.fill == CARD
                && r.stroke.width > 0.0
                && (r.rect.size() - Vec2::new(250.0, 184.0)).abs().max_elem() <= TOL
        }),
        || "no card-coloured 250 x 184 frame with a border".into(),
    );
    d.finish("Image history tiles");
}

/// Covers: [F-HIST-02][S-HIST-02] the favourite tile has the star pill (32 x 22, 6 px under the picture's top and 6 px from its right
/// edge), the video tile the 32 px play circle in the middle of its picture, a picture that is gone the image-off placeholder.
#[test]
fn image_history_badges_match_the_electron_picture() {
    let h = open(true, Mode::Dark);
    let mut d = Diff::default();
    // The star on tile 0: right edge 6 px inside the picture's right edge (257 - 6 = 251), top 6 px under its top (88 + 6 = 94)
    d.place(
        "star badge",
        node(&h, "s-hist-tile-0-star"),
        &[
            (Part::Right, 251.0),
            (Part::Top, 94.0),
            (Part::Width, 32.0),
            (Part::Height, 22.0),
        ],
    );
    // The play circle on tile 1 (the video): 32 px, in the middle of its picture (x 271 to 519, y 88 to 238)
    d.place(
        "play badge",
        node(&h, "s-hist-tile-1-play"),
        &[
            (Part::MidX, 395.0),
            (Part::MidY, 163.0),
            (Part::Width, 32.0),
            (Part::Height, 32.0),
        ],
    );
    // Rows whose file is gone show the placeholder, 36 px, in the middle of the picture
    d.place(
        "missing placeholder",
        node(&h, "s-hist-tile-2-missing"),
        &[
            (Part::MidX, 395.0 + 262.0),
            (Part::MidY, 163.0),
            (Part::Width, 36.0),
        ],
    );
    d.finish("Image history badges");
}

/// Covers: [F-HIST-02][S-HIST-02] with no rows the grid holds the empty block centred on the window's width (x 550), 32 px under the
/// toolbar's line, and there is no side column.
#[test]
fn image_history_empty_state_is_centred_in_the_window() {
    // No rows at all, the window drawn full width
    let h = open_with(true, Mode::Dark, &[]);
    let mut d = Diff::default();
    // The block is centred on the window's middle, and nothing is drawn for a preview
    d.holds("empty icon", icon_at(&h, Pos2::new(550.0, 97.0), 36.0), || {
        "no 36 px icon centred at (550, 97)".into()
    });
    d.place(
        "empty text",
        text(&h, "No image history items"),
        &[(Part::MidX, 550.0)],
    );
    d.holds(
        "no preview column",
        text(&h, "Select an item to preview").is_none(),
        || "the image history window draws a preview column".into(),
    );
    d.finish("Image history empty state");
}

// ------------------------------------------------------------------------------------------------------ the overlays

/// The card of an overlay: the rectangle with the strong border colour that is wider than 300 px.
fn card(h: &Harness<'static, Rig>) -> Option<Rect> {
    rects(h)
        .into_iter()
        .find(|r| r.stroke.color == BORDER_STRONG && r.rect.width() > 300.0)
        .map(|r| r.rect)
}

/// The first control of an overlay's body: its id, whether it is a text field (measured by its frame) and how many px of label or
/// message the design puts above it.
struct First {
    id: &'static str,
    framed: bool,
    before: f32,
}

/// What an overlay card has to look like (`.overlay-card`): `width` wide and centred in the window; a 44 px tile 20 px from its
/// left and 18 px from its top; a title 14 px after the tile; a body whose first control is 20 px from the left; a 59 px footer bar
/// in the panel colour along the bottom whose buttons are 34 px high and end 20 px from the right; every number is from the card's
/// outer edge plus its 1 px border.
fn check_card(
    d: &mut Diff,
    h: &Harness<'static, Rig>,
    name: &str,
    window: Vec2,
    width: f32,
    title: &str,
    first: First,
) {
    // The card is `width` wide and centred in the window
    let rect = card(h);
    d.place(
        &format!("{name} card"),
        rect,
        &[
            (Part::Width, width),
            (Part::MidX, window.x / 2.0),
            (Part::MidY, window.y / 2.0),
        ],
    );
    // Without a card there is nothing to measure inside it
    let Some(rect) = rect else {
        // The missing card was reported above
        return;
    };
    // The icon tile: 44 x 44 at 20 px from the left and 18 px from the top, inside the 1 px border
    let tile = rects(h).into_iter().find(|r| {
        // A rounded 44 px square near the card's top left corner
        r.corner_radius.nw > 0
            && (r.rect.size() - Vec2::splat(44.0)).abs().max_elem() <= TOL
            && (r.rect.min - (rect.min + Vec2::new(21.0, 19.0))).abs().max_elem() <= TOL
    });
    d.holds(&format!("{name} head tile"), tile.is_some(), || {
        "no 44 x 44 tile 20 px from the left and 18 px from the top".into()
    });
    // The title: 14 px after the tile (21 + 44 + 14 = 79 from the card's left)
    d.place(
        &format!("{name} title"),
        text(h, title),
        &[
            (Part::Left, rect.left() + 79.0),
            (Part::MidY, rect.top() + 19.0 + 22.0),
        ],
    );
    // The body starts under the head (1 + 18 + 44 + 6 = 69) plus 12 px of padding; the first control sits after what the design puts
    // in front of it (a label and its 6 px gap, or a message line and the body's 14 px gap)
    let control = if first.framed {
        field_frame(h, first.id)
    } else {
        node(h, first.id)
    };
    d.place(
        &format!("{name} first control"),
        control,
        &[
            (Part::Left, rect.left() + 21.0),
            (Part::Top, rect.top() + 81.0 + first.before),
        ],
    );
    // The footer bar: panel colour, 59 px high, as wide as the inside of the card, along its bottom edge
    let bar = rects(h).into_iter().find(|r| {
        r.fill == PANEL
            && (r.rect.height() - 59.0).abs() <= TOL
            && (r.rect.width() - (width - 2.0)).abs() <= TOL
    });
    d.place(
        &format!("{name} footer bar"),
        bar.map(|r| r.rect),
        &[
            (Part::Bottom, rect.bottom() - 1.0),
            (Part::Left, rect.left() + 1.0),
        ],
    );
}

/// Covers: [F-HIST-01][S-HIST-01] the statistics overlay is the design's `.overlay-card`: 520 px wide, centred, with the 44 px tile
/// head, the body padding and the 59 px footer bar holding Close at the right end.
#[test]
fn statistics_overlay_follows_the_design_card() {
    let mut h = open(false, Mode::Dark);
    click(&mut h, "s-hist-tool-stats");
    let mut d = Diff::default();
    check_card(
        &mut d,
        &h,
        "statistics",
        Vec2::new(1300.0, 700.0),
        520.0,
        "History statistics",
        First {
            id: "s-hist-stats-text",
            framed: false,
            before: 0.0,
        },
    );
    let rect = card(&h);
    // Close is a 34 px button 20 px from the right edge, 12 px under the footer's line (1 + 12 above the bottom - 34)
    d.place(
        "Close button",
        node(&h, "s-hist-stats-close"),
        &[
            (Part::Right, rect.map_or(f32::NAN, |r| r.right() - 21.0)),
            (Part::Bottom, rect.map_or(f32::NAN, |r| r.bottom() - 13.0)),
            (Part::Height, 34.0),
        ],
    );
    d.finish("Statistics overlay");
}

/// Covers: [F-HIST-08][S-HIST-01] the import overlay is the design's card: 520 px, Cancel and Import (34 px, the right one 20 px from the
/// edge, 8 px apart) in the footer bar, the folder field in the body 20 px from the left.
#[test]
fn import_overlay_follows_the_design_card() {
    let mut h = open(false, Mode::Dark);
    // The overlay opens from the toolbar
    click(&mut h, "s-hist-tool-import");
    let mut d = Diff::default();
    // The card, then the footer buttons measured from its edges
    check_card(
        &mut d,
        &h,
        "import",
        Vec2::new(1300.0, 700.0),
        520.0,
        "Import folder",
        First {
            id: "s-hist-import-folder",
            framed: true,
            before: 24.0,
        },
    );
    let rect = card(&h);
    let right = rect.map_or(f32::NAN, |r| r.right() - 21.0);
    let bottom = rect.map_or(f32::NAN, |r| r.bottom() - 13.0);
    d.place(
        "Import button",
        node(&h, "s-hist-import-run"),
        &[(Part::Right, right), (Part::Bottom, bottom), (Part::Height, 34.0)],
    );
    let gap = node(&h, "s-hist-import-run")
        .zip(node(&h, "s-hist-import-cancel"))
        .map(|(run, cancel)| run.left() - cancel.right());
    d.holds(
        "gap between Cancel and Import",
        gap.is_some_and(|g| (g - 8.0).abs() <= 2.0),
        || format!("{gap:?}, design 8"),
    );
    d.finish("Import overlay");
}

/// Covers: [F-HIST-10][S-HIST-01] the settings overlay is the design's card: 460 px, Done in the footer bar, the first switch in the body
/// 20 px from the left.
#[test]
fn settings_overlay_follows_the_design_card() {
    let mut h = open(false, Mode::Dark);
    // The overlay opens from the toolbar
    click(&mut h, "s-hist-tool-settings");
    let mut d = Diff::default();
    // The card, then Done measured from its edges
    check_card(
        &mut d,
        &h,
        "settings",
        Vec2::new(1300.0, 700.0),
        460.0,
        "History settings",
        First {
            id: "s-hist-settings-remember",
            framed: false,
            before: 0.0,
        },
    );
    let rect = card(&h);
    d.place(
        "Done button",
        node(&h, "s-hist-settings-done"),
        &[
            (Part::Right, rect.map_or(f32::NAN, |r| r.right() - 21.0)),
            (Part::Bottom, rect.map_or(f32::NAN, |r| r.bottom() - 13.0)),
            (Part::Height, 34.0),
        ],
    );
    d.finish("Settings overlay");
}

/// Covers: [F-HIST-06][S-HIST-01] the Edit tag prompt is the design's card: 460 px, no close button, the 44 px tile head, the message and
/// the input in the body, Cancel and Save in the footer bar.
#[test]
fn edit_tag_prompt_follows_the_design_card() {
    let mut h = open(false, Mode::Dark);
    // The prompt opens from the item menu of the first row
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-edittag");
    let mut d = Diff::default();
    // The card, then Save measured from its edges
    check_card(
        &mut d,
        &h,
        "edit tag",
        Vec2::new(1300.0, 700.0),
        460.0,
        "Edit tag",
        First {
            id: "s-hist-prompt-tag-input",
            framed: true,
            before: 32.0,
        },
    );
    let rect = card(&h);
    d.place(
        "Save button",
        node(&h, "s-hist-prompt-tag-ok"),
        &[
            (Part::Right, rect.map_or(f32::NAN, |r| r.right() - 21.0)),
            (Part::Bottom, rect.map_or(f32::NAN, |r| r.bottom() - 13.0)),
            (Part::Height, 34.0),
        ],
    );
    d.finish("Edit tag prompt");
}

/// Covers: [F-HIST-07][S-HIST-01] the delete confirmation is the design's card: 460 px with the warning tile, the message in the body and
/// Cancel and Delete in the footer bar; Delete is the right-most button.
#[test]
fn delete_prompt_follows_the_design_card() {
    let mut h = open(false, Mode::Dark);
    // The confirmation opens from the item menu of the first row
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-delete");
    let mut d = Diff::default();
    // The card is 460 wide and centred; the buttons are measured from its edges
    let rect = card(&h);
    d.place(
        "delete card",
        rect,
        &[(Part::Width, 460.0), (Part::MidX, 650.0), (Part::MidY, 350.0)],
    );
    let right = rect.map_or(f32::NAN, |r| r.right() - 21.0);
    let bottom = rect.map_or(f32::NAN, |r| r.bottom() - 13.0);
    d.place(
        "Delete button",
        node(&h, "s-hist-prompt-delete-ok"),
        &[(Part::Right, right), (Part::Bottom, bottom), (Part::Height, 34.0)],
    );
    let gap = node(&h, "s-hist-prompt-delete-ok")
        .zip(node(&h, "s-hist-prompt-delete-cancel"))
        .map(|(ok, cancel)| ok.left() - cancel.right());
    d.holds(
        "gap between Cancel and Delete",
        gap.is_some_and(|g| (g - 8.0).abs() <= 2.0),
        || format!("{gap:?}, design 8"),
    );
    d.finish("Delete prompt");
}

/// Covers: [F-HIST-09][S-HIST-01] the edit-item overlay is the design's card: 560 px, two columns of labelled fields (the first
/// field 20 px from the left under its label) and Cancel and Save in the footer bar.
#[test]
fn edit_item_overlay_follows_the_design_card() {
    let mut h = open(false, Mode::Dark);
    // The overlay opens from the item menu of the first row
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-edititem");
    let mut d = Diff::default();
    // The card, then the second column of the first pair and the footer buttons
    check_card(
        &mut d,
        &h,
        "edit item",
        Vec2::new(1300.0, 700.0),
        560.0,
        "Edit history item",
        First {
            id: "s-hist-edit-filename",
            framed: true,
            before: 24.0,
        },
    );
    let rect = card(&h);
    // The body is 560 - 2 (borders) - 40 (padding) = 518 px wide, so each of the two columns is (518 - 8) / 2 = 255 px; the second field
    // starts after the first and the 8 px gap: 21 + 255 + 8 from the card's left
    d.place(
        "file path field",
        field_frame(&h, "s-hist-edit-filepath"),
        &[
            (
                Part::Left,
                rect.map_or(f32::NAN, |r| r.left() + 21.0 + 255.0 + 8.0),
            ),
            (Part::Width, 255.0),
        ],
    );
    d.place(
        "Save button",
        node(&h, "s-hist-edit-save"),
        &[
            (Part::Right, rect.map_or(f32::NAN, |r| r.right() - 21.0)),
            (Part::Bottom, rect.map_or(f32::NAN, |r| r.bottom() - 13.0)),
            (Part::Height, 34.0),
        ],
    );
    d.finish("Edit item overlay");
}

/// Covers: [F-HIST-10][S-HIST-02] the image history settings overlay is the design's 520 px card with its title, the first field
/// under its label 20 px from the left, and Done in the footer bar.
#[test]
fn image_history_settings_overlay_follows_the_design_card() {
    // The image window's settings open from its toolbar, in the 1100 x 720 window
    let mut h = open(true, Mode::Dark);
    click(&mut h, "s-hist-tool-settings");
    let mut d = Diff::default();
    check_card(
        &mut d,
        &h,
        "image settings",
        Vec2::new(1100.0, 720.0),
        520.0,
        "Image history settings",
        First {
            id: "s-hist-settings-width",
            framed: true,
            before: 24.0,
        },
    );
    let rect = card(&h);
    d.place(
        "Done button",
        node(&h, "s-hist-settings-done"),
        &[
            (Part::Right, rect.map_or(f32::NAN, |r| r.right() - 21.0)),
            (Part::Bottom, rect.map_or(f32::NAN, |r| r.bottom() - 13.0)),
            (Part::Height, 34.0),
        ],
    );
    d.finish("Image history settings overlay");
}

/// Covers: [F-HIST-06][S-HIST-01] the rename prompt is the same 460 px card as the tag prompt, with the Rename button at the right end.
#[test]
fn rename_prompt_follows_the_design_card() {
    let mut h = open(false, Mode::Dark);
    // The prompt opens from the item menu of the first row
    secondary_click(&mut h, "s-hist-row-0");
    click(&mut h, "s-hist-act-rename");
    let mut d = Diff::default();
    check_card(
        &mut d,
        &h,
        "rename",
        Vec2::new(1300.0, 700.0),
        460.0,
        "Rename file",
        First {
            id: "s-hist-prompt-rename-input",
            framed: true,
            before: 32.0,
        },
    );
    let rect = card(&h);
    d.place(
        "Rename button",
        node(&h, "s-hist-prompt-rename-ok"),
        &[
            (Part::Right, rect.map_or(f32::NAN, |r| r.right() - 21.0)),
            (Part::Bottom, rect.map_or(f32::NAN, |r| r.bottom() - 13.0)),
            (Part::Height, 34.0),
        ],
    );
    d.finish("Rename prompt");
}

/// Covers: [F-HIST-01] the icon column's glyph follows the stored type (Image, Text, URL, anything else is a file), and the window title
/// is the app name and the heading.
#[test]
fn row_kind_and_window_title_follow_the_original() {
    use sx_feature_history::model::RowDto;
    use sx_feature_history::ui::logic::{RowKind, row_kind, window_title};
    // One row per stored type, and an unknown one
    for (stored, want) in [
        ("Image", RowKind::Picture),
        ("Text", RowKind::Text),
        ("URL", RowKind::Link),
        ("File", RowKind::File),
        ("", RowKind::File),
        ("Custom", RowKind::File),
    ] {
        // The stored item becomes the row the window draws
        let dto = RowDto {
            id: 1,
            item: (&row("a", "/a", stored, "", 1)).into(),
        };
        assert_eq!(row_kind(&dto), want, "stored type {stored:?}");
    }
    // The OS title joins the app name and the heading with " - "
    assert_eq!(
        window_title("ShareX", "History (12 items)"),
        "ShareX - History (12 items)"
    );
}

/// Covers: [S-HIST-01] owner review 2026-12-28 #14: the grey shapes of a list that loads stay inside its area, rows for the list and tiles
/// for the image window; an area too small for one has none
#[test]
fn the_loading_shapes_fit_the_area() {
    let area = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 400.0));
    // (image window, shapes: 10 rows of 28 + 12; 4 x 2 tiles of 192 x 152)
    for (image, count) in [(false, 10), (true, 8)] {
        let shapes = sx_feature_history::ui::render::get_loading_shapes(area, image);
        assert_eq!(shapes.len(), count, "image: {image}");
        assert!(
            shapes.iter().all(|shape| area.contains_rect(*shape)),
            "{shapes:?}"
        );
    }
    let small = egui::Rect::from_min_size(area.min, egui::vec2(40.0, 10.0));
    assert!(sx_feature_history::ui::render::get_loading_shapes(small, true).is_empty());
}
