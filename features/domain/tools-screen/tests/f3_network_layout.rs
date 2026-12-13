//! F3: the network monitor (S-TOOL-28) has the layout of the Electron window (owner rule: the Electron window size, the same
//! regions and controls in the same place and order, within 4 px).
//!
//! Spec: the `$TS` component `packages/ui-dom/src/tools/network-monitor/network-monitor-window.tsx` (`NetworkMonitorWindow`, lines
//! 49-90) with the kit CSS of `docs/design/v2/sharex-design.html`: a `.toolbar` (padding 6 / 10 px, gap 4 px, the toolbar
//! colour, a 1 px bottom border: html:442) with the status, the Target and Check-every selects (each a labelled field) and the
//! Pause button at the right end, then a `.p16.v.g12` body with the four `.stat` tiles (`.grid.cols4`, gap 8 px, html:538), the
//! "Latency history" `.card` (html:387) with the Range select row and a 220 px chart (`.tool-chart`, styles.ts:283), and the
//! "Connection events" card with the three small buttons and the events table.
//!
//! The numbers are read from the Electron picture `target/parity/electron/s-tool-28.dark.png` (1080 x 760) with a pixel scan and
//! agree with that CSS: toolbar 71 px (70 + the border), selects (122, 30) 260 x 34 and (386, 30) 110 x 34, Pause (993, 21) 28 px
//! high ending at x 1070, tiles (16 / 280 / 544 / 808, 87) 256 x 70, history card (16, 169) 1048 x 334, range select (279, 220)
//! 170 x 34, chart (33, 266) 1014 x 220, events card (16, 515) 1048 x 154, small buttons (33, 566) 28 px high. They are written out
//! by hand, never read from the code under test.
//!
//! How it is measured: the window is drawn through its own `show_network` on a root area that starts at (0, 0) and is as big as
//! the window (the size the shell opens the kind with), so the numbers are window coordinates. Controls are read from their
//! AccessKit nodes (the stable ids), everything else from the shapes of the frame. Every difference is collected, so a red run
//! lists all of them.
//!
//! Covers: [F3][S-TOOL-28]
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::epaint::{RectShape, TextShape};
use egui::{Color32, Pos2, Rect, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_tools_screen::TOOLS_SCREEN_EN;
use sx_feature_tools_screen::system::network::MonitorView;
use sx_feature_tools_screen::ui::network_render::{Draw, show_network};
use sx_feature_tools_screen::ui::widgets::Look;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_shell::kinds::ViewportKind;
use sx_tools_data::network_monitor::{MonitorEvent, MonitorSample, MonitorStatus, MonitorSummary};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// How far a position or a size may be from the Electron one, in px.
const TOL: f32 = 4.0;
/// `--sx-color-bg-toolbar`, dark theme (html:112): the toolbar.
const TOOLBAR: Color32 = Color32::from_rgb(0x16, 0x17, 0x1A);
/// `--sx-color-bg-card`, dark theme (html:111): a card and a stat tile.
const CARD: Color32 = Color32::from_rgb(0x1F, 0x20, 0x25);
/// `--sx-color-bg-inset`, dark theme (html:114): the chart.
const INSET: Color32 = Color32::from_rgb(0x10, 0x11, 0x14);

// ------------------------------------------------------------------------------------------------------ the rig

/// The view, the translator and the shapes of the last frame.
struct Rig {
    view: MonitorView,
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

/// The English texts of the features the window reads.
fn catalogs() -> I18n {
    let mut i18n = I18n::new();
    // The kernel catalog and the one of the tools
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-screen", TOOLS_SCREEN_EN).unwrap();
    i18n
}

/// The monitor as the Electron picture shows it: running, connected, the default target and range, one Connected event.
fn connected() -> MonitorView {
    MonitorView {
        monitoring: true,
        status: "connected",
        target_id: "auto".into(),
        interval_id: "2".into(),
        range_id: "5m".into(),
        summary: MonitorSummary {
            current_text: "28.75 ms".into(),
            average_text: "28.75 ms".into(),
            availability_text: "100%".into(),
        },
        disconnects: 0,
        // 2026-01-02 03:04:00 UTC
        events: vec![MonitorEvent {
            time: 1_767_323_040_000,
            status: MonitorStatus::Connected,
        }],
        chart: vec![MonitorSample {
            time: 1_767_323_040_000,
            ok: true,
            latency_ms: Some(28.0),
        }],
        offset_minutes: 0,
    }
}

/// The network monitor window, at the size the shell opens it with, drawn twice so icons are loaded.
fn open(view: MonitorView) -> Harness<'static, Rig> {
    let (w, h) = ViewportKind::NetworkMonitor.default_size();
    let rig = Rig {
        view,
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
                    look: Look {
                        theme: &rig.theme,
                        i18n: &rig.i18n,
                    },
                    view: &rig.view,
                };
                drop(show_network(&mut window, &draw));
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

/// The painted rectangles that `keep` accepts, left to right and top to bottom.
fn rects_where(h: &Harness<'static, Rig>, keep: impl Fn(&RectShape) -> bool) -> Vec<Rect> {
    let mut found: Vec<Rect> = rects(h).into_iter().filter(|r| keep(r)).map(|r| r.rect).collect();
    // Top to bottom, then left to right
    found.sort_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
    // A rectangle painted twice (a fill and then its frame) counts once
    found.dedup_by(|a, b| (a.min - b.min).abs().max_elem() < 1.0 && (a.max - b.max).abs().max_elem() < 1.0);
    found
}

/// A textured rectangle (an icon) that is `size` big (within 4 px) with its left edge near `left` and its middle near `middle_y`.
fn icon_at(h: &Harness<'static, Rig>, size: f32, left: f32, middle_y: f32) -> Option<Rect> {
    rects_where(h, |r| {
        // A textured rectangle of the icon's size at the asked place
        r.brush.is_some()
            && (r.rect.size() - Vec2::splat(size)).abs().max_elem() <= TOL
            && (r.rect.left() - left).abs() <= TOL
            && (r.rect.center().y - middle_y).abs() <= TOL
    })
    .first()
    .copied()
}

/// One measure of a rectangle.
#[derive(Clone, Copy)]
enum Part {
    Left,
    Top,
    Right,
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

    /// A number (a gap) is within 4 px of `want`; `None` is a difference.
    fn near(&mut self, what: &str, got: Option<f32>, want: f32) {
        // Not there: say so; there: compare (a NaN is a difference, since a comparison with it is false)
        match got {
            None => self.0.push(format!("{what}: not found")),
            Some(value) if (value - want).abs() <= TOL => {}
            Some(value) => self.0.push(format!("{what}: {value:.1}, Electron {want}")),
        }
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

// ------------------------------------------------------------------------------------------------------ control

/// Covers: [F3][S-TOOL-28] Control (green today): the window opens at the Electron size (the picture is 1080 x 760) and its three selects are 34 px high.
/// If this were red the measuring below would be wrong, not the window.
#[test]
fn control_the_window_has_the_electron_size_and_34_px_selects() {
    let mut d = Diff::default();
    d.holds(
        "network monitor window size",
        ViewportKind::NetworkMonitor.default_size() == (1080, 760),
        || {
            format!(
                "{:?}, Electron (1080, 760)",
                ViewportKind::NetworkMonitor.default_size()
            )
        },
    );
    let h = open(connected());
    // The three selects of the window
    for id in ["nm-target", "nm-interval", "nm-range"] {
        d.place(id, node(&h, id), &[(Part::Height, 34.0)]);
    }
    d.finish("control");
}

// ------------------------------------------------------------------------------------------------------ the toolbar

/// Covers: [F3][S-TOOL-28] The toolbar of S-TOOL-28 (network-monitor-window.tsx:50-60, `.toolbar`): a bar in the toolbar colour, 1080 x 71 px (70 + the
/// 1 px border) from (0, 0), and in it, on one line: the status icon (14 px at x 10) and "Connected." (x 30, middle y 35), the
/// "Target" select with its label above it (label x 122, middle y 16; select (122, 30) 260 x 34), the "Check every" select
/// (label x 386; select (386, 30) 110 x 34), and the Pause button at the right end (right edge x 1070, top y 21, 28 px high).
///
/// Today the status, both selects (220 px wide, no label painted) and the button are stacked in one column from (0, 0), and
/// there is no bar.
#[test]
fn the_toolbar_has_the_status_two_labelled_selects_and_pause_at_the_right() {
    let h = open(connected());
    let mut d = Diff::default();
    // The bar
    let bar = rects_where(&h, |r| {
        r.fill == TOOLBAR && (r.rect.width() - 1080.0).abs() <= TOL
    })
    .first()
    .copied();
    d.bounds("toolbar bar", bar, [0.0, 0.0, 1080.0, 71.0]);
    // The status: the 14 px icon at the left padding, then the text
    d.holds("status icon", icon_at(&h, 14.0, 10.0, 35.0).is_some(), || {
        "no 14 px icon at x 10 in the toolbar".into()
    });
    d.place(
        "status text",
        node(&h, "nm-status"),
        &[(Part::Left, 30.0), (Part::MidY, 35.0)],
    );
    // The two selects and their labels (a label above the select, 6 px gap)
    let strip = Rect::from_min_max(Pos2::ZERO, Pos2::new(1080.0, 71.0));
    d.place(
        "label \"Target\"",
        text_in(&h, "Target", strip),
        &[(Part::Left, 122.0), (Part::MidY, 16.0)],
    );
    d.bounds("target select", node(&h, "nm-target"), [122.0, 30.0, 260.0, 34.0]);
    d.place(
        "label \"Check every\"",
        text_in(&h, "Check every", strip),
        &[(Part::Left, 386.0), (Part::MidY, 16.0)],
    );
    d.bounds(
        "interval select",
        node(&h, "nm-interval"),
        [386.0, 30.0, 110.0, 34.0],
    );
    // The button: small, at the right end of the toolbar (1080 - 10 padding)
    d.place(
        "pause button",
        node(&h, "nm-pause"),
        &[(Part::Right, 1070.0), (Part::Top, 21.0), (Part::Height, 28.0)],
    );
    d.finish("S-TOOL-28 toolbar");
}

// ------------------------------------------------------------------------------------------------------ the tiles

/// Covers: [F3][S-TOOL-28] The four tiles of S-TOOL-28 (network-monitor-window.tsx:62-67, `.grid.cols4` of `.stat`): four 256 x 70 cards in ONE row at
/// y 87, 8 px apart (x 16, 280, 544, 808), each with the caption (12 px, 17 px from the tile's left edge, middle y 111) and under
/// it the value in a 24 px font (left edge the same, middle y 133).
///
/// Today the captions and values are 8 plain texts in one column at x 0, 26 px apart, in 18 px high rows.
#[test]
fn the_four_tiles_are_in_one_row_with_the_caption_over_a_large_value() {
    let h = open(connected());
    let mut d = Diff::default();
    // The tile frames: card-coloured, bordered, about 256 px wide, in the order of the row
    let tiles = rects_where(&h, |r| {
        r.fill == CARD && r.stroke.width > 0.0 && (r.rect.width() - 256.0).abs() <= TOL
    });
    d.holds("tile frames", tiles.len() == 4, || {
        format!("{} frames 256 px wide, Electron 4", tiles.len())
    });
    // Each tile: its place, then its caption and value
    let captions = [
        "nm-current-caption",
        "nm-average-caption",
        "nm-availability-caption",
        "nm-disconnects-caption",
    ];
    let values = ["nm-current", "nm-average", "nm-availability", "nm-disconnects"];
    // One check per tile, from the left
    for (i, left) in [16.0, 280.0, 544.0, 808.0].into_iter().enumerate() {
        d.bounds(
            &format!("tile {i}"),
            tiles.get(i).copied(),
            [left, 87.0, 256.0, 70.0],
        );
        // The caption and the value start 17 px inside the tile (1 px border, 16 px padding)
        d.place(
            &format!("tile {i} caption"),
            node(&h, captions[i]),
            &[(Part::Left, left + 17.0), (Part::MidY, 111.0)],
        );
        let value = node(&h, values[i]);
        d.place(
            &format!("tile {i} value"),
            value,
            &[(Part::Left, left + 17.0), (Part::MidY, 133.0)],
        );
        // The value is set in the 24 px font: its line is taller than the 18 px of the body text
        d.holds(
            &format!("tile {i} value font"),
            value.is_some_and(|v| v.height() >= 24.0),
            || format!("{value:?} is not set in a 24 px font"),
        );
    }
    d.finish("S-TOOL-28 tiles");
}

// ------------------------------------------------------------------------------------------------------ the history card

/// Covers: [F3][S-TOOL-28] The "Latency history" card of S-TOOL-28 (network-monitor-window.tsx:68-78): a card (16, 169) 1048 x 334 with the accent chart
/// icon (16 px, x 33) and the heading "Latency history" (x 57, middle y 196), the row "Range" (label x 33, middle y 237) with
/// the 170 x 34 select at (279, 220), then the chart, 1014 x 220 at (33, 266), with "Max 50 ms" in its top right corner (right
/// edge x 1036, middle y 282).
///
/// Today the heading, the range select (220 px wide), the chart (560 x 160 at x 0) and "Max 50 ms" (under the chart at x 0) are
/// stacked in the one column.
#[test]
fn the_history_card_has_the_range_row_and_a_full_width_chart() {
    let h = open(connected());
    let mut d = Diff::default();
    // The card: the first of the two wide cards
    let cards = rects_where(&h, |r| {
        r.fill == CARD && r.stroke.width > 0.0 && (r.rect.width() - 1048.0).abs() <= TOL
    });
    d.bounds(
        "history card",
        cards.first().copied(),
        [16.0, 169.0, 1048.0, 334.0],
    );
    // The heading: the icon, then the text
    d.holds("heading icon", icon_at(&h, 16.0, 33.0, 196.0).is_some(), || {
        "no 16 px icon at x 33 in the heading row".into()
    });
    let body = Rect::from_min_max(Pos2::ZERO, Pos2::new(1080.0, 760.0));
    d.place(
        "heading \"Latency history\"",
        text_in(&h, "Latency history", body),
        &[(Part::Left, 57.0), (Part::MidY, 196.0)],
    );
    // The range row: the label, then the select
    d.place(
        "label \"Range\"",
        text_in(&h, "Range", body),
        &[(Part::Left, 33.0), (Part::MidY, 237.0)],
    );
    d.bounds("range select", node(&h, "nm-range"), [279.0, 220.0, 170.0, 34.0]);
    // The chart: the widest inset-coloured rectangle, filling the card's content
    let chart = rects_where(&h, |r| r.fill == INSET && r.rect.width() > 500.0)
        .last()
        .copied();
    d.bounds("chart", chart, [33.0, 266.0, 1014.0, 220.0]);
    // The maximum, in the chart's top right corner (10 px from the right edge and 8 px from the top)
    d.place(
        "\"Max 50 ms\"",
        node(&h, "nm-chart-max"),
        &[(Part::Right, 1036.0), (Part::MidY, 282.0)],
    );
    d.finish("S-TOOL-28 history card");
}

// ------------------------------------------------------------------------------------------------------ the events card

/// Covers: [F3][S-TOOL-28] The "Connection events" card of S-TOOL-28 (network-monitor-window.tsx:79-86): a card (16, 515) 1048 x 154 with the list icon
/// (x 33) and the heading "Connection events" (x 57, middle y 542), the three small buttons "Copy all", "Clear log" and
/// "Open log..." in ONE row from x 33 (top y 566, 28 px high, 6 px apart), then the table: the headers "Date" (middle x 366) and
/// "Status" (middle x 872) at middle y 618, and the event row with the date (x 36) and the status word (x 701) side by side at
/// middle y 640.
///
/// Today the heading and the three buttons are in the one column at x 0 (34 px high, 8 px apart) and an event is ONE text
/// ("2026-01-02 03:04:00 Connected.") with no table headers.
#[test]
fn the_events_card_has_a_row_of_small_buttons_and_a_two_column_table() {
    let h = open(connected());
    let mut d = Diff::default();
    // The card: the second of the two wide cards
    let cards = rects_where(&h, |r| {
        r.fill == CARD && r.stroke.width > 0.0 && (r.rect.width() - 1048.0).abs() <= TOL
    });
    d.bounds("events card", cards.get(1).copied(), [16.0, 515.0, 1048.0, 154.0]);
    // The heading: the icon, then the text
    d.holds("heading icon", icon_at(&h, 16.0, 33.0, 542.0).is_some(), || {
        "no 16 px icon at x 33 in the heading row".into()
    });
    let body = Rect::from_min_max(Pos2::ZERO, Pos2::new(1080.0, 760.0));
    d.place(
        "heading \"Connection events\"",
        text_in(&h, "Connection events", body),
        &[(Part::Left, 57.0), (Part::MidY, 542.0)],
    );
    // The buttons: small, one row from x 33, each 6 px after the one before
    let (copy, clear, open_log) = (node(&h, "nm-copy"), node(&h, "nm-clear"), node(&h, "nm-open-log"));
    d.place(
        "copy all button",
        copy,
        &[(Part::Left, 33.0), (Part::Top, 566.0), (Part::Height, 28.0)],
    );
    d.place(
        "clear log button",
        clear,
        &[(Part::Top, 566.0), (Part::Height, 28.0)],
    );
    d.place(
        "open log button",
        open_log,
        &[(Part::Top, 566.0), (Part::Height, 28.0)],
    );
    let gaps = copy.zip(clear).map(|(a, b)| b.left() - a.right());
    d.near("gap copy all to clear log", gaps, 6.0);
    let gaps = clear.zip(open_log).map(|(a, b)| b.left() - a.right());
    d.near("gap clear log to open log", gaps, 6.0);
    // The table: the two headers, then the one event as two texts side by side
    d.place(
        "table header \"Date\"",
        text_in(&h, "Date", body),
        &[(Part::MidX, 366.0), (Part::MidY, 618.0)],
    );
    d.place(
        "table header \"Status\"",
        text_in(&h, "Status", body),
        &[(Part::MidX, 872.0), (Part::MidY, 618.0)],
    );
    d.place(
        "event date \"2026-01-02 03:04:00\"",
        text_in(&h, "2026-01-02 03:04:00", body),
        &[(Part::Left, 36.0), (Part::MidY, 640.0)],
    );
    d.place(
        "event status \"Connected.\"",
        text_in(
            &h,
            "Connected.",
            Rect::from_min_max(Pos2::new(0.0, 600.0), Pos2::new(1080.0, 700.0)),
        ),
        &[(Part::Left, 701.0), (Part::MidY, 640.0)],
    );
    d.finish("S-TOOL-28 events card");
}
