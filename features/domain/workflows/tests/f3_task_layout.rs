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
use egui_kittest::kittest::{NodeT, Queryable};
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
            // The shapes are handed over at the end of the pass, so read them before the frame ends; an overlay card is a layer of its own,
            // so the shapes of every layer are read, the window's own first
            let layers: Vec<egui::LayerId> = ui.ctx().memory(|m| m.layer_ids().collect());
            let mut shapes = Vec::new();
            ui.ctx().graphics(|g| {
                // The window's own layer first, then the others (an open overlay)
                for layer in std::iter::once(ui.layer_id())
                    .chain(layers.iter().copied().filter(|l| *l != ui.layer_id()))
                {
                    // A layer without shapes adds nothing
                    if let Some(list) = g.get(layer) {
                        list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                    }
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

/// The after-capture names of `$TS packages/i18n/src/en.ts` (`afterCapture.*`), in the order of the enum `AfterCaptureTasks`
/// (the order of the old picture `s-set-02`); one name is the label of one check box.
const AFTER_CAPTURE: [(&str, &str); 22] = [
    ("ShowQuickTaskMenu", "Show quick task menu"),
    ("ShowAfterCaptureWindow", "Show \"After capture\" window"),
    ("BeautifyImage", "Beautify image"),
    ("AddImageEffects", "Add image effects"),
    ("AnnotateImage", "Open in image editor"),
    ("CopyImageToClipboard", "Copy image to clipboard"),
    ("PinToScreen", "Pin to screen"),
    ("SendImageToPrinter", "Print image"),
    ("SaveImageToFile", "Save image to file"),
    ("SaveImageToFileWithDialog", "Save image to file as..."),
    ("SaveThumbnailImageToFile", "Save thumbnail image to file"),
    ("PerformActions", "Perform actions"),
    ("CopyFileToClipboard", "Copy file to clipboard"),
    ("CopyFilePathToClipboard", "Copy file path to clipboard"),
    ("CopyFolderPathToClipboard", "Copy folder path to clipboard"),
    ("ShowInExplorer", "Show file in explorer"),
    ("AnalyzeImage", "Analyze image"),
    ("ScanQRCode", "Scan QR code"),
    ("DoOCR", "Recognize text (OCR)"),
    ("ShowBeforeUploadWindow", "Show \"Before upload\" window"),
    ("UploadImageToHost", "Upload image to host"),
    ("DeleteFile", "Delete file locally"),
];

/// The after-upload names of the same file (`afterUpload.*`), in the order of `AfterUploadTasks`.
const AFTER_UPLOAD: [(&str, &str); 6] = [
    ("ShowAfterUploadWindow", "Show \"After upload\" window"),
    ("UseURLShortener", "Shorten URL"),
    ("ShareURL", "Share URL"),
    ("CopyURLToClipboard", "Copy URL to clipboard"),
    ("OpenURL", "Open URL"),
    ("ShowQRCode", "Show QR code window"),
];

/// Covers: [UI-S-04-25] Task settings, Task page (old picture `s-set-02`, `$TS en.ts` `afterCapture.*`, `afterUpload.*`, `job.*`): the check
/// boxes of the two task lists carry the names of the old app (sentence case, "Open in image editor" for the editor, "Save image to file as..."),
/// every one of them is enabled while "Override after capture tasks" is off (the old list is never greyed), and the Task select shows the name
/// of the job ("Capture region"), not the member name ("Rectangle Region").
#[test]
fn the_task_page_names_the_jobs_and_the_task_lists_as_the_old_app() {
    let mut h = window(Mode::Workflow, "t-task", Vec2::new(950.0, 2000.0));
    // 1. The job stored in the task decides what the select shows
    h.state_mut()
        .config
        .as_object_mut()
        .unwrap()
        .insert("Job", Value::from("RectangleRegion"));
    h.run();
    h.run();
    // 2. Every after-capture and after-upload name is a check box with this text that is not disabled
    for (member, name) in AFTER_CAPTURE {
        let id = make_id(&["flags-capture", member]);
        let node = h.get_by(|n| n.author_id() == Some(id.as_str()));
        assert_eq!(node.accesskit_node().label().as_deref(), Some(name), "{id}");
        assert!(!node.accesskit_node().is_disabled(), "{id} is greyed out");
    }
    // The upload list is on the same page and is named the same way
    for (member, name) in AFTER_UPLOAD {
        let id = make_id(&["flags-upload", member]);
        let node = h.get_by(|n| n.author_id() == Some(id.as_str()));
        assert_eq!(node.accesskit_node().label().as_deref(), Some(name), "{id}");
        assert!(!node.accesskit_node().is_disabled(), "{id} is greyed out");
    }
    // 3. The job select shows the old name: the closed box reports the text it paints as its value
    let id = make_id(&["control", "tjob"]);
    let select = h.get_by(|n| n.author_id() == Some(id.as_str()));
    assert_eq!(
        select.accesskit_node().value().as_deref(),
        Some("Capture region"),
        "the Task select"
    );
}

/// Covers: [UI-S-04-26] Task settings, Task and File naming pages (old pictures `s-set-02`, `s-set-02-upload-file-naming`, measured on the 950 x 720
/// pictures): a text box fills the card's content to its right padding (the Description box ends 17 px inside the card edge, 1 px border + 16 px
/// padding); the check boxes of the task lists are 26 px apart (an 18 px row and the `.v` gap of 8); a name pattern is a column - its label above
/// the box (box top 15 px under the label's middle), the box as wide as the card's content, the `Preview:` hint 12 px under the box and the next
/// label 29 px under the hint's middle.
#[test]
fn text_boxes_fill_the_card_and_a_name_pattern_has_its_label_above() {
    // 1. The Task page: the Description box ends at the card's content edge
    let task = window(Mode::Workflow, "t-task", Vec2::new(950.0, 2000.0));
    let card = first_card(&task);
    let description = frame_of(&task, &make_id(&["control", "tdescription"]));
    assert!(
        (description.right() - (card.right() - 17.0)).abs() <= 1.0,
        "the Description box {description:?} does not end 17 px inside the card {card:?}"
    );
    // The check boxes of the list are 26 px apart
    let first = rect_of(&task, &make_id(&["flags-capture", "ShowQuickTaskMenu"]));
    let second = rect_of(&task, &make_id(&["flags-capture", "ShowAfterCaptureWindow"]));
    assert_eq!(second.top() - first.top(), 26.0, "{first:?} then {second:?}");
    // 2. The File naming page: label, box, preview, label
    let naming = window(Mode::Default, "t-upload-file-naming", Vec2::new(950.0, 720.0));
    let card = first_card(&naming);
    let pattern = frame_of(&naming, &make_id(&["control", "tnameFormatPattern"]));
    assert!(
        (pattern.right() - (card.right() - 17.0)).abs() <= 1.0,
        "the pattern box {pattern:?} does not end 17 px inside the card {card:?}"
    );
    // The label is painted above the box, at the box's left edge
    let (label, label_middle) =
        text_at(&naming, "Capture or clipboard upload:", 0.0).expect("no label above the pattern box");
    assert!(
        (label.x - pattern.left()).abs() <= 1.0,
        "label {label:?} against box {pattern:?}"
    );
    assert!(
        (pattern.top() - label_middle - 15.0).abs() <= 1.0,
        "the box top {} is not 15 px under the label's middle {label_middle}",
        pattern.top()
    );
    // The preview hint is 12 px under the box and the next label 29 px under the hint
    let hint = naming
        .state()
        .shapes
        .iter()
        .find_map(|s| {
            // The first painted text that starts with "Preview:"
            if let Shape::Text(t) = s
                && t.galley.text().starts_with("Preview:")
            {
                // Its vertical middle, from the window origin
                return Some(t.pos.y - naming.state().origin.y + t.galley.rect.center().y);
            }
            None
        })
        .expect("no preview line");
    assert!(
        (hint - pattern.bottom() - 12.0).abs() <= 1.0,
        "preview middle {hint} under the box {pattern:?}"
    );
    let (_, next) = text_at(&naming, "Window capture:", 0.0).expect("no label above the second pattern box");
    assert!(
        (next - hint - 29.0).abs() <= 1.0,
        "second label middle {next} under the preview middle {hint}"
    );
}

/// Covers: [UI-S-04-27] Task settings, Capture page (old picture `s-set-02-capture`, `$TS control-view.tsx` `renderRegion`): the preconfigured region is four
/// boxes in one row (X, Y, Width, Height: equal columns 8 px apart, each with its label "X:" … above, box top 15 px under the label's middle), and
/// under them, 8 px lower, the button "Select region…" with a 16 px icon, 147 px wide (130-155) and 34 px high; the host cannot pick a region
/// yet, so the button is disabled (BLOCKED, `REPORT.md` step 10).
#[test]
fn the_preconfigured_region_is_four_boxes_in_one_row_and_a_select_region_button() {
    let h = window(Mode::Default, "t-capture", Vec2::new(950.0, 900.0));
    let card = h
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // The card that holds the region boxes: the card rectangle that contains the X box
            if let Shape::Rect(r) = s {
                return (r.fill == CARD_BG && r.stroke.width > 0.0).then_some(r.rect);
            }
            None
        })
        .filter(|c| c.contains(rect_of(&h, &make_id(&["tcaptureCustomRegion", "X"])).center()))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("no card around the region boxes");
    let content = card.shrink2(Vec2::new(17.0, 0.0));
    let width = (content.width() - 24.0) / 4.0;
    // 1. Four boxes, one row, equal columns, each with its label above
    let mut tops = Vec::new();
    // One labelled box per member, left to right
    for (i, (part, label)) in [
        ("X", "X:"),
        ("Y", "Y:"),
        ("Width", "Width:"),
        ("Height", "Height:"),
    ]
    .into_iter()
    .enumerate()
    {
        let frame = frame_of(&h, &make_id(&["tcaptureCustomRegion", part]));
        let column = content.left() - h.state().origin.x + i as f32 * (width + 8.0);
        assert!(
            (frame.left() - column).abs() <= 1.0 && (frame.width() - width).abs() <= 1.0,
            "{part}: box {frame:?} is not the column at x {column} of {width} px"
        );
        // The label sits at the box's left edge, its middle 15 px above the box top
        let (at, middle) =
            text_at(&h, label, 0.0).unwrap_or_else(|| panic!("no label {label:?} above the {part} box"));
        assert!(
            (at.x - frame.left()).abs() <= 1.0,
            "{label:?} at {at:?} against {frame:?}"
        );
        assert!(
            (frame.top() - middle - 15.0).abs() <= 1.0,
            "{label:?}: box top {} under middle {middle}",
            frame.top()
        );
        tops.push(frame.top());
    }
    assert!(
        tops.windows(2).all(|w| (w[0] - w[1]).abs() <= 0.5),
        "the boxes are not on one row: {tops:?}"
    );
    // 2. The button 8 px under the boxes, 34 px high, with an icon, disabled
    let id = make_id(&["control", "tcaptureCustomRegion", "select"]);
    let button = rect_of(&h, &id).translate(-h.state().origin.to_vec2());
    let boxes_bottom = frame_of(&h, &make_id(&["tcaptureCustomRegion", "X"])).bottom();
    assert!(
        (button.top() - boxes_bottom - 8.0).abs() <= 1.0,
        "button {button:?} under the boxes (bottom {boxes_bottom})"
    );
    assert_eq!(button.height(), 34.0, "{button:?}");
    assert!((130.0..=155.0).contains(&button.width()), "{button:?}");
    let icon = h.state().shapes.iter().any(|s| {
        // A textured 16 px rectangle inside the button
        if let Shape::Rect(r) = s {
            return r.brush.is_some()
                && (r.rect.width() - 16.0).abs() < 0.5
                && (button.translate(h.state().origin.to_vec2())).contains_rect(r.rect);
        }
        false
    });
    assert!(icon, "no 16 px icon inside the button {button:?}");
    let node = h.get_by(|n| n.author_id() == Some(id.as_str()));
    assert!(
        node.accesskit_node().is_disabled(),
        "the Select region… button is enabled"
    );
}

/// Covers: [UI-S-04-28] Task settings, Uploader filters page (old picture `s-set-02-upload-filters`, `$TS editors.tsx` `UploaderFiltersEditor`; measured on the
/// 950 x 720 picture): the editor is a column with 8 px between its parts - the list box, the row *Uploader:* and the row *Extensions:* (label column
/// 246 px, the box filling the rest to 17 px inside the card edge, 34 px high), the hint "Separate extensions with commas, for example: png, jpg,
/// jpeg" 8 px under the box (a 16 px line) and the buttons *Add*, *Update*, *Remove* (34 px high, text only, no icon) 8 px under the hint; the
/// label of the second row is centred on the box and its hint together.
#[test]
fn the_uploader_filters_are_two_rows_a_hint_and_three_text_buttons() {
    let h = window(Mode::Default, "t-upload-filters", Vec2::new(950.0, 720.0));
    let card = first_card(&h);
    let origin = h.state().origin;
    let uploader = frame_of(&h, &make_id(&["filter", "uploader"]));
    let extensions = frame_of(&h, &make_id(&["filter", "extensions"]));
    // 1. Both boxes: 246 px right of the content edge, ending 17 px inside the card, 34 px high, 8 px apart
    for (name, frame) in [("uploader", uploader), ("extensions", extensions)] {
        assert!(
            (frame.left() - (card.left() + 17.0 + 246.0)).abs() <= 1.0,
            "{name} box {frame:?} in card {card:?}"
        );
        assert!(
            (frame.right() - (card.right() - 17.0)).abs() <= 1.0,
            "{name} box {frame:?} in card {card:?}"
        );
        assert_eq!(frame.height(), 34.0, "{name} {frame:?}");
    }
    assert!(
        (extensions.top() - uploader.bottom() - 8.0).abs() <= 1.0,
        "{uploader:?} then {extensions:?}"
    );
    // 2. The first box is 8 px under the list box
    let list = rect_of(&h, &make_id(&["filter", "list"])).translate(-origin.to_vec2());
    assert!(
        (uploader.top() - list.bottom() - 8.0).abs() <= 1.5,
        "list {list:?} then {uploader:?}"
    );
    // 3. The hint under the second box (16 px line, 8 px gap), and the label centred on box and hint together
    let hint = "Separate extensions with commas, for example: png, jpg, jpeg";
    let (_, hint_middle) = text_at(&h, hint, 0.0).expect("no hint under the Extensions box");
    assert!(
        (hint_middle - extensions.bottom() - 16.0).abs() <= 1.0,
        "hint middle {hint_middle} under {extensions:?}"
    );
    let (_, label_middle) = text_at(&h, "Extensions:", 0.0).expect("no Extensions label");
    let group_middle = (extensions.top() + extensions.bottom() + 24.0) / 2.0;
    assert!(
        (label_middle - group_middle).abs() <= 1.5,
        "label middle {label_middle} against the group's {group_middle}"
    );
    // 4. Three text buttons 8 px under the hint's line, 34 px high, without an icon
    for (id, label) in [
        ("s-filter-add", "Add"),
        ("s-filter-update", "Update"),
        ("s-filter-remove", "Remove"),
    ] {
        let node = h.get_by(|n| n.author_id() == Some(id));
        assert_eq!(node.accesskit_node().label().as_deref(), Some(label), "{id}");
        let button = node.rect().translate(-origin.to_vec2());
        assert!(
            (button.top() - extensions.bottom() - 32.0).abs() <= 1.0,
            "{id} {button:?} under {extensions:?}"
        );
        assert_eq!(button.height(), 34.0, "{id} {button:?}");
        let icon = h.state().shapes.iter().any(|s| {
            // A textured 16 px rectangle inside the button
            if let Shape::Rect(r) = s {
                return r.brush.is_some()
                    && (r.rect.width() - 16.0).abs() < 0.5
                    && node.rect().contains_rect(r.rect);
            }
            false
        });
        assert!(!icon, "{id} has an icon");
    }
}

/// Covers: [UI-S-04-29] Task settings, Notifications page, *Custom sounds* card (`$TS control-view.tsx` `renderPath`: a mono text box of the `lg` width, 260 px, and a
/// small *Browse…* button, 28 px high, 8 px to its right, on a row with the label column): the row fits inside the card, so the page does not grow wider
/// than its window and the page's scroll bar keeps its handle.
#[test]
fn a_sound_row_is_a_260_px_box_and_a_small_browse_button_inside_the_card() {
    let h = window(Mode::Default, "t-general-notifications", Vec2::new(950.0, 1700.0));
    let card = h
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // The card that holds the first sound box: the smallest card rectangle around it
            if let Shape::Rect(r) = s {
                return (r.fill == CARD_BG && r.stroke.width > 0.0).then_some(r.rect);
            }
            None
        })
        .filter(|c| c.contains(rect_of(&h, &make_id(&["control", "tcustomCaptureSoundPath"])).center()))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("no card around the capture sound box");
    let origin = h.state().origin;
    let frame = frame_of(&h, &make_id(&["control", "tcustomCaptureSoundPath"]));
    // 1. A 260 px box in the control column, 246 px right of the content edge
    assert!(
        (frame.width() - 260.0).abs() <= 1.0,
        "the box is {} px wide",
        frame.width()
    );
    assert!(
        (frame.left() - (card.left() - origin.x + 17.0 + 246.0)).abs() <= 1.0,
        "{frame:?} in {card:?}"
    );
    // 2. The small button 8 px to its right, 28 px high, inside the card
    let id = make_id(&["control", "tcustomCaptureSoundPath", "browse"]);
    let node = h.get_by(|n| n.author_id() == Some(id.as_str()));
    let button = node.rect().translate(-origin.to_vec2());
    assert!(
        (button.left() - frame.right() - 8.0).abs() <= 1.0,
        "{button:?} next to {frame:?}"
    );
    assert_eq!(button.height(), 28.0, "{button:?}");
    assert!(
        button.right() <= card.right() - origin.x - 17.0 + 1.0,
        "{button:?} sticks out of {card:?}"
    );
}

