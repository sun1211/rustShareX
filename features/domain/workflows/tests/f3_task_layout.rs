//! F3: the task settings window has the layout of the Electron one (S-SET-02): every control shows its label, the form rows
//! have the label column and the 34 px field, the page has its margins and its title, the navigation rows have icons.
//!
//! The expected numbers are the `$TS` kit CSS (`packages/ui-dom/src/theme/generated/kit-css.ts`) written out by hand, checked
//! against the Electron picture of the notifications page (`target/parity/electron/s-set-02-general-notifications.dark.png`,
//! 950 x 720): `.shell` nav 240 px, `.page` padding 20 / 24 px and gap 16 px, `.page-title` 20 px icon + 10 px gap + 18 px
//! heading, `.card` padding 16 px + 1 px border, `.row` label column `minmax(150px, 230px)` + 16 px gap, fields 34 px high, rows
//! 12 px apart. What the window painted is read from the shapes of an offscreen frame (the harness has no renderer) and the
//! positions of widgets from their AccessKit nodes.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::{Color32, Rect, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::collections::BTreeSet;
use sx_config::task::create_task_settings;
use sx_feature_workflows::WORKFLOWS_EN;
use sx_feature_workflows::task::pages::{Mode, pages};
use sx_feature_workflows::ui::task_render::{TaskDraw, show_task};
use sx_feature_workflows::ui::task_state::TaskState;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_settings_model::{ControlKind, Ctx, Page, Support, visible_controls};
use sx_sharex_json::Value;
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// `--sx-accent` of the default accent.
const ACCENT: Color32 = Color32::from_rgb(0x09, 0xAA, 0xFF);
/// `--sx-color-bg-card`, dark theme.
const CARD_BG: Color32 = Color32::from_rgb(0x1F, 0x20, 0x25);
/// `--sx-color-control-border`, dark theme: the frame of a field at rest.
const CONTROL_BORDER: Color32 = Color32::from_rgb(0x34, 0x35, 0x3D);

/// What a test draws and what the frame painted.
struct Rig {
    pages: Vec<Page>,
    config: Value,
    state: TaskState,
    i18n: I18n,
    theme: Theme,
    /// The shapes of the root layer in the last frame.
    shapes: Vec<Shape>,
    /// Where the window's content starts. The real window's root ui starts at (0, 0); the test harness insets it by 8 points,
    /// so positions are measured from here to compare them with the Electron picture.
    origin: egui::Pos2,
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

/// The translations the window needs.
fn catalogs() -> I18n {
    let mut i18n = I18n::new();
    // The kernel and the workflows catalogs, as the window's own tests load them
    for (feature, ftl) in [("kernel", KERNEL_EN), ("workflows", WORKFLOWS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

/// The window of `mode` on `page`, `size` points big, drawn twice.
fn window(mode: Mode, page: &str, size: Vec2) -> Harness<'static, Rig> {
    let rig = Rig {
        pages: pages(mode),
        config: create_task_settings().unwrap(),
        state: TaskState {
            selected: page.to_owned(),
            ..TaskState::default()
        },
        i18n: catalogs(),
        theme: Theme::new(ThemeMode::Dark, Accent::default_accent()),
        shapes: Vec::new(),
        origin: egui::Pos2::ZERO,
    };
    let mut harness = Harness::builder().with_size(size).build_ui_state(
        |ui, rig: &mut Rig| {
            // The theme (control sizes, spacing, text styles), the icons and the fonts, as the shell installs them once
            rig.theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            sx_ui_kit::fonts::install(ui.ctx());
            let features = |_: &str| Support::Yes;
            let lists = |_: &str| Vec::new();
            let draw = TaskDraw {
                theme: &rig.theme,
                i18n: &rig.i18n,
                pages: &rig.pages,
                config: &rig.config,
                features: &features,
                platform: "macos",
                lists: &lists,
            };
            show_task(ui, &draw, &mut rig.state);
            // The top left of the area the window draws in
            rig.origin = ui.max_rect().min;
            // The shapes are handed over at the end of the pass, so read them before the frame ends
            let layer = ui.layer_id();
            let mut shapes = Vec::new();
            ui.ctx().graphics(|g| {
                // The window's widgets are all in the root layer
                if let Some(list) = g.get(layer) {
                    list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                }
            });
            rig.shapes = shapes;
        },
        rig,
    );
    // Two runs so the icon images are loaded and painted
    harness.run();
    harness.run();
    harness
}

/// The real window: 950 x 720 (`crates/shell/src/kinds.rs`, S-SET-02) on the notifications page.
fn notifications() -> Harness<'static, Rig> {
    window(Mode::Default, "t-general-notifications", Vec2::new(950.0, 720.0))
}

/// The AccessKit rectangle of the widget with a stable id.
fn rect_of(harness: &Harness<'static, Rig>, id: &str) -> Rect {
    harness.get_by(|n| n.author_id() == Some(id)).rect()
}

/// The smallest 1 px frame of the field colour that contains the widget `id` (the frame of a field), from the window origin.
fn frame_of(harness: &Harness<'static, Rig>, id: &str) -> Rect {
    let widget = rect_of(harness, id);
    harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // A stroked rectangle in the control border colour that holds the widget
            if let Shape::Rect(r) = s {
                let framed = r.stroke.width > 0.0 && r.stroke.color == CONTROL_BORDER;
                return (framed && r.rect.contains_rect(widget)).then_some(r.rect);
            }
            None
        })
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .map(|frame| frame.translate(-harness.state().origin.to_vec2()))
        .unwrap_or_else(|| panic!("no field frame around {id} {widget:?}"))
}

