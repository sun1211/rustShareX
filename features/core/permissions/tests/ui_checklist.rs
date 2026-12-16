//! The checklist page (S-NEW-02), ported from `$TS packages/ui-dom/test/checklist-page.test.tsx`. Every test names the
//! `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::{Color32, Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_permissions::PERMISSIONS_EN;
use sx_feature_permissions::rules::{ChecklistItem, ChecklistKind, ChecklistStatus, PermissionName};
use sx_feature_permissions::ui::checklist::{
    ChecklistAction, ChecklistDraw, show_checklist, show_checklist_action,
};
use sx_feature_permissions::ui::model::{
    MAX_SPIN_MS, MIN_SPIN_MS, Spin, Tone, checklist_rows, gained_focus, tone_of,
};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::widgets::card_heading_action;

/// One row of the store's checklist.
fn item(id: &str, kind: ChecklistKind, status: ChecklistStatus) -> ChecklistItem {
    ChecklistItem {
        id: id.to_owned(),
        kind,
        status,
        detail: None,
        can_open_settings: true,
    }
}

/// The seven rows in the order the store gives them, with one status each.
fn items() -> Vec<ChecklistItem> {
    use ChecklistKind::{Ffmpeg, Hotkeys, Permission};
    use ChecklistStatus::{Granted, Missing, NotNeeded, Warning};
    vec![
        item("permission:screen-recording", Permission, Missing),
        item("permission:accessibility", Permission, Granted),
        item("permission:input-monitoring", Permission, Warning),
        item("permission:microphone", Permission, NotNeeded),
        item("permission:camera", Permission, NotNeeded),
        item("ffmpeg", Ffmpeg, Granted),
        item("hotkeys", Hotkeys, Granted),
    ]
}

struct Rig {
    items: Vec<ChecklistItem>,
    spinning: bool,
    i18n: I18n,
    theme: Theme,
    actions: Vec<ChecklistAction>,
    /// The shapes of the root layer in the last frame.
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

fn rig() -> Rig {
    let mut i18n = I18n::new();
    // The kernel and the permissions catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("permissions", PERMISSIONS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    Rig {
        items: items(),
        spinning: false,
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: Vec::new(),
        shapes: Vec::new(),
    }
}

/// The width of the list in the old window (`s-set-01-checklist`, x 281 to 908 with both borders).
const LIST_WIDTH: f32 = 628.0;

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, draw the checklist over the rig, collect what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 720.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let rows = checklist_rows(&rig.items);
                let draw = ChecklistDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    rows: &rows,
                    spinning: rig.spinning,
                };
                // The list is as wide as the real card gives it: 663 px of card minus its 2 x 14 px padding, minus 7 px of the page
                // (the old picture's list spans x 281 to 908: 628 px with its border)
                let actions = ui.scope(|ui| {
                    ui.set_width(LIST_WIDTH);
                    // The window's style gives every control 34 px (`style.rs`: `interact_size`); the heading row must not take it
                    ui.spacing_mut().interact_size = egui::vec2(34.0, 34.0);
                    // The card's heading carries the Refresh button, then the body follows
                    let mut actions = card_heading_action(ui, &rig.theme, "Checklist", |ui| {
                        show_checklist_action(ui, &draw)
                    })
                    .inner;
                    actions.extend(show_checklist(ui, &draw));
                    actions
                });
                rig.actions.extend(actions.inner);
                // The shapes are handed over at the end of the pass, so read them before the frame ends
                let layer = ui.layer_id();
                let mut shapes = Vec::new();
                ui.ctx().graphics(|g| {
                    // The widgets are all in the root layer
                    if let Some(list) = g.get(layer) {
                        list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                    }
                });
                rig.shapes = shapes;
            },
            rig,
        );
    h.run();
    h
}

fn node<'a>(h: &'a Harness<'static, Rig>, id: &'a str) -> egui_kittest::Node<'a> {
    h.get_by(|n| n.author_id() == Some(id))
}

fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    node(h, id).click();
    h.run();
}