/// The card titles of every page of the old Task window, in their order (`$TS task-pages.ts` `card(…)`, with the override card first on the five
/// pages that have one: its title is the text of its check box).
const OLD_CARDS: [(&str, &[&str]); 20] = [
    (
        "t-task",
        &[
            "Task",
            "After capture tasks",
            "After upload tasks",
            "Destinations",
            "Uploader accounts",
            "Screenshots folder",
        ],
    ),
    ("t-general", &["Override general settings", "Upload result"]),
    (
        "t-general-notifications",
        &["Sounds", "Toast notification", "Custom sounds"],
    ),
    (
        "t-image",
        &["Override image settings", "Image quality", "Automatic JPEG"],
    ),
    ("t-image-effects", &["Image effects"]),
    ("t-image-thumbnail", &["Thumbnail"]),
    (
        "t-capture",
        &[
            "Override capture settings",
            "Screenshots",
            "Preconfigured region",
            "Preconfigured window",
        ],
    ),
    (
        "t-capture-region",
        &["Selection", "Mouse actions", "Information and magnifier"],
    ),
    (
        "t-capture-screen-recorder",
        &["Recording", "Encoding and capture", "Camera overlay"],
    ),
    ("t-capture-ocr", &["Optical character recognition"]),
    ("t-upload", &["Override upload settings", "Upload"]),
    (
        "t-upload-file-naming",
        &["Name patterns", "Time zone", "URL replacement"],
    ),
    ("t-upload-clipboard", &["Clipboard content"]),
    ("t-upload-filters", &["Filters"]),
    ("t-tools", &["Override tools settings", "Screen color picker"]),
    ("t-tools-image-editor", &["General"]),
    ("t-tools-mouse-highlighter", &["Mouse highlighter"]),
    ("t-actions", &["Override actions", "Actions"]),
    ("t-watch-folders", &["Watch folders"]),
    (
        "t-advanced",
        &[
            "Override advanced settings",
            "General",
            "Capture",
            "Upload",
            "Upload text",
            "After upload",
            "Name pattern",
        ],
    ),
];