/// The first text painted as `text` at or right of `min_x` (from the window origin): its position and the vertical middle of
/// its line, both from the window origin.
fn text_at(harness: &Harness<'static, Rig>, text: &str, min_x: f32) -> Option<(egui::Pos2, f32)> {
    let origin = harness.state().origin;
    harness.state().shapes.iter().find_map(|s| {
        // The shape whose laid-out text is the one asked for, in the asked part of the window
        if let Shape::Text(t) = s {
            let at = (t.pos - origin).to_pos2();
            let middle = at.y + t.galley.rect.center().y;
            // Found: the first shape with this text in the asked part of the window
            return (t.galley.text() == text && at.x >= min_x).then_some((at, middle));
        }
        None
    })
}

/// The first card of the page (the topmost rectangle with the card fill), from the window origin.
fn first_card(harness: &Harness<'static, Rig>) -> Rect {
    harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Rectangles with the card colour and a frame
            if let Shape::Rect(r) = s {
                return (r.fill == CARD_BG && r.stroke.width > 0.0).then_some(r.rect);
            }
            None
        })
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .map(|card| card.translate(-harness.state().origin.to_vec2()))
        .expect("the page has a card")
}

/// The short name of a control kind, for failure messages.
fn kind_name(kind: &ControlKind) -> &'static str {
    // One name per kind
    match kind {
        ControlKind::Check { .. } => "check",
        ControlKind::Number { .. } => "number",
        ControlKind::Text { .. } => "text",
        ControlKind::Folder => "folder",
        ControlKind::Select { .. } => "select",
        ControlKind::Job => "job",
        ControlKind::Color => "color",
        ControlKind::Size => "size",
        ControlKind::Note => "note",
        ControlKind::Action { .. } => "action",
        ControlKind::Custom { .. } => "custom",
    }
}