/// Ported: "lists the rows with a status tile and a coloured badge, as in the design" (the legend of the design is switched off in
/// `$TS checklist-list.tsx:128` and absent from the old pictures, see `UI-F-8-02`)
/// Covers: [S-NEW-02]
/// Covers: [S-SET-01]
#[test]
fn the_rows_come_in_the_design_order_with_status_text_and_tones() {
    // The store may give the rows in any order: the list sorts them
    let mut shuffled = items();
    shuffled.reverse();
    let rows = checklist_rows(&shuffled);
    assert_eq!(
        rows.iter().map(|r| r.slug.as_str()).collect::<Vec<_>>(),
        [
            "screen-recording",
            "accessibility",
            "input-monitoring",
            "microphone",
            "camera",
            "ffmpeg",
            "hotkeys"
        ]
    );
    // The tones follow the status
    assert_eq!(tone_of(ChecklistStatus::Granted), Tone::Success);
    assert_eq!(tone_of(ChecklistStatus::Warning), Tone::Warning);
    assert_eq!(tone_of(ChecklistStatus::Missing), Tone::Error);
    assert_eq!(tone_of(ChecklistStatus::NotNeeded), Tone::Neutral);
    // The drawn texts: status per row and the intro
    let h = harness(rig());
    // Each row shows its status text
    for (slug, text) in [
        ("screen-recording", "Not granted"),
        ("accessibility", "Granted"),
        ("input-monitoring", "Needs attention"),
        ("microphone", "Not needed"),
    ] {
        let id = format!("s-checklist-status-{slug}");
        assert_eq!(node(&h, &id).accesskit_node().label().unwrap(), text, "{slug}");
    }
    h.get_by_label("Things ShareX needs from this computer. Fix anything marked as not granted.");
    // The row texts come from the catalog
    h.get_by_label("Screen Recording");
    h.get_by_label("Capture screenshots and recordings");
    h.get_by_label("Global hotkeys");
}

/// Covers: [UI-F-8-02][S-NEW-02] no legend line under the intro (`$TS checklist-list.tsx:128` has it commented out; the old picture
/// `s-set-01-checklist` has none)
#[test]
fn the_checklist_has_no_legend() {
    let h = harness(rig());
    // Neither the legend group nor its words are drawn
    assert!(!has(&h, "s-checklist-legend"));
    assert!(h.query_by_label_contains("Legend").is_none());
}

/// Covers: [UI-F-8-04][S-NEW-02] the FFmpeg row shows the path and the version under its reason (`$TS checklist.tsx` `renderDetail`)
#[test]
fn the_ffmpeg_row_shows_its_path_and_version() {
    let mut r = rig();
    // A found FFmpeg carries its path and version as the detail
    r.items = r
        .items
        .into_iter()
        .map(|i| {
            // Only the FFmpeg row gets the detail
            if i.id == "ffmpeg" {
                ChecklistItem {
                    detail: Some("/opt/homebrew/bin/ffmpeg 0.0.0".to_owned()),
                    ..i
                }
            } else {
                i
            }
        })
        .collect();
    let h = harness(r);
    // The detail is drawn, and the next row's text starts a bottom padding, the divider and a top padding (10 + 1 + 10 px) below it:
    // the row grows with its text
    let detail = h.get_by_label("/opt/homebrew/bin/ffmpeg 0.0.0").rect();
    let next = h.get_by_label("Global hotkeys").rect();
    assert!(
        next.top() - detail.bottom() >= 21.0,
        "the detail {detail:?} runs out of its row, the next row's text is at {next:?}"
    );
}

/// Ported: "has an Open System Settings button on Screen Recording, Accessibility and Input Monitoring only"
/// Covers: [S-NEW-02]
#[test]
fn only_the_three_permission_rows_have_the_settings_button() {
    let h = harness(rig());
    // Three buttons carry the label
    assert_eq!(h.query_all_by_label("Open System Settings").count(), 3);
    // Each permission row has its own button
    for slug in ["screen-recording", "accessibility", "input-monitoring"] {
        assert!(has(&h, &format!("s-checklist-open-{slug}")), "{slug}");
    }
    // The others have none
    for slug in ["microphone", "camera", "ffmpeg", "hotkeys"] {
        assert!(!has(&h, &format!("s-checklist-open-{slug}")), "{slug}");
    }
}