/// Covers: [UI-S-04-01] Task settings, the 20 pages of the workflow window (old pictures `s-set-02*`, `$TS task-pages.ts`): every page draws the card titles of the
/// old page, in the old order, each below the one before (the Task page's own title and the nav rows are left of or above the cards).
#[test]
fn every_page_of_the_task_window_draws_the_old_card_titles_in_order() {
    let mut missing: Vec<String> = Vec::new();
    // One page after the other
    for (page, titles) in OLD_CARDS {
        let h = window(Mode::Workflow, page, Vec2::new(950.0, 4000.0));
        let mut below = 56.0;
        // The titles one after the other, each found below the previous one
        for title in titles {
            let found = h.state().shapes.iter().find_map(|s| {
                // A text painted as the title in the page area, below the previous title
                if let Shape::Text(t) = s {
                    let at = (t.pos - h.state().origin).to_pos2();
                    return (t.galley.text() == *title && at.x >= 260.0 && at.y > below).then_some(at.y);
                }
                None
            });
            // A title that is not there, or not below the previous one, is a difference
            match found {
                Some(y) => below = y,
                None => missing.push(format!("{page}: {title:?} (after y {below})")),
            }
        }
    }
    assert!(
        missing.is_empty(),
        "{} old card title(s) not drawn in order:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

/// Covers: [UI-S-04-02] Task settings, the navigation (old pictures `s-set-02*`): the *Task* row is the first row of the column and is on screen on every page of
/// the 950 x 720 window, together with the page's own row.
#[test]
fn the_task_row_is_on_screen_on_every_page() {
    let mut hidden: Vec<String> = Vec::new();
    // One page after the other
    for (page, _) in OLD_CARDS {
        let h = window(Mode::Workflow, page, Vec2::new(950.0, 720.0));
        let row = rect_of(&h, "t-task");
        // The row must lie inside the window's content, under its top edge
        if row.top() < 8.0 || row.bottom() > 712.0 {
            hidden.push(format!("{page}: the Task row is at {row:?}"));
        }
    }
    assert!(
        hidden.is_empty(),
        "the Task row is off screen on:\n{}",
        hidden.join("\n")
    );
}

/// Covers: [UI-S-04-31] Task settings, Actions and Watch folders pages (old pictures `s-set-02-actions`, `s-set-02-watch-folders`, `$TS editors.tsx` `ListToolbar`): the list
/// buttons read *Add…*, *Edit…*, *Remove* (and *Duplicate* on the Actions page), not the longer names of the dialogs they open.
#[test]
fn the_list_buttons_of_the_actions_and_watch_folders_pages_read_add_edit_remove() {
    // 1. Each page with the ids of its buttons and what they say in the old window
    for (page, prefix, expected) in [
        (
            "t-actions",
            "program",
            vec![
                ("add", "Add…"),
                ("edit", "Edit…"),
                ("remove", "Remove"),
                ("duplicate", "Duplicate"),
            ],
        ),
        (
            "t-watch-folders",
            "watch",
            vec![("add", "Add…"), ("edit", "Edit…"), ("remove", "Remove")],
        ),
    ] {
        let h = window(Mode::Default, page, Vec2::new(950.0, 720.0));
        // 2. One button after the other
        for (name, label) in expected {
            let id = make_id(&[prefix, name]);
            let node = h.get_by(|n| n.author_id() == Some(id.as_str()));
            assert_eq!(
                node.accesskit_node().label().as_deref(),
                Some(label),
                "{page}: {id}"
            );
        }
    }
}

/// Covers: [UI-S-04-32] Task settings, Mouse highlighter page (old picture `s-set-02-tools-mouse-highlighter`, `$TS control-view.tsx` `renderColor`, measured on the
/// 950 x 720 picture): a colour with alpha is one row - the label in the label column (box 246 px right of the content edge), the colour picker (swatch,
/// hex, caret; 34 px high) and, 8 px to its right, the alpha spinner 72 px wide (`xs`); the spinners of the other rows are 110 px wide (`sm`).
#[test]
fn a_colour_with_alpha_is_one_row_with_a_72_px_alpha_spinner() {
    let h = window(
        Mode::Default,
        "t-tools-mouse-highlighter",
        Vec2::new(950.0, 900.0),
    );
    let card = first_card(&h);
    let picker = rect_of(&h, &make_id(&["control", "tprimaryColor"])).translate(-h.state().origin.to_vec2());
    let alpha = frame_of(&h, &make_id(&["tprimaryColor", "alpha"]));
    // 1. The picker starts in the control column and is 34 px high
    assert!(
        (picker.left() - (card.left() + 17.0 + 246.0)).abs() <= 1.0,
        "picker {picker:?} in card {card:?}"
    );
    assert_eq!(picker.height(), 34.0, "{picker:?}");
    // 2. The alpha spinner is on the same row, 8 px to the right, 72 px wide
    assert!(
        (alpha.center().y - picker.center().y).abs() <= 1.0,
        "alpha {alpha:?} beside {picker:?}"
    );
    assert!(
        (alpha.left() - picker.right() - 8.0).abs() <= 1.0,
        "alpha {alpha:?} beside {picker:?}"
    );
    assert!(
        (alpha.width() - 72.0).abs() <= 1.0,
        "the alpha spinner is {} px wide",
        alpha.width()
    );
    // 3. The label is in the label column, centred on the row
    let (at, middle) = text_at(&h, "Primary button color:", 0.0).expect("no label for the primary colour");
    assert!((at.x - (card.left() + 17.0)).abs() <= 1.0, "label at {at:?}");
    assert!(
        (middle - picker.center().y).abs() <= 1.5,
        "label middle {middle} against the row's {}",
        picker.center().y
    );
    // 4. The ripple spinner is 110 px wide
    let ripple = frame_of(&h, &make_id(&["control", "trippleSize"]));
    assert!(
        (ripple.width() - 110.0).abs() <= 1.0,
        "the ripple spinner is {} px wide",
        ripple.width()
    );
}

/// Covers: [UI-S-04-33] Task settings, *Add action* overlay (old picture `s-set-02a`, `$TS editors.tsx` `ProgramForm`; measured on the 520 x 590 picture): every box
/// has its label above it (box top 15 px under the label's middle), the boxes fill the card from 22 px inside its left edge to 22 px inside its right
/// edge (476 px), consecutive boxes are 72 px apart, and the *Arguments* box has the hint "Right-click to insert an input or output file token.
/// $input, $output" 6 px under it, which makes the next box 94 px (not 72) below the Arguments box.
#[test]
fn the_add_action_overlay_has_labels_above_full_width_boxes_and_the_arguments_hint() {
    let mut h = window(Mode::Default, "t-actions", Vec2::new(950.0, 900.0));
    // 1. The Add button opens the overlay
    h.get_by(|n| n.author_id() == Some("s-program-add")).click();
    h.run();
    h.run();
    let origin = h.state().origin;
    let card = rect_of(&h, "s-sset02a").translate(-origin.to_vec2());
    let boxes: Vec<(&str, &str)> = vec![
        ("name", "Name"),
        ("path", "File path"),
        ("args", "Arguments"),
        (
            "output",
            "Output file name extension (empty uses the same file name)",
        ),
        ("extensions", "Extension filter (example: jpg png mp4)"),
    ];
    let mut tops = Vec::new();
    // 2. One box after the other: its frame, and its label above
    for (name, label) in &boxes {
        let frame = frame_of(&h, &make_id(&["program", name]));
        assert!(
            (frame.left() - (card.left() + 22.0)).abs() <= 1.0,
            "{name}: box {frame:?} in card {card:?}"
        );
        assert!(
            (frame.right() - (card.right() - 22.0)).abs() <= 1.0,
            "{name}: box {frame:?} in card {card:?}"
        );
        let (at, middle) = text_at(&h, label, 0.0).unwrap_or_else(|| panic!("no label {label:?}"));
        assert!(
            (at.x - frame.left()).abs() <= 1.0,
            "{label:?} at {at:?} against {frame:?}"
        );
        assert!(
            (frame.top() - middle - 15.0).abs() <= 1.0,
            "{label:?}: box top {} under middle {middle}",
            frame.top()
        );
        tops.push(frame.top());
    }
    // 3. Name, File path and Arguments are 72 px apart; the hint under Arguments adds 22 px before the next box
    assert!(
        (tops[1] - tops[0] - 72.0).abs() <= 1.0 && (tops[2] - tops[1] - 72.0).abs() <= 1.0,
        "tops {tops:?}"
    );
    assert!(
        (tops[3] - tops[2] - 94.0).abs() <= 1.0,
        "the hint does not take 22 px: tops {tops:?}"
    );
    let hint = "Right-click to insert an input or output file token. $input, $output";
    let (_, hint_middle) = text_at(&h, hint, 0.0).expect("no hint under the Arguments box");
    let args = frame_of(&h, &make_id(&["program", "args"]));
    assert!(
        (hint_middle - args.bottom() - 14.0).abs() <= 1.5,
        "hint middle {hint_middle} under {args:?}"
    );
}

/// Covers: [UI-S-04-35] Task settings, *Notification buttons* overlay (old picture `s-set-02c`, 520 x 366, `$TS editors.tsx` `NotificationButtonsList`): the
/// rows carry the `$TS` words (Copy image, Edit image, Pin to screen, Upload), the list is 478 px wide and 149 high (4 rows 35 px apart) at 21 px from the
/// card's left edge, the toolbar sits 8 px under it with *Add…* 90 px, *Remove* 103 px and two 34 px square arrow buttons 8 px apart, there is no
/// text under the list (the subtitle says it already) and the subtitle wraps into two lines (card 366 high).
#[test]
fn the_notification_buttons_overlay_has_the_old_words_list_and_toolbar() {
    let mut h = window(Mode::Default, "t-general-notifications", Vec2::new(950.0, 900.0));
    // 1. Configure opens the overlay
    h.get_by(|n| n.author_id() == Some("s-toast-buttons-configure"))
        .click();
    h.run();
    h.run();
    let origin = h.state().origin;
    let card = rect_of(&h, "s-sset02c").translate(-origin.to_vec2());
    // 2. The card is two subtitle lines tall: 366 in the picture
    assert!((card.height() - 366.0).abs() <= 1.5, "card {card:?}");
    // 3. The words of the rows
    for (i, word) in ["Copy image", "Edit image", "Pin to screen", "Upload"]
        .iter()
        .enumerate()
    {
        let row = frame_text(&h, &make_id(&["toast", "button", &i.to_string()]));
        assert_eq!(row, *word, "row {i}");
    }
    // 4. The list box
    let list = rect_of(&h, "s-toast-buttons-list").translate(-origin.to_vec2());
    assert!(
        (list.left() - (card.left() + 21.0)).abs() <= 1.0 && (list.width() - 478.0).abs() <= 1.5,
        "list {list:?} card {card:?}"
    );
    assert!((list.height() - 149.0).abs() <= 2.0, "list {list:?}");
    // 5. The toolbar: 8 px under the list, 34 px high, the buttons 8 px apart
    let sizes = [("add", 90.0), ("remove", 103.0), ("up", 34.0), ("down", 34.0)];
    let mut left = list.left();
    // Each button starts where the previous ended plus the gap
    for (name, width) in sizes {
        let b = rect_of(&h, &make_id(&["toast-buttons", name])).translate(-origin.to_vec2());
        assert!(
            (b.top() - list.bottom() - 8.0).abs() <= 1.5 && (b.height() - 34.0).abs() <= 1.0,
            "{name}: {b:?} under {list:?}"
        );
        assert!(
            (b.left() - left).abs() <= 1.5 && (b.width() - width).abs() <= 2.0,
            "{name}: {b:?}, expected left {left} width {width}"
        );
        left = b.right() + 8.0;
    }
    // 6. The words of the two move buttons are not drawn
    assert!(
        text_at(&h, "Move up", 0.0).is_none() && text_at(&h, "Move down", 0.0).is_none(),
        "the move buttons carry text"
    );
    // 7. The subtitle is not repeated under the list
    let subtitle = "Choose the actions shown at the bottom of after-capture notifications.";
    assert_eq!(
        h.query_all_by_label(subtitle).count(),
        1,
        "the subtitle is drawn twice"
    );
}

/// The painted text of the node `id` (a list row).
fn frame_text(h: &Harness<'_, Rig>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

/// Covers: [UI-S-04-36] Task settings, *Customize Toolbar* overlay (old picture `s-set-02d`, 760 x 538, `$TS toolbar-customization.tsx`): the list is an inset box
/// 340 px high from 122 px under the card's top, rows 35 px apart; a row has the accent icon at 37, the name at 65, the 100 x 28 hotkey box at 226, then 28 px
/// ghost arrow buttons (up, down, begin group) 12 px apart and the 34 px switch whose label is not drawn (the picture has no *Show / Hide* text).
#[test]
fn the_customize_toolbar_overlay_has_the_old_list_rows_and_no_switch_text() {
    let mut h = window(Mode::Default, "t-tools-image-editor", Vec2::new(950.0, 900.0));
    // 1. Customize toolbar opens the overlay
    h.get_by(|n| n.author_id() == Some("s-control-ttoolbaritems"))
        .click();
    h.run();
    h.run();
    // The pointer that pressed the button leaves, so that no box is drawn under it
    h.hover_at(egui::Pos2::new(2.0, 2.0));
    h.run();
    let origin = h.state().origin;
    let card = rect_of(&h, "s-ed-08").translate(-origin.to_vec2());
    assert!(
        (card.width() - 760.0).abs() <= 1.0 && (card.height() - 538.0).abs() <= 2.0,
        "card {card:?}"
    );
    // 2. The rows: the first two, their hotkey boxes and what follows on the same line
    let at = |id: &str| rect_of(&h, id).translate(-origin.to_vec2());
    let frame = |id: &str| frame_of(&h, id);
    let (first, second) = (frame("tbc-hotkey-File"), frame("tbc-hotkey-Select"));
    assert!(
        (first.left() - (card.left() + 226.0)).abs() <= 1.5,
        "hotkey {first:?} card {card:?}"
    );
    assert!(
        (first.width() - 100.0).abs() <= 1.0 && (first.height() - 28.0).abs() <= 1.0,
        "hotkey {first:?}"
    );
    assert!(
        (first.top() - (card.top() + 130.0)).abs() <= 1.5,
        "first row {first:?} card {card:?}"
    );
    assert!(
        (second.top() - first.top() - 35.0).abs() <= 1.0,
        "row pitch {first:?} {second:?}"
    );
    // 3. The three arrow buttons are 28 px squares 12 px apart; the switch follows 12 px after the last
    let (up, down, group) = (at("tbc-up-Select"), at("tbc-down-Select"), at("tbc-group-Select"));
    // Every one of the three is a 28 px square
    for (name, b) in [("up", up), ("down", down), ("group", group)] {
        assert!(
            (b.width() - 28.0).abs() <= 1.0 && (b.height() - 28.0).abs() <= 1.0,
            "{name} {b:?}"
        );
    }
    assert!(
        (down.left() - up.right() - 12.0).abs() <= 1.5 && (group.left() - down.right() - 12.0).abs() <= 1.5,
        "{up:?} {down:?} {group:?}"
    );
    let switch = at("tbc-visible-Select");
    assert!(
        (switch.left() - group.right() - 12.0).abs() <= 1.5 && (switch.width() - 34.0).abs() <= 1.0,
        "switch {switch:?} after {group:?}"
    );
    assert!(
        (switch.left() - (card.left() + 675.0)).abs() <= 1.5,
        "switch {switch:?} card {card:?}"
    );
    // 4. The switch carries no text
    assert!(
        text_at(&h, "Show / Hide", 0.0).is_none(),
        "the switch draws its label"
    );
}