/// Covers: [F3][S-SET-02][F-UI-19] `ControlView`: a number, text, select or job row is `.row`: the label, then the control.
///
/// Today these controls publish their label to AccessKit only and paint none, so a page of boxes shows no names. The check lists
/// every control of every page of both modes (the default settings and a workflow's) whose label is not painted, in one failure.
#[test]
fn every_control_of_every_task_settings_page_shows_its_label() {
    let mut missing = Vec::new();
    let mut untranslated = Vec::new();
    let mut checked = 0;
    // Both modes: the default task settings and one workflow's (with the Task page and the override cards)
    for mode in [Mode::Default, Mode::Workflow] {
        let all = pages(mode);
        let config = create_task_settings().unwrap();
        let features = |_: &str| Support::Yes;
        let ctx = Ctx {
            config: &config,
            features: &features,
            platform: "macos",
        };
        let i18n = catalogs();
        // Every page of the mode
        for page in &all {
            // A window tall enough for the longest page, so no label is left off screen (off-screen labels are not painted)
            let harness = window(mode, page.id, Vec2::new(950.0, 6000.0));
            let painted: BTreeSet<String> = harness
                .state()
                .shapes
                .iter()
                .filter_map(|s| {
                    // The texts of the frame
                    if let Shape::Text(t) = s {
                        return Some(t.galley.text().to_owned());
                    }
                    None
                })
                .collect();
            // Every card of the page, then the controls the rules leave visible
            for card in &page.cards {
                // One check per visible control
                for control in visible_controls(card, &ctx) {
                    // Which kinds show their label in Electron: the row label, the checkbox text, the button text, the note
                    let labelled = match &control.kind {
                        ControlKind::Check { .. }
                        | ControlKind::Number { .. }
                        | ControlKind::Text { .. }
                        | ControlKind::Folder
                        | ControlKind::Select { .. }
                        | ControlKind::Job
                        | ControlKind::Color
                        | ControlKind::Size
                        | ControlKind::Note
                        | ControlKind::Action { .. } => true,
                        // A custom editor draws its own headings and boxes
                        ControlKind::Custom { .. } => false,
                    };
                    // Controls whose editor draws its own labels are not part of this check
                    if !labelled {
                        continue;
                    }
                    checked += 1;
                    let key = control.label_key();
                    let label = i18n.tr(&key);
                    // A missing translation would make the check meaningless: say so separately
                    if label.is_empty() || label == key {
                        untranslated.push(format!(
                            "{mode:?}/{}: {} has no English label",
                            page.id, control.id
                        ));
                        continue;
                    }
                    // The label is on screen when some painted text is exactly the label
                    if !painted.contains(&label) {
                        missing.push(format!(
                            "{mode:?}/{}: {} [{}] shows no {label:?}",
                            page.id,
                            control.id,
                            kind_name(&control.kind)
                        ));
                    }
                }
            }
        }
    }
    assert!(checked > 100, "the check looked at only {checked} controls");
    assert!(
        untranslated.is_empty(),
        "controls without a label text: {untranslated:#?}"
    );
    // How many controls of each kind lack a label
    let mut by_kind = std::collections::BTreeMap::new();
    // One count per kind
    for line in &missing {
        // The kind is the word in brackets
        let kind = line
            .split('[')
            .nth(1)
            .and_then(|r| r.split(']').next())
            .unwrap_or("?");
        *by_kind.entry(kind.to_owned()).or_insert(0_usize) += 1;
    }
    assert!(
        missing.is_empty(),
        "{} of {checked} controls show no label, by kind {by_kind:?}:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

/// Covers: [F3][S-SET-02] `.page` padding `20px 24px 28px`, `.shell` nav 240 px, `.page gap 16px`: the first card starts 24 px
/// right of the 240 px navigation (x 264) and 56 px from the top (20 px padding + the 20 px title + 16 px gap).
///
/// Today the navigation panel is 230 px wide and the page has no title or margin of its own, so the first card starts at about
/// (237, 8) (read from the Rust picture `target/parity/rust/s-set-02-general-notifications.dark.png`).
#[test]
fn the_first_card_starts_at_x_264_and_y_56() {
    let harness = notifications();
    let card = first_card(&harness);
    assert_eq!(
        [card.left(), card.top()],
        [264.0, 56.0],
        "the first card of the notifications page {card:?}"
    );
}

/// Covers: [F3][S-SET-02] `.page-title h2`: the page name ("Notifications") is shown above the first card, 18 px semibold,
/// 30 px (20 icon + 10 gap) right of the page's left edge (x 294), its middle 30 px from the top.
///
/// Today the page has no heading; the only "Notifications" on screen is the navigation row.
#[test]
fn the_page_shows_its_title_above_the_first_card() {
    let harness = notifications();
    // The title is in the page area, right of the 240 px navigation
    let title = text_at(&harness, "Notifications", 240.0);
    let (pos, middle) = title.expect("no \"Notifications\" title in the page area (x >= 240)");
    assert!(
        (pos.x - 294.0).abs() <= 1.0,
        "the title starts at x {}, want 294",
        pos.x
    );
    assert!(
        (middle - 30.0).abs() <= 2.0,
        "the title's middle is at y {middle}, want 30"
    );
}

/// Covers: [F3][S-SET-02] `.page-title .ic { color: var(--sx-accent); font-size: 20px }`: the title has a 20 px accent icon at the
/// page's left edge (x 264), top 20 px.
#[test]
fn the_page_title_has_a_20_px_accent_icon() {
    let harness = notifications();
    // The icon is a textured rectangle in the accent colour in the page area (positions from the window origin)
    let origin = harness.state().origin.to_vec2();
    let icons: Vec<Rect> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Icons are textured rectangles; the title's is tinted with the accent
            if let Shape::Rect(r) = s {
                // From the window origin: in the page area (right of the 240 px navigation) and above the first card
                let rect = r.rect.translate(-origin);
                // Kept: a tinted icon in the page area above the first card
                return (r.brush.is_some() && r.fill == ACCENT && rect.left() >= 240.0 && rect.top() < 56.0)
                    .then_some(rect);
            }
            None
        })
        .collect();
    // The title icon is 20 x 20 at (264, 20)
    let want = Rect::from_min_size(egui::pos2(264.0, 20.0), Vec2::splat(20.0));
    assert!(
        icons.iter().any(|r| (r.min - want.min).abs().max_elem() <= 1.0
            && (r.size() - want.size()).abs().max_elem() <= 1.0),
        "no 20 px accent icon at {want:?} above the first card; accent icons there: {icons:?}"
    );
}