/// Ported: "clicking the Microphone or Camera row opens its System Settings pane, also while it is not needed"
/// Covers: [S-NEW-02]
#[test]
fn clicking_the_microphone_or_camera_row_opens_its_pane() {
    let mut h = harness(rig());
    click(&mut h, "s-checklist-row-microphone");
    click(&mut h, "s-checklist-row-camera");
    // Both rows say not needed, and both still open their pane
    assert_eq!(
        h.state().actions,
        [
            ChecklistAction::OpenPane(PermissionName::Microphone),
            ChecklistAction::OpenPane(PermissionName::Camera)
        ]
    );
}

/// Ported: "the click-only rows are keyboard buttons: Enter and Space open the pane, other keys do not"
/// Covers: [S-NEW-02]
#[test]
fn the_click_only_rows_are_keyboard_buttons() {
    let mut h = harness(rig());
    node(&h, "s-checklist-row-camera").focus();
    h.run();
    // Another key does nothing
    h.key_press(egui::Key::A);
    h.run();
    assert!(h.state().actions.is_empty());
    // Enter and Space each open the pane
    h.key_press(egui::Key::Enter);
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert_eq!(
        h.state().actions,
        [
            ChecklistAction::OpenPane(PermissionName::Camera),
            ChecklistAction::OpenPane(PermissionName::Camera)
        ]
    );
}

/// Ported: "a row with a button opens its pane once, whether the button or the rest of the row is clicked"
/// Covers: [S-NEW-02]
#[test]
fn a_row_with_a_button_opens_its_pane_once() {
    let mut h = harness(rig());
    click(&mut h, "s-checklist-open-accessibility");
    // The button's click does not reach the row behind it
    assert_eq!(
        h.state().actions,
        [ChecklistAction::OpenPane(PermissionName::Accessibility)]
    );
    // The rest of the row opens it once too
    click(&mut h, "s-checklist-row-screen-recording");
    assert_eq!(
        h.state().actions.last(),
        Some(&ChecklistAction::OpenPane(PermissionName::ScreenRecording))
    );
    assert_eq!(h.state().actions.len(), 2);
}

/// Ported: "the FFmpeg and hotkeys rows open nothing when clicked"
/// Covers: [S-NEW-02]
#[test]
fn the_ffmpeg_and_hotkeys_rows_open_nothing() {
    let mut h = harness(rig());
    // The rows are not widgets: the click lands on their texts
    for text in [
        "FFmpeg",
        "Global hotkeys",
        "Screen recording and video tools",
        "Capture from any application",
    ] {
        h.get_by_label(text).click();
        h.run();
    }
    assert!(h.state().actions.is_empty());
}

/// Ported: "the Refresh button sits in the card heading, reads the rows again and spins until the read is done"
/// Covers: [S-NEW-02]
#[test]
fn the_refresh_button_reads_again_and_spins_at_least_a_moment() {
    let mut h = harness(rig());
    // The button is in the heading and reports one refresh
    assert_eq!(
        node(&h, "s-checklist-refresh").accesskit_node().label().unwrap(),
        "Refresh status"
    );
    click(&mut h, "s-checklist-refresh");
    assert_eq!(h.state().actions, [ChecklistAction::Refresh]);
    // The spin: one press starts it, a second during the spin is ignored
    let mut spin = Spin::default();
    assert!(spin.press(0, 5));
    assert!(!spin.press(100, 5));
    // It spins for at least the minimum even when the read ended at once
    assert!(spin.spinning(MIN_SPIN_MS - 1, 6));
    assert!(!spin.spinning(MIN_SPIN_MS, 6));
    // Once it ended a new press starts again
    assert!(spin.press(MIN_SPIN_MS + 1, 6));
}