/// Covers: [F3][S-SET-02] `.row { grid-template-columns: minmax(150px, 230px) 1fr; gap: 16px }`, `.card { gap: 12px }`, fields 34 px
/// high: in the toast card the field frames are 246 px (230 + 16) right of the card's content, all on one line, and 46 px
/// (34 + 12) apart from row to row (Duration, Fade, Placement; the Width and Height rows then put Left click action 138 px
/// below Placement).
///
/// Today the boxes have no label column: they start at the card's content edge and are 44 px high (the Rust picture shows rows
/// 42 to 52 px apart and the left edge moving by about a pixel from row to row).
#[test]
fn form_rows_put_the_field_246_px_right_of_the_content_and_46_px_apart() {
    let harness = notifications();
    let card = first_card(&harness);
    // The toast card is the second card; its content starts 17 px (border + padding) right of the cards' left edge
    let content_left = card.left() + 17.0;
    // The first rows of the toast card: two numbers, then two selects, in the order of the page
    let ids = [
        "t-toastDuration",
        "t-toastFade",
        "t-toastPlacement",
        "t-toastLeft",
    ];
    let frames: Vec<Rect> = ids
        .iter()
        .map(|id| frame_of(&harness, &make_id(&["control", id])))
        .collect();
    let mut wrong = Vec::new();
    // Column and height of each field
    for (id, frame) in ids.iter().zip(&frames) {
        // The field column
        if (frame.left() - content_left - 246.0).abs() > 1.0 {
            wrong.push(format!(
                "{id}: frame left {} (want {})",
                frame.left(),
                content_left + 246.0
            ));
        }
        // The field height
        if frame.height() != 34.0 {
            wrong.push(format!("{id}: frame height {} (want 34)", frame.height()));
        }
    }
    // The pitch between neighbouring ids: one row each, except Placement to Left, which has the Width and Height rows between
    // them (the toast size editor is two rows in Electron: 3 rows of 46 px = 138 px)
    let pitches = [46.0, 46.0, 138.0];
    // Compare each pair of neighbours with its expected pitch
    for ((pair, ids), want) in frames.windows(2).zip(ids.windows(2)).zip(pitches) {
        let pitch = pair[1].top() - pair[0].top();
        // A pair that is not the 46 px (34 + 12) row pitch apart
        if pitch != want {
            wrong.push(format!(
                "{} to {}: {pitch} px apart (want {want})",
                ids[0], ids[1]
            ));
        }
    }
    assert!(wrong.is_empty(), "form rows differ from the kit: {wrong:#?}");
}

/// Covers: [F3][S-SET-02] `.row`: every field of a card starts at the same x; rows do not drift sideways.
///
/// Today the frames of the toast card start at x 253, 252, 252, 250 from one row to the next (the whole page drifts left by
/// about a pixel per row, visible in `target/parity/rust/s-set-02-general-notifications.dark.png`).
#[test]
fn the_fields_of_a_card_share_one_left_edge() {
    let harness = notifications();
    let ids = [
        "t-toastDuration",
        "t-toastFade",
        "t-toastPlacement",
        "t-toastLeft",
    ];
    // The left edge of each field's frame
    let lefts: Vec<f32> = ids
        .iter()
        .map(|id| frame_of(&harness, &make_id(&["control", id])).left())
        .collect();
    // The spread between the leftmost and the rightmost start, within half a pixel
    let spread =
        lefts.iter().copied().fold(f32::MIN, f32::max) - lefts.iter().copied().fold(f32::MAX, f32::min);
    assert!(
        spread <= 0.5,
        "left edges of {ids:?}: {lefts:?} (spread {spread} px)"
    );
}

/// Covers: [F3][S-SET-02] `.row > .lbl`: the label is in the left column, at the card's content edge, vertically centred on the
/// field next to it (within 1 px).
///
/// Today no label is painted (see `every_control_of_every_task_settings_page_shows_its_label`).
#[test]
fn a_form_row_has_its_label_at_the_content_edge_centred_on_the_field() {
    let harness = notifications();
    let card = first_card(&harness);
    let content_left = card.left() + 17.0;
    let mut wrong = Vec::new();
    // Number rows and select rows of the toast card, with their English labels
    for (id, label) in [
        ("t-toastDuration", "Duration (seconds):"),
        ("t-toastFade", "Fade duration (seconds):"),
        ("t-toastPlacement", "Placement:"),
    ] {
        let frame = frame_of(&harness, &make_id(&["control", id]));
        // The label is painted in the page area
        let Some((pos, middle)) = text_at(&harness, label, 240.0) else {
            wrong.push(format!("{id}: no {label:?} painted"));
            continue;
        };
        // Left edge: the content edge of the card
        if (pos.x - content_left).abs() > 1.0 {
            wrong.push(format!("{id}: label at x {} (want {content_left})", pos.x));
        }
        // Middle: the middle of the field
        if (middle - frame.center().y).abs() > 1.0 {
            wrong.push(format!(
                "{id}: label middle {middle}, field middle {}",
                frame.center().y
            ));
        }
    }
    assert!(wrong.is_empty(), "form row labels: {wrong:#?}");
}