/// Ported: "a read that fails still stops the spin and keeps the rows that were shown"
/// Covers: [S-NEW-02]
#[test]
fn a_read_that_fails_still_stops_the_spin() {
    let mut spin = Spin::default();
    assert!(spin.press(0, 5));
    // The revision never changes: the spin waits for the answer, then gives up
    assert!(spin.spinning(MIN_SPIN_MS, 5));
    assert!(!spin.spinning(MAX_SPIN_MS, 5));
    // The rows are the ones that were shown
    let h = harness(rig());
    h.get_by_label("Screen Recording");
}

/// Ported: "coming back to the window reads the rows again without a spin"
/// Covers: [S-NEW-02]
#[test]
fn coming_back_to_the_window_reads_again_without_a_spin() {
    // Only the edge from away to focused counts
    assert!(gained_focus(false, true));
    assert!(!gained_focus(true, true));
    assert!(!gained_focus(true, false));
    assert!(!gained_focus(false, false));
}

/// The palette of the rig's theme.
fn palette() -> sx_ui_kit::theme::Palette {
    *Theme::new(Mode::Dark, Accent::default_accent()).palette()
}

/// The 1 px horizontal lines of the frame, top to bottom (the row dividers).
fn dividers(h: &Harness<'static, Rig>) -> Vec<f32> {
    let border = palette().border;
    let mut ys: Vec<f32> = h
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // A horizontal line segment of the border colour, 1 px thick
            if let Shape::LineSegment { points, stroke } = s {
                let flat = (points[0].y - points[1].y).abs() < 0.01;
                return (flat && stroke.color == border && stroke.width == 1.0).then_some(points[0].y);
            }
            None
        })
        .collect();
    ys.sort_by(f32::total_cmp);
    ys
}

/// The rectangles painted with `fill` and a size within 0.5 px of `size`.
fn rects_filled(h: &Harness<'static, Rig>, fill: Color32, size: (Option<f32>, f32)) -> Vec<Rect> {
    h.state()
        .shapes
        .iter()
        .filter_map(|s| {
            // A filled rectangle of the wanted height (and width, when one is asked)
            if let Shape::Rect(r) = s {
                let wide = size.0.is_none_or(|w| (r.rect.width() - w).abs() < 0.5);
                return (r.fill == fill && wide && (r.rect.height() - size.1).abs() < 0.5).then_some(r.rect);
            }
            None
        })
        .collect()
}

/// The frame of the list: the inset fill with a 1 px border and the medium radius (`.chk-list`).
fn list_frame(h: &Harness<'static, Rig>) -> Rect {
    let p = palette();
    let frames: Vec<Rect> = h
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // One rectangle with the inset fill, the border stroke and an 8 px corner
            if let Shape::Rect(r) = s {
                let framed = r.fill == p.bg_inset && r.stroke.color == p.border && r.stroke.width == 1.0;
                return (framed && r.corner_radius.nw == 8).then_some(r.rect);
            }
            None
        })
        .collect();
    assert_eq!(
        frames.len(),
        1,
        "one inset frame with a 1 px border and an 8 px corner, found {frames:?}"
    );
    frames[0]
}

/// Covers: [UI-S-04-17][UI-F-8-03][S-NEW-02] the rows are one framed list with dividers between them (old picture `s-set-01-checklist`:
/// frame y 143..577, dividers at y 200, 273, 330, 387, 444, 519, `$TS kit-css .chk-list`/`.chk-item`: 10 px / 12 px padding), not one
/// card per row: seven rows, six 1 px dividers inside the frame, row heights of the texts plus 20 px
#[test]
fn the_rows_are_one_inset_list_with_dividers() {
    let h = harness(rig());
    let frame = list_frame(&h);
    // The frame is as wide as the list and holds the seven rows: 5 x 56 px, the Accessibility row of two reason lines 72 px, the
    // row of FFmpeg without a detail 56 px, six dividers and the two borders
    assert!(
        (frame.width() - LIST_WIDTH).abs() < 0.5,
        "width {}",
        frame.width()
    );
    assert!((frame.height() - 416.0).abs() < 1.0, "height {}", frame.height());
    // Six dividers, each between two rows, spanning the inside of the frame; the pitch is the row height plus the 1 px divider
    let lines = dividers(&h);
    assert_eq!(lines.len(), 6, "dividers {lines:?}");
    let pitch: Vec<f32> = lines.windows(2).map(|w| w[1] - w[0]).collect();
    // Each distance is the height of the row between two dividers plus the divider
    for (got, want) in pitch.iter().zip([73.0, 57.0, 57.0, 57.0, 57.0]) {
        assert!((got - want).abs() < 1.0, "pitch {pitch:?}");
    }
    // The first divider sits under the first row: its 56 px and the top border
    assert!(
        (lines[0] - (frame.top() + 1.0 + 56.0)).abs() < 1.0,
        "first divider {} in {frame:?}",
        lines[0]
    );
}

/// The textured 16 px / 12 px rectangles (icons) painted inside `area`.
fn icons_in(h: &Harness<'static, Rig>, area: Rect, size: f32) -> usize {
    h.state()
        .shapes
        .iter()
        .filter(|s| {
            // A textured square of the wanted size inside the area
            if let Shape::Rect(r) = s {
                return r.brush.is_some()
                    && (r.rect.width() - size).abs() < 0.5
                    && area.contains_rect(r.rect);
            }
            false
        })
        .count()
}

/// Covers: [UI-S-04-18][UI-F-8-03][S-NEW-02] each row starts with a 32 px tile (`.tile.sm`: radius 6, the status colour at 15 / 16 %, a
/// 16 px glyph), 12 px from the frame's inner edge and centred in its row (old picture: tile x 294..325, row y 144..199, tile y 156..187)
#[test]
fn each_row_starts_with_a_32_px_tile_in_the_colour_of_its_status() {
    let h = harness(rig());
    let (p, frame) = (palette(), list_frame(&h));
    // Per status the tile's fill: Missing red, Granted green, Warning yellow, Not needed the grey of a pressed control
    let fills = [
        (p.error.gamma_multiply(0.15), 1),
        (p.success.gamma_multiply(0.15), 3),
        (p.warning.gamma_multiply(0.16), 1),
        (p.control_pressed, 2),
    ];
    // One check per status colour
    for (fill, count) in fills {
        let tiles = rects_filled(&h, fill, (Some(32.0), 32.0));
        assert_eq!(tiles.len(), count, "tiles of {fill:?}: {tiles:?}");
        // Each tile of that colour
        for tile in tiles {
            // 1 px border + 12 px padding from the frame's left edge, a 16 px glyph in its middle
            assert!(
                (tile.left() - (frame.left() + 13.0)).abs() < 0.5,
                "tile {tile:?} in {frame:?}"
            );
            assert_eq!(icons_in(&h, tile, 16.0), 1, "glyph in {tile:?}");
        }
    }
    // The first row is 56 px high: its tile is 12 px under the divider above (10 px padding + 2 px of centring)
    let first = rects_filled(&h, p.error.gamma_multiply(0.15), (Some(32.0), 32.0))[0];
    assert!(
        (first.top() - (frame.top() + 1.0 + 12.0)).abs() < 0.5,
        "first tile {first:?} in {frame:?}"
    );
}