/// Covers: [F3][S-SET-02] `renderNavItem`: every row of the page tree has its icon (`<Icon name={p.icon} size={16} />`).
///
/// Today the tree is built from `TreeNode::leaf` and `TreeNode::parent`, which carry no icon, so no row has one. The kit paints an
/// icon when a node has one (control: `a_navigation_row_with_an_icon_paints_it_inside_the_row` in the ui-kit tests).
#[test]
fn every_navigation_row_has_a_16_px_icon() {
    let mut wrong = Vec::new();
    // Both modes: the workflow's tree has the Task page too
    for mode in [Mode::Default, Mode::Workflow] {
        // Tall enough for every row of the tree
        let harness = window(mode, "t-general", Vec2::new(950.0, 1500.0));
        // Every page of the tree has a row
        for page in &harness.state().pages {
            let row = rect_of(&harness, page.id);
            // A 16 px textured rectangle inside the row, left of its middle
            let has_icon = harness.state().shapes.iter().any(|s| {
                // Only rectangles can be icons
                if let Shape::Rect(r) = s {
                    let size_ok = (r.rect.width() - 16.0).abs() < 0.5 && (r.rect.height() - 16.0).abs() < 0.5;
                    // Textured, 16 px, inside the row and left of its middle
                    return r.brush.is_some()
                        && size_ok
                        && row.contains_rect(r.rect)
                        && r.rect.center().x < row.center().x;
                }
                false
            });
            // A row without an icon
            if !has_icon {
                wrong.push(format!("{mode:?}: row {} {row:?} has no 16 px icon", page.id));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} navigation rows without an icon:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Covers: [UI-S-04-16] Task settings, Actions page (old picture `s-set-02-actions`, `$TS editors.tsx` `ActionsEditor`): the programs are in an inset list box
/// (`.list`: the inset colour, a 1 px border, 4 px padding, so an empty one is 10 px high) and the buttons *+ Add…*, *Edit…*, *Remove* and *Duplicate* have a
/// 16 px icon each; the hint under them is a `.hint` line (12 px, tertiary) and reads "→" where the old text has it.
#[test]
fn the_actions_page_has_an_inset_list_box_buttons_with_icons_and_a_grey_hint() {
    let h = window(Mode::Default, "t-actions", Vec2::new(950.0, 720.0));
    let p = h.state().theme.palette();
    // 1. The list frame: the inset colour, 10 px high (4 + 4 padding, 2 border), above the buttons
    let add = rect_of(&h, "s-program-add");
    let frame = h
        .state()
        .shapes
        .iter()
        .find_map(|s| {
            // The filled rectangle in the inset colour that sits above the Add button
            if let Shape::Rect(r) = s
                && r.fill == p.bg_inset
                && r.rect.bottom() <= add.top()
            {
                // Its rectangle is the list frame
                return Some(r.rect);
            }
            None
        })
        .expect("no inset list frame above the buttons");
    assert_eq!(frame.height(), 10.0, "an empty list is 10 px high: {frame:?}");
    // The frame is the width of the card's content: the Add button starts at its left edge
    assert_eq!(frame.left(), add.left(), "{frame:?} against {add:?}");
    // The editor is a column with 8 px between its lines (`.v`)
    assert_eq!(add.top() - frame.bottom(), 8.0, "{frame:?} above {add:?}");
    // 2. Four buttons, each with a 16 px icon inside it
    for id in [
        "s-program-add",
        "s-program-edit",
        "s-program-remove",
        "s-program-duplicate",
    ] {
        let button = rect_of(&h, id);
        let icon = h.state().shapes.iter().any(|s| {
            // A textured 16 px rectangle inside the button
            if let Shape::Rect(r) = s {
                return r.brush.is_some()
                    && (r.rect.width() - 16.0).abs() < 0.5
                    && button.contains_rect(r.rect);
            }
            false
        });
        assert!(icon, "no 16 px icon inside {id} {button:?}");
    }
    // 3. The hint is the old text, 12 px in the tertiary colour
    let hint = "You can enable or disable actions from After capture tasks → Perform actions.";
    let found = h.state().shapes.iter().find_map(|s| {
        // The text shape that reads as the hint
        if let Shape::Text(t) = s
            && t.galley.text() == hint
        {
            // Its text format is what the hint is painted with
            return Some(t.galley.job.sections[0].format.clone());
        }
        None
    });
    let format = found.expect("the hint text is not painted");
    assert_eq!((format.font_id.size, format.color), (12.0, p.text_tertiary));
}