/// Covers: [UI-S-04-19][UI-F-8-03][S-NEW-02][B9] the status is a pill (`.badge`: 22 px high, a 12 px status glyph, 12 px text) in a slot
/// 130 px wide whose right edge is the same in every row, 8 px left of the 170 px button slot (old picture: pills end at x 717, the
/// button slot ends at 895 = frame 908 - 1 - 12)
#[test]
fn the_status_is_a_pill_with_a_glyph_and_the_pills_line_up() {
    let h = harness(rig());
    let (p, frame) = (palette(), list_frame(&h));
    // Seven pills: Missing, Granted x3 (accessibility, ffmpeg, hotkeys), Warning, Not needed x2
    let fills = [
        (p.error.gamma_multiply(0.16), 1),
        (p.success.gamma_multiply(0.16), 3),
        (p.warning.gamma_multiply(0.16), 1),
        (p.control_pressed, 2 + 2),
    ];
    let mut rights = Vec::new();
    // One check per pill colour
    for (fill, count) in fills {
        // The neutral fill is shared with the two neutral tiles (32 px), told apart by the height
        let pills = rects_filled(&h, fill, (None, 22.0));
        assert_eq!(
            pills.len(),
            count - usize::from(fill == p.control_pressed) * 2,
            "pills of {fill:?}: {pills:?}"
        );
        // Each pill of that colour
        for pill in pills {
            // A 12 px glyph and the text inside; the pill is a capsule
            assert_eq!(icons_in(&h, pill, 12.0), 1, "glyph in {pill:?}");
            rights.push(pill.right());
        }
    }
    // Every pill ends 8 px left of the button slot: 1 + 12 px from the frame's right edge, the slot 170 px, the gap 8 px
    for right in rights {
        assert!(
            (right - (frame.right() - 13.0 - 170.0 - 8.0)).abs() < 1.0,
            "pill ends at {right}, frame {frame:?}"
        );
    }
}

/// Covers: [UI-S-04-20][UI-F-8-03][S-NEW-02] a reason that is longer than its column wraps before the actions instead of running into the
/// pill (old picture: "Detect windows and move the cursor with" / "the arrow keys in region capture", 235 px wide column)
#[test]
fn a_long_reason_wraps_before_the_pill() {
    let h = harness(rig());
    let frame = list_frame(&h);
    // The reason of Accessibility has two lines, and it ends 12 px before the pill's slot (130 px + 8 + 170 + 12 from the right)
    let reason = h
        .state()
        .shapes
        .iter()
        .find_map(|s| {
            // The text shape of the reason
            if let Shape::Text(t) = s {
                return t
                    .galley
                    .text()
                    .contains("Detect windows")
                    .then(|| (t.pos.x + t.galley.size().x, t.galley.rows.len()));
            }
            None
        })
        .expect("the reason of Accessibility is painted");
    assert_eq!(reason.1, 2, "two lines");
    let slot_left = frame.right() - 13.0 - 170.0 - 8.0 - 130.0;
    assert!(
        reason.0 <= slot_left - 12.0 + 0.5,
        "the reason ends at {}, the pill slot starts at {slot_left}",
        reason.0
    );
}

/// Covers: [UI-S-04-21][UI-F-8-03][S-NEW-02] the Refresh button is the action of the card's heading, at the right end of the heading's row and
/// level with its title, above the list; the list part draws no heading of its own (old picture: one "Checklist" title, the icon at
/// the right end of its row)
#[test]
fn the_refresh_button_sits_in_the_heading_row_at_the_right_end() {
    let h = harness(rig());
    let frame = list_frame(&h);
    let refresh = node(&h, "s-checklist-refresh").rect();
    // Exactly one heading text: the card's own, level with the button's middle
    let titles: Vec<Rect> = h
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // The painted "Checklist" texts
            if let Shape::Text(t) = s {
                return (t.galley.text() == "Checklist").then(|| Rect::from_min_size(t.pos, t.galley.size()));
            }
            None
        })
        .collect();
    assert_eq!(titles.len(), 1, "one heading, found {titles:?}");
    assert!(
        (titles[0].center().y - refresh.center().y).abs() < 1.0,
        "title {:?} and button {refresh:?}",
        titles[0]
    );
    // The row is the small button high (28 px) and starts at the top of the card's content, not 34 px high with the window's style
    assert!((refresh.height() - 28.0).abs() < 0.5, "button {refresh:?}");
    assert!(
        (titles[0].center().y - (8.0 + 14.0)).abs() < 1.0,
        "title {:?} is not centred on a 28 px row at the top",
        titles[0]
    );
    // The button ends at the right end of the row and the whole heading is above the list
    assert!(
        (refresh.right() - frame.right()).abs() < 1.0,
        "button {refresh:?}, list {frame:?}"
    );
    assert!(
        refresh.bottom() <= frame.top(),
        "button {refresh:?}, list {frame:?}"
    );
}
