//! F3: the shared controls have the size, spacing and look of the Electron ones (`$TS` kit CSS, `docs/design/v2/sharex-design.html`).
//!
//! Every expected number below is the value of the `$TS` kit CSS (`packages/ui-dom/src/theme/generated/kit-css.ts`, the same text
//! as `sharex-design.html`), written out by hand: `.check` 18 px line, `.check .box` 16 px, `.card` gap 12 px, radius 8 px,
//! padding 16 px, `.input`/`.select`/`.num` min-height 34 px with the text centred (`align-items: center`) on
//! `--sx-color-control-bg`, `.num .spin` inside the frame, `.tree .ti` 34 px high, `.ti.child` 30 px high with a 22 px margin,
//! `.tree` gap 1 px. The widgets are drawn in an offscreen egui frame; what they painted is read from the shapes of that frame
//! (the harness has no renderer, so there are no pixels) and their positions from the AccessKit nodes. The tests that pass today
//! (a 16 px box, a 34 px select and button, an icon in a navigation row) are the controls: they show the measuring is right.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Color32, Rect, Shape, Ui, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::collections::BTreeMap;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::widgets::{
    BigButtonSpec, ButtonVariant, CardActionSpec, ColorInputSpec, ListItem, ListRow, MenuEntry, MenuItem,
    MenuKind, NumberFieldSpec, Pane, SelectOption, SelectSpec, SettingsNavSpec, SliderSpec, StatusKind,
    TextAreaSpec, TextFieldSpec, TextKind, ToggleKind, ToolPart, ToolSpec, TreeNode, badge_accent,
    badge_outline, badge_success, banner, big_button, button, capsule, capsule_icon, card, card_action,
    card_padded, card_row, classic_scroll_area, color_input, drop_zone, field, flush_mono_list_box,
    inset_filling_list_box, kv_grid, list_box, menu_list, mono_box, number_field, progress_bar, select,
    settings_nav, settings_navigation, settings_page, slider, status_bar, status_bar_icon, switch_row,
    text_area, text_area_filling, text_area_short, text_field, text_field_mono, toggle, tool_frame, tree,
};

/// `--sx-accent` of the default accent, dark theme.
const ACCENT: Color32 = Color32::from_rgb(0x09, 0xAA, 0xFF);
/// `--sx-accent-fg`: the ink on the accent (the tick of a checked box).
const ACCENT_INK: Color32 = Color32::from_rgb(0x12, 0x18, 0x1F);
/// `--sx-color-control-bg`, dark theme: the background of `.input`, `.select`, `.num` and an unchecked `.box`.
const CONTROL_BG: Color32 = Color32::from_rgb(0x24, 0x25, 0x2B);
/// `--sx-color-control-border`, dark theme: the frame of `.input`, `.select`, `.num`, `.btn`.
const CONTROL_BORDER: Color32 = Color32::from_rgb(0x34, 0x35, 0x3D);
/// `--sx-color-bg-card`, dark theme.
const CARD_BG: Color32 = Color32::from_rgb(0x1F, 0x20, 0x25);

/// What one frame of a test drew.
#[derive(Default)]
struct Seen {
    /// The shapes of the root layer, nested `Shape::Vec`s flattened.
    shapes: Vec<Shape>,
    /// The rectangles the drawing closure asked to remember, by name.
    rects: BTreeMap<&'static str, Rect>,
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

/// Draws `build` in a 500 x 400 window with the dark theme and the icons, and keeps what it painted.
fn draw<F>(mut build: F) -> Harness<'static, Seen>
where
    F: FnMut(&mut Ui, &Theme, &mut Seen) + 'static,
{
    let mut harness = Harness::builder()
        .with_size(Vec2::new(500.0, 400.0))
        .build_ui_state(
            move |ui, seen: &mut Seen| {
                // The theme, the icons and the fonts, as the shell sets them once
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                fonts::install(ui.ctx());
                seen.rects.clear();
                build(ui, &theme, seen);
                // The shapes are handed over at the end of the pass, so read them before the frame ends
                let layer = ui.layer_id();
                let mut shapes = Vec::new();
                ui.ctx().graphics(|g| {
                    // Only the layer of the root ui holds the widgets of these tests
                    if let Some(list) = g.get(layer) {
                        list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                    }
                });
                seen.shapes = shapes;
            },
            Seen::default(),
        );
    // Two runs so the icon images are loaded and painted
    harness.run();
    harness.run();
    harness
}

/// The rectangles painted with a 1 px frame of `colour` (a field or a button at rest).
fn frames_of(seen: &Seen, colour: Color32) -> Vec<Rect> {
    seen.shapes
        .iter()
        .filter_map(|s| {
            // Only rectangles carry a frame of this colour
            if let Shape::Rect(r) = s {
                return (r.stroke.width > 0.0 && r.stroke.color == colour).then_some(r.rect);
            }
            None
        })
        .collect()
}

/// The fill of the filled rectangle painted at `rect` (no stroke needed).
fn fill_of(seen: &Seen, rect: Rect) -> Color32 {
    seen.shapes
        .iter()
        .find_map(|s| {
            // The first rectangle with exactly this area
            if let Shape::Rect(r) = s {
                return (r.rect == rect && r.fill != Color32::TRANSPARENT).then_some(r.fill);
            }
            None
        })
        .unwrap_or(Color32::TRANSPARENT)
}

/// The fill of the rectangle painted at `rect`.
fn fill_at(seen: &Seen, rect: Rect) -> Color32 {
    seen.shapes
        .iter()
        .find_map(|s| {
            // The same rectangle, with a stroke (the frame, not its focus ring)
            if let Shape::Rect(r) = s {
                return (r.rect == rect && r.stroke.width > 0.0).then_some(r.fill);
            }
            None
        })
        .expect("a frame was painted at the rectangle")
}

/// The text painted as `text`: its first line's vertical centre.
fn text_centre_y(seen: &Seen, text: &str) -> f32 {
    seen.shapes
        .iter()
        .find_map(|s| {
            // The shape whose laid-out text is the one asked for
            if let Shape::Text(t) = s {
                return (t.galley.text() == text).then(|| t.pos.y + t.galley.rect.center().y);
            }
            None
        })
        .expect("the text was painted")
}

/// The 16 px square the checkbox box was painted as (a rectangle of that size without a texture) with its fill.
fn find_box(seen: &Seen, fill: Color32) -> Option<(Rect, egui::epaint::RectShape)> {
    seen.shapes.iter().find_map(|s| {
        // A 16 x 16 plain rectangle of the fill colour
        if let Shape::Rect(r) = s {
            let square = (r.rect.width() - 16.0).abs() < 0.5 && (r.rect.height() - 16.0).abs() < 0.5;
            return (square && r.brush.is_none() && r.fill == fill).then(|| (r.rect, r.clone()));
        }
        None
    })
}

/// The 16 px square a checked box was painted as: a mesh (the accent gradient of `.check.on .box`) whose opaque vertices run
/// from the accent to a darker end colour. Returns the 16 px square centred on the mesh.
fn find_gradient_box(seen: &Seen) -> Option<Rect> {
    seen.shapes.iter().find_map(|s| {
        // Only meshes can carry a gradient
        let Shape::Mesh(mesh) = s else { return None };
        let bounds = Rect::from_points(&mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>());
        // egui's feathered edge adds about a pixel around the 16 px box
        let square = (bounds.width() - 16.0).abs() <= 1.5 && (bounds.height() - 16.0).abs() <= 1.5;
        let opaque: Vec<Color32> = mesh
            .vertices
            .iter()
            .map(|v| v.color)
            .filter(|c| c.a() == 255)
            .collect();
        // One end is the accent, the other a darker blue (smaller green)
        let near = |a: Color32, b: Color32| a.g().abs_diff(b.g()) <= 4 && a.b().abs_diff(b.b()) <= 4;
        let from_accent = opaque.iter().any(|c| near(*c, ACCENT));
        let to_darker = opaque.iter().any(|c| c.g() + 8 < ACCENT.g());
        (square && from_accent && to_darker)
            .then(|| Rect::from_center_size(bounds.center(), egui::Vec2::splat(16.0)))
    })
}

/// The rectangles among the shapes of a frame.
fn rects_of(seen: &Seen) -> Vec<&egui::epaint::RectShape> {
    seen.shapes
        .iter()
        .filter_map(|s| {
            // Only rectangles
            let Shape::Rect(r) = s else { return None };
            Some(r)
        })
        .collect()
}

/// The meshes (gradients) among the shapes of a frame.
fn meshes_of(seen: &Seen) -> Vec<&std::sync::Arc<egui::epaint::Mesh>> {
    seen.shapes
        .iter()
        .filter_map(|s| {
            // Only meshes
            let Shape::Mesh(m) = s else { return None };
            Some(m)
        })
        .collect()
}

/// The circles among the shapes of a frame.
fn circles_of(seen: &Seen) -> Vec<&egui::epaint::CircleShape> {
    seen.shapes
        .iter()
        .filter_map(|s| {
            // Only circles
            let Shape::Circle(c) = s else { return None };
            Some(c)
        })
        .collect()
}

/// The bounds and the colour of a shape that can be a tick: an icon image, a line, a polyline or a mesh. A dot is not one.
fn tick_like(shape: &Shape) -> Option<(Rect, Color32)> {
    // One arm per kind of shape a tick can be painted with; filled circles and plain boxes are not ticks
    match shape {
        Shape::Rect(r) if r.brush.is_some() => Some((r.rect, r.fill)),
        Shape::LineSegment { points, stroke } => {
            Some((Rect::from_two_pos(points[0], points[1]), stroke.color))
        }
        // A polyline is a tick when its stroke is a plain colour (a gradient stroke has none to compare)
        Shape::Path(p) => match &p.stroke.color {
            egui::epaint::ColorMode::Solid(colour) => Some((Rect::from_points(&p.points), *colour)),
            egui::epaint::ColorMode::UV(_) => None,
        },
        Shape::Mesh(m) => m.vertices.first().map(|v| {
            (
                Rect::from_points(&m.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()),
                v.color,
            )
        }),
        Shape::Noop
        | Shape::Vec(_)
        | Shape::Circle(_)
        | Shape::Ellipse(_)
        | Shape::Band(_)
        | Shape::Rect(_)
        | Shape::Text(_)
        | Shape::QuadraticBezier(_)
        | Shape::CubicBezier(_)
        | Shape::Callback(_) => None,
    }
}

/// Draws one checkbox labelled "Quick capture" (on or off) and returns the frame and the rectangle of the row.
fn checkbox(on: bool) -> Harness<'static, Seen> {
    draw(move |ui, theme, seen| {
        let mut value = on;
        let response = toggle(
            ui,
            theme,
            "s-cb",
            "Quick capture",
            &mut value,
            ToggleKind::Checkbox,
            true,
        );
        seen.rects.insert("row", response.rect);
    })
}

/// Covers: [F3][F-UI-19] `.check.on .box .ic`: a checked box shows the tick icon in `--sx-accent-fg`, not a filled dot.
///
/// Today the box gets a filled circle of radius 5 in the accent ink (a dark disc on blue); the Electron box holds the lucide
/// check, 12 px, stroke 3, in the same ink.
#[test]
fn a_checked_checkbox_paints_a_tick_in_the_accent_ink_and_no_dot() {
    let harness = checkbox(true);
    let seen = harness.state();
    // 1. The box: the 16 px square filled with the accent gradient
    let box_rect =
        find_gradient_box(seen).expect("a checked box is 16 x 16 and filled with the accent gradient");
    // 2. No filled dot inside it
    let dots: Vec<String> = seen
        .shapes
        .iter()
        .filter_map(|s| {
            // Circles whose centre is inside the box
            if let Shape::Circle(c) = s {
                return box_rect.contains(c.center).then(|| {
                    format!(
                        "circle centre {:?} radius {} fill {:?}",
                        c.center, c.radius, c.fill
                    )
                });
            }
            None
        })
        .collect();
    assert!(
        dots.is_empty(),
        "the checked box {box_rect:?} holds a dot instead of a tick: {dots:?}"
    );
    // 3. A tick-like shape in the ink colour fits inside the box and is a visible size (the icon is 12 px)
    let ticks: Vec<(Rect, Color32)> = seen
        .shapes
        .iter()
        .filter_map(tick_like)
        .filter(|(bounds, colour)| *colour == ACCENT_INK && box_rect.expand(0.5).contains_rect(*bounds))
        .collect();
    assert!(
        ticks
            .iter()
            .any(|(bounds, _)| bounds.width() >= 8.0 && bounds.height() >= 8.0),
        "no tick of 8 px or more in the ink {ACCENT_INK:?} inside the box {box_rect:?}; tick-like shapes in it: {ticks:?}"
    );
}

/// Covers: [F3][F-UI-19] `.check.on .box { border-color: transparent }`: a checked box is the accent right to its edge, no ring.
///
/// Today the box has a 1 px stroke of a darker blue (`#055D8C`, 55 % alpha) around the fill, which reads as a dark ring.
#[test]
fn a_checked_checkbox_has_no_ring_around_the_accent_fill() {
    let harness = checkbox(true);
    let seen = harness.state();
    let box_rect =
        find_gradient_box(seen).expect("a checked box is 16 x 16 and filled with the accent gradient");
    // The border is invisible: no rectangle of the box's size is stroked with a visible colour
    let ringed: Vec<String> = rects_of(seen)
        .into_iter()
        // Only a rectangle of the box's size and place with a visible stroke counts
        .filter(|r| {
            (r.rect.width() - 16.0).abs() < 0.5
                && r.rect.center().distance(box_rect.center()) < 0.5
                && r.stroke.width > 0.0
                && r.stroke.color.a() > 0
        })
        .map(|r| format!("{} px stroke of {:?}", r.stroke.width, r.stroke.color))
        .collect();
    assert!(
        ringed.is_empty(),
        "the checked box {box_rect:?} is ringed by {ringed:?}"
    );
}

/// Covers: [F3][F-UI-19] `.check .box`: an unchecked box is a 16 px square on `--sx-color-control-bg` with nothing inside it.
///
/// Control: this holds today, so a red tick test is about the tick and not about where the box is looked for.
#[test]
fn an_unchecked_checkbox_is_a_16_px_empty_box() {
    let harness = checkbox(false);
    let seen = harness.state();
    // The box: 16 x 16 on the control background
    let (box_rect, _) =
        find_box(seen, CONTROL_BG).expect("an unchecked box is 16 x 16 on the control background");
    // Nothing is painted inside it: no dot of any colour and no tick
    let marks = seen
        .shapes
        .iter()
        .filter(|s| {
            // A circle centred in the box, or an icon-like shape that fits into it
            if let Shape::Circle(c) = s {
                return box_rect.contains(c.center) && c.fill.a() > 0;
            }
            tick_like(s).is_some_and(|(bounds, _)| box_rect.expand(0.5).contains_rect(bounds))
        })
        .count();
    assert_eq!(marks, 0, "an unchecked box {box_rect:?} holds {marks} mark(s)");
}

/// Covers: [F3][F-UI-19] `.check { line-height: 18px }`: a checkbox row is 18 px high.
///
/// Today the row is 34 px (`H_MD`), so rows of a list are 42 px apart where Electron has 26 or 30.
#[test]
fn a_checkbox_row_is_18_px_high() {
    let harness = checkbox(true);
    let row = harness.state().rects["row"];
    assert_eq!(row.height(), 18.0, "the checkbox row {row:?}");
}

/// Covers: [F3][F-UI-19] `.card { gap: 12px }`: the rows of a card are 12 px apart (a check row 18 px high: 30 px apart).
#[test]
fn a_card_keeps_its_rows_12_px_apart() {
    let harness = draw(|ui, theme, seen| {
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            // Three rows, as the "Sounds" card of the notifications page
            for (name, id) in [("row0", "s-a"), ("row1", "s-b"), ("row2", "s-c")] {
                let mut value = true;
                let response = toggle(
                    ui,
                    theme,
                    id,
                    "Play sound",
                    &mut value,
                    ToggleKind::Checkbox,
                    true,
                );
                seen.rects.insert(name, response.rect);
            }
        });
    });
    let rects = &harness.state().rects;
    // The empty space between each row and the next one
    let gaps = [
        rects["row1"].top() - rects["row0"].bottom(),
        rects["row2"].top() - rects["row1"].bottom(),
    ];
    assert_eq!(gaps, [12.0, 12.0], "gaps between the rows {rects:?}");
}

/// Covers: [F3][F-UI-19] `.card { border-radius: var(--sx-radius-md); padding: 16px }`: an 8 px corner and 16 px of padding.
///
/// Today the corner radius is `RADIUS_LG` (12 px); the padding is right.
#[test]
fn a_card_has_16_px_of_padding_and_8_px_corners() {
    let harness = draw(|ui, theme, seen| {
        let shown = card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            let mut value = true;
            let response = toggle(
                ui,
                theme,
                "s-a",
                "Play sound",
                &mut value,
                ToggleKind::Checkbox,
                true,
            );
            seen.rects.insert("row", response.rect);
        });
        seen.rects.insert("card", shown.response.rect);
    });
    let seen = harness.state();
    let (card_rect, row) = (seen.rects["card"], seen.rects["row"]);
    // 1 px border + 16 px padding between the card's edge and its content
    assert_eq!(
        row.left() - card_rect.left(),
        17.0,
        "content {row:?} in card {card_rect:?}"
    );
    // The painted card: its fill is `--sx-color-bg-card`; its corners are 8 px
    let radius = seen
        .shapes
        .iter()
        .find_map(|s| {
            // The rectangle painted at the card's rectangle with the card colour
            if let Shape::Rect(r) = s {
                return (r.rect == card_rect && r.fill == CARD_BG).then_some(r.corner_radius);
            }
            None
        })
        .expect("the card was painted");
    assert_eq!(
        [radius.nw, radius.ne, radius.sw, radius.se],
        [8, 8, 8, 8],
        "corner radii of the card"
    );
}

/// Draws one text field holding "abc" (width 260) and returns the harness.
fn text_box() -> Harness<'static, Seen> {
    draw(|ui, theme, _| {
        let spec = TextFieldSpec {
            id: "s-t",
            label: "Window title",
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 260.0,
        };
        let mut text = String::from("abc");
        text_field(ui, theme, &spec, &mut text);
    })
}

/// Covers: [F3][F-WIDGETS-TEXTFIELD] `.input { min-height: 34px }`: the frame of a text field is 34 px high.
///
/// Today it is 44 px: a 34 px edit plus 2 * 4 px margin plus the border.
#[test]
fn a_text_field_is_34_px_high() {
    let harness = text_box();
    // The frame is the only rectangle with the control border
    let frames = frames_of(harness.state(), CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the field: {frames:?}");
    assert_eq!(frames[0].height(), 34.0, "the field frame {:?}", frames[0]);
}

/// Covers: [F3][F-WIDGETS-TEXTFIELD] `.input { align-items: center }`: the text is centred vertically in the frame, within 1 px.
///
/// Today the text sits at the top of the frame.
#[test]
fn a_text_field_centres_its_text() {
    let harness = text_box();
    let seen = harness.state();
    let frames = frames_of(seen, CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the field: {frames:?}");
    // Distance of the text's middle from the frame's middle
    let offset = text_centre_y(seen, "abc") - frames[0].center().y;
    assert!(
        offset.abs() <= 1.0,
        "the text is {offset} px off the centre of the frame {:?}",
        frames[0]
    );
}

/// Draws one number field (value 3, width 120) and returns the harness.
fn number_box() -> Harness<'static, Seen> {
    draw(|ui, theme, _| {
        let spec = NumberFieldSpec {
            id: "s-n",
            label: "Duration (seconds):",
            min: 0.0,
            max: 10.0,
            step: 1.0,
            enabled: true,
            width: 120.0,
            suffix: None,
        };
        let mut value = 3.0;
        number_field(ui, theme, &spec, &mut value);
    })
}

/// Covers: [F3][F-WIDGETS-NUMBER] `.num { min-height: 34px }`: the frame of a number field is 34 px high.
///
/// Today it is 44 px, like the text field.
#[test]
fn a_number_field_is_34_px_high() {
    let harness = number_box();
    // The frame is the only rectangle with the control border (the spinner buttons have none)
    let frames = frames_of(harness.state(), CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the field: {frames:?}");
    assert_eq!(frames[0].height(), 34.0, "the number frame {:?}", frames[0]);
}

/// Covers: [F3][F-WIDGETS-NUMBER] `.num { align-items: center }`: the number is centred vertically in the frame, within 1 px.
///
/// Today the number sits at the top of the frame.
#[test]
fn a_number_field_centres_its_number() {
    let harness = number_box();
    let seen = harness.state();
    let frames = frames_of(seen, CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the field: {frames:?}");
    // Distance of the number's middle from the frame's middle
    let offset = text_centre_y(seen, "3") - frames[0].center().y;
    assert!(
        offset.abs() <= 1.0,
        "the number is {offset} px off the centre of the frame {:?}",
        frames[0]
    );
}

/// Covers: [F3][F-WIDGETS-NUMBER] `.num .spin`: the up and down arrows are a column inside the frame, at its right edge.
///
/// Today they float 8 px to the right of the frame, outside it.
#[test]
fn a_number_fields_spin_buttons_sit_inside_its_frame() {
    let harness = number_box();
    let frames = frames_of(harness.state(), CONTROL_BORDER);
    let frame = frames[0];
    let up = harness.get_by(|n| n.author_id() == Some("s-n-up")).rect();
    let down = harness.get_by(|n| n.author_id() == Some("s-n-down")).rect();
    // Both buttons are inside the frame, within the 22 px column at its right edge (2 px of slack for rounding)
    for (name, button) in [("up", up), ("down", down)] {
        assert!(
            frame.contains_rect(button) && button.left() >= frame.right() - 24.0,
            "the {name} button {button:?} is not in the right 24 px of the frame {frame:?}"
        );
    }
    // And stacked: up above down
    assert!(
        up.bottom() <= down.top() + 0.5,
        "up {up:?} and down {down:?} are not stacked"
    );
}

/// Covers: [F3][F-WIDGETS-TEXTFIELD][F-WIDGETS-NUMBER][F-WIDGETS-SELECT] `.input`, `.select`, `.num` are on
/// `--sx-color-control-bg` (`#24252B` dark), a step lighter than the card they sit in.
///
/// Today the three frames are filled with `bg_inset` (`#101114`), nearly black.
#[test]
fn field_frames_are_filled_with_the_control_background() {
    let harness = draw(|ui, theme, _| {
        // 1. A text field
        let text_spec = TextFieldSpec {
            id: "s-t",
            label: "Title",
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 200.0,
        };
        let mut text = String::from("abc");
        text_field(ui, theme, &text_spec, &mut text);
        // 2. A number field
        let number_spec = NumberFieldSpec {
            id: "s-n",
            label: "Duration",
            min: 0.0,
            max: 10.0,
            step: 1.0,
            enabled: true,
            width: 120.0,
            suffix: None,
        };
        let mut value = 3.0;
        number_field(ui, theme, &number_spec, &mut value);
        // 3. A select
        let options = [SelectOption {
            label: "Bottom Right",
            enabled: true,
        }];
        let select_spec = SelectSpec {
            id: "s-s",
            label: "Placement",
            options: &options,
            placeholder: "",
            enabled: true,
            width: 200.0,
        };
        let mut chosen = Some(0);
        select(ui, theme, &select_spec, &mut chosen);
    });
    let seen = harness.state();
    // The three frames, top to bottom: text, number, select
    let mut frames = frames_of(seen, CONTROL_BORDER);
    frames.sort_by(|a, b| a.top().total_cmp(&b.top()));
    assert_eq!(frames.len(), 3, "frames of the three fields: {frames:?}");
    let fills: Vec<Color32> = frames.iter().map(|f| fill_at(seen, *f)).collect();
    assert_eq!(
        fills, [CONTROL_BG; 3],
        "fills of the text, number and select frames"
    );
}

/// Covers: [F3][F-WIDGETS-SELECT] `.select { min-height: 34px }` and `.btn { height: 34px }`, text centred.
///
/// Control: both hold today. The select is the one field already right, so a red field test is about the field.
#[test]
fn a_select_and_a_button_are_34_px_high_with_their_text_centred() {
    let harness = draw(|ui, theme, seen| {
        let options = [SelectOption {
            label: "Bottom Right",
            enabled: true,
        }];
        let spec = SelectSpec {
            id: "s-s",
            label: "Placement",
            options: &options,
            placeholder: "",
            enabled: true,
            width: 260.0,
        };
        let mut chosen = Some(0);
        let picked = ui.scope(|ui| {
            select(ui, theme, &spec, &mut chosen);
        });
        seen.rects.insert("select", picked.response.rect);
        let pressed = button(ui, theme, "s-b", "Pause", ButtonVariant::Default, false, true);
        seen.rects.insert("button", pressed.rect);
    });
    let seen = harness.state();
    // Heights of the two frames
    let (select_rect, button_rect) = (seen.rects["select"], seen.rects["button"]);
    assert_eq!(select_rect.height(), 34.0, "the select {select_rect:?}");
    assert_eq!(button_rect.height(), 34.0, "the button {button_rect:?}");
    // Their texts are centred, within 1 px
    for (text, frame) in [("Bottom Right", select_rect), ("Pause", button_rect)] {
        let offset = text_centre_y(seen, text) - frame.center().y;
        assert!(
            offset.abs() <= 1.0,
            "{text:?} is {offset} px off the centre of {frame:?}"
        );
    }
}

/// The navigation of the settings window over two parents with children, `n` selected; ids are the node ids.
fn navigation(icon: Option<Icon>) -> Harness<'static, Seen> {
    // A leaf node that carries the icon under test (or none)
    let leaf = |id: &str, label: &str| {
        let mut node = TreeNode::leaf(id, label);
        node.icon = icon;
        node
    };
    // Task, General > Notifications, Image > Effects, Thumbnail: the shape of the task settings tree
    let nodes = vec![
        leaf("a", "Task"),
        TreeNode {
            children: vec![leaf("n", "Notifications")],
            ..leaf("g", "General")
        },
        TreeNode {
            children: vec![leaf("e", "Effects"), leaf("t", "Thumbnail")],
            ..leaf("i", "Image")
        },
    ];
    draw(move |ui, theme, _| {
        let spec = SettingsNavSpec {
            id: "s-nav",
            search_label: "Search settings",
            tree_label: "Pages",
        };
        settings_navigation(ui, theme, &spec, &nodes, Some("n"));
    })
}

/// Covers: [F3][F-WIDGETS-SETTINGS-NAV] `.tree .ti { height: 34px }`, `.ti.child { height: 30px; margin-left: 22px }`,
/// `.tree { gap: 1px }`: rows 34 and 30 px high, 1 px apart, children indented 22 px.
///
/// Today every row is 28 px high, rows are 8 px apart (16 px after a parent's children) and children are indented 18 px.
#[test]
fn settings_navigation_rows_have_the_electron_heights_gaps_and_indent() {
    let harness = navigation(None);
    // The rows top to bottom with the height and the indent the CSS gives them
    let rows = [
        ("a", 34.0, 0.0),
        ("g", 34.0, 0.0),
        ("n", 30.0, 22.0),
        ("i", 34.0, 0.0),
        ("e", 30.0, 22.0),
        ("t", 30.0, 22.0),
    ];
    let rects: Vec<Rect> = rows
        .iter()
        .map(|(id, _, _)| harness.get_by(|n| n.author_id() == Some(*id)).rect())
        .collect();
    let mut wrong = Vec::new();
    // One entry per row for a wrong height or indent, one per pair for a wrong gap
    for (index, (id, height, indent)) in rows.iter().enumerate() {
        // The indent is measured from the first row, which is not indented
        let left = rects[index].left() - rects[0].left();
        // Wrong height
        if rects[index].height() != *height {
            wrong.push(format!("{id}: height {} (want {height})", rects[index].height()));
        }
        // Wrong indent
        if left != *indent {
            wrong.push(format!("{id}: indent {left} (want {indent})"));
        }
        // The gap to the row above (the first row has none)
        if index > 0 {
            let gap = rects[index].top() - rects[index - 1].bottom();
            // Wrong gap
            if gap != 1.0 {
                wrong.push(format!("{id}: {gap} px below the row above (want 1)"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "navigation rows differ from the kit: {wrong:#?}"
    );
}

/// Covers: [F3][F-WIDGETS-SETTINGS-NAV] `.tree .ti .ic`: a navigation row whose node has an icon paints a 16 px icon in the row.
///
/// Control: holds today. The kit already draws icons, so a red feature test (the pages pass no icon) is about the pages.
#[test]
fn a_navigation_row_with_an_icon_paints_it_inside_the_row() {
    let harness = navigation(Some(Icon::Settings));
    let seen = harness.state();
    let row = harness.get_by(|n| n.author_id() == Some("a")).rect();
    // An icon image of 16 px inside the row, left of the middle
    let icons: Vec<Rect> = seen
        .shapes
        .iter()
        .filter_map(|s| {
            // Icons are textured rectangles
            if let Shape::Rect(r) = s {
                return (r.brush.is_some()
                    && row.contains_rect(r.rect)
                    && r.rect.center().x < row.center().x)
                    .then_some(r.rect);
            }
            None
        })
        .collect();
    assert!(
        icons
            .iter()
            .any(|r| (r.width() - 16.0).abs() < 0.5 && (r.height() - 16.0).abs() < 0.5),
        "no 16 px icon in the row {row:?}; textured rectangles there: {icons:?}"
    );
}

/// `--sx-color-control-pressed`, dark theme: the track of `.progress` and `.slider .track`.
const CONTROL_PRESSED: Color32 = Color32::from_rgb(0x36, 0x37, 0x40);

/// Covers: [F-PROGRESS] `.progress { height: 6px; background: control-pressed }` and `.progress i { background: accent-gradient }`
/// (sharex-design.html:371-372): a 6 px track on `control-pressed` with a gradient fill that is half as wide at 50 %.
#[test]
fn a_progress_bar_is_a_pressed_track_with_a_gradient_fill() {
    let harness = draw(|ui, theme, seen| {
        let response = progress_bar(ui, theme, "s-p", Some(0.5), 200.0);
        seen.rects.insert("bar", response.rect);
    });
    let seen = harness.state();
    let bar = seen.rects["bar"];
    assert_eq!(bar.height(), 6.0);
    // The track: a rectangle the size of the bar in the pressed colour
    let track = rects_of(seen).into_iter().find(|r| r.rect == bar).map(|r| r.fill);
    assert_eq!(track, Some(CONTROL_PRESSED), "the track of the progress bar");
    // The fill: a mesh as wide as half the bar, running from the accent to a darker blue
    let mesh = *meshes_of(seen)
        .first()
        .expect("the fill of the bar is a gradient mesh");
    let bounds = Rect::from_points(&mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>());
    // Half of 200 px, give or take the feathered edge
    assert!((bounds.width() - 100.0).abs() <= 1.5, "the fill {bounds:?}");
    let greens: Vec<u8> = mesh
        .vertices
        .iter()
        .filter(|v| v.color.a() == 255)
        .map(|v| v.color.g())
        .collect();
    assert!(
        greens.iter().any(|g| g.abs_diff(ACCENT.g()) <= 4),
        "the fill starts at the accent: {greens:?}"
    );
    assert!(
        greens.iter().any(|g| *g + 8 < ACCENT.g()),
        "the fill ends darker: {greens:?}"
    );
}

/// Covers: [F-SLIDER] `.slider .track` 4 px on `control-pressed`, the fill the accent gradient, the thumb a 14 px white disc with
/// a 2 px accent border and the `shadow-xs` under it (sharex-design.html:339-342).
#[test]
fn a_slider_has_a_pressed_track_a_gradient_fill_and_a_white_thumb() {
    let harness = draw(|ui, theme, seen| {
        let spec = SliderSpec {
            id: "s-sl",
            label: "Volume",
            min: 0.0,
            max: 100.0,
            step: 1.0,
            suffix: "%",
            show_value: false,
            enabled: true,
            width: 200.0,
        };
        let mut value = 50.0;
        let response = slider(ui, theme, &spec, &mut value);
        seen.rects.insert("slider", response.rect);
    });
    let seen = harness.state();
    // The track: 4 px high on the pressed colour, as wide as the control
    let track = rects_of(seen)
        .into_iter()
        .find(|r| r.fill == CONTROL_PRESSED && (r.rect.height() - 4.0).abs() < 0.01)
        .map(|r| r.rect)
        .expect("a 4 px track on control-pressed");
    assert!((track.width() - 200.0).abs() < 0.01, "the track {track:?}");
    // The fill: a gradient mesh from the track's left to the thumb (half of it)
    let fill = meshes_of(seen)
        .first()
        .map(|m| Rect::from_points(&m.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()))
        .expect("the fill is a gradient mesh");
    assert!((fill.width() - 100.0).abs() <= 1.5, "the fill {fill:?}");
    // The thumb: a white disc of radius 5 inside a 2 px accent ring (14 px outer)
    let thumb = circles_of(seen)
        .into_iter()
        .find(|c| c.fill == Color32::WHITE)
        .expect("a white thumb");
    // egui strokes a circle across its edge: radius 6 plus a 2 px stroke makes a 14 px outer diameter
    assert_eq!(
        (thumb.radius, thumb.stroke.width, thumb.stroke.color),
        (6.0, 2.0, ACCENT)
    );
    assert!(
        (thumb.center.x - (track.left() + 100.0)).abs() < 0.5,
        "the thumb {:?}",
        thumb.center
    );
    // The shadow: a blurred rectangle under the thumb
    let shadow = seen
        .shapes
        .iter()
        .any(|s| matches!(s, Shape::Rect(r) if r.blur_width > 0.0));
    assert!(shadow, "no blurred shadow under the thumb");
}

/// The option cards of the tests: the middle one has a much longer detail, so it wraps and sets the height of the row.
fn option_card_set() -> [sx_ui_kit::widgets::OptionCard<'static>; 3] {
    use sx_ui_kit::widgets::OptionCard;
    [
        OptionCard {
            id: "s-oc-a",
            icon: Icon::LocateFixed,
            title: "Insert image in the center",
            detail: "Keeps the current canvas size.",
            emphasised: true,
        },
        OptionCard {
            id: "s-oc-b",
            icon: Icon::ArrowDownToLine,
            title: "Insert image below",
            detail: "Expands the canvas downward before adding the image and a much longer explanation than the others.",
            emphasised: false,
        },
        OptionCard {
            id: "s-oc-c",
            icon: Icon::ArrowRightToLine,
            title: "Insert image on right side",
            detail: "Expands the canvas to the right.",
            emphasised: false,
        },
    ]
}

/// Covers: [D-4 row 5] a grid of option cards (`.grid.cols3` of `<button class="card">`): three equal cells 8 px apart, one height
/// for the row, a 44 px tile 17 px below the top edge (the card's 1 px border + its 16 px padding), and the pressed card is
/// reported.
#[test]
fn option_cards_follow_the_design_grid() {
    use sx_ui_kit::widgets::option_cards;
    let cards = option_card_set();
    // The last pressed card, kept across frames (-1 until one is pressed)
    let pressed = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(-1));
    let sink = std::sync::Arc::clone(&pressed);
    let mut harness = draw(move |ui, theme, _| {
        // The grid fills a 450 px column
        ui.set_max_width(450.0);
        // A press is remembered; a quiet frame leaves it alone
        if let Some(i) = option_cards(ui, theme, &cards, 3) {
            sink.store(i as i32, std::sync::atomic::Ordering::SeqCst);
        }
    });
    let rect = |h: &Harness<'static, Seen>, id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let (a, b, c) = (
        rect(&harness, "s-oc-a"),
        rect(&harness, "s-oc-b"),
        rect(&harness, "s-oc-c"),
    );
    // Three equal cells: (450 - 2 x 8) / 3 wide, 8 px apart
    let cell = (450.0 - 16.0) / 3.0;
    assert!((a.width() - cell).abs() < 0.6, "cell width {}", a.width());
    assert!(
        (b.left() - a.right() - 8.0).abs() < 0.6,
        "gap {}",
        b.left() - a.right()
    );
    assert!(
        (c.left() - b.right() - 8.0).abs() < 0.6,
        "gap {}",
        c.left() - b.right()
    );
    // One height for the row
    assert!((a.height() - b.height()).abs() < 0.6 && (b.height() - c.height()).abs() < 0.6);
    // The tile: 44 px, under the 1 px border and the 16 px padding (old picture s-ed-05: card edge at y=109, tile at y=126),
    // centred, painted in the accent tint
    let tiles: Vec<Rect> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only a 44 x 44 rectangle is a tile
            let Shape::Rect(r) = s else { return None };
            ((r.rect.width() - 44.0).abs() < 0.01 && (r.rect.height() - 44.0).abs() < 0.01).then_some(r.rect)
        })
        .collect();
    assert_eq!(tiles.len(), 3, "one tile per card: {tiles:?}");
    assert!(
        (tiles[0].top() - a.top() - 17.0).abs() < 0.6,
        "tile top {} card top {}",
        tiles[0].top(),
        a.top()
    );
    assert!((tiles[0].center().x - a.center().x).abs() < 0.6);
    // A press on the middle card is reported with its index
    harness.get_by(|n| n.author_id() == Some("s-oc-b")).click();
    harness.run();
    assert_eq!(pressed.load(std::sync::atomic::Ordering::SeqCst), 1);
}

/// Covers: [S-3] the segmented control has no arrow-key handling (Electron's `.seg` buttons take Enter and Space only): Right moves
/// neither the selection nor the focus, while a click still selects.
#[test]
fn a_segmented_control_ignores_the_arrow_keys() {
    use sx_ui_kit::widgets::{SegmentSpec, segmented_tabs};
    let mut harness = Harness::builder()
        .with_size(Vec2::new(500.0, 100.0))
        .build_ui_state(
            |ui, selected: &mut usize| {
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                let specs = [
                    SegmentSpec {
                        id: "s-seg-a",
                        label: "One",
                        icon: None,
                        enabled: true,
                    },
                    SegmentSpec {
                        id: "s-seg-b",
                        label: "Two",
                        icon: None,
                        enabled: true,
                    },
                ];
                segmented_tabs(ui, &theme, "s-seg", "Mode", &specs, selected);
            },
            0usize,
        );
    harness.run();
    // Focus the first segment, then press Right: nothing may move
    harness.get_by(|n| n.author_id() == Some("s-seg-a")).focus();
    harness.run();
    harness.key_press(egui::Key::ArrowRight);
    harness.run();
    assert_eq!(*harness.state(), 0, "the arrow key must not change the selection");
    // A click still selects
    harness.get_by(|n| n.author_id() == Some("s-seg-b")).click();
    harness.run();
    assert_eq!(*harness.state(), 1);
}

/// The text painted as `text`: its first line's horizontal centre.
fn text_centre_x(seen: &Seen, text: &str) -> f32 {
    seen.shapes
        .iter()
        .find_map(|s| {
            // The shape whose laid-out text is the one asked for
            if let Shape::Text(t) = s {
                return (t.galley.text() == text).then(|| t.pos.x + t.galley.rect.center().x);
            }
            None
        })
        .expect("the text was painted")
}

/// Covers: [UI-K-2-01] A button stretched to the width of its row (`.btn.block`, the options of the select dialog) is 34 px high and
/// its label is centred (`.btn { justify-content: center }`): the label's middle is the button's middle, 230 px for 460 px from x 20.
#[test]
fn a_full_width_button_centres_its_label() {
    let harness = draw(|ui, theme, seen| {
        // A 460 px wide button in the middle of the window
        ui.set_width(460.0);
        let response = sx_ui_kit::widgets::button_min_width(
            ui,
            theme,
            "s-block",
            "Alpha",
            ButtonVariant::Default,
            false,
            true,
            460.0,
        );
        seen.rects.insert("button", response.rect);
    });
    let seen = harness.state();
    let button = seen.rects["button"];
    // The button is as wide as asked and 34 px high
    assert!((button.width() - 460.0).abs() < 0.5, "width {}", button.width());
    assert!((button.height() - 34.0).abs() < 0.5, "height {}", button.height());
    // The label's middle is the button's middle
    let middle = text_centre_x(seen, "Alpha");
    assert!(
        (middle - button.center().x).abs() < 1.0,
        "label middle {middle} button middle {}",
        button.center().x
    );
}

/// Covers: [UI-K-3-00] A text area's frame is exactly `spec.width` wide, plain and filling (`.input` is `width: 100%`): the 8 px
/// margin and the 1 px border on each side are part of the width, not added to it. 300 px asked, 300 px painted.
#[test]
fn a_text_area_frame_is_exactly_as_wide_as_asked() {
    let harness = draw(|ui, theme, _| {
        let spec = TextAreaSpec {
            id: "s-area",
            label: "Notes",
            hint: "",
            rows: 3,
            read_only: false,
            mono: false,
            enabled: true,
            width: 300.0,
        };
        let mut text = String::from("abc");
        // Both areas sit in a column as wide as they ask for, as in a dialog body
        ui.set_width(300.0);
        // The plain area, then the one that fills a frame 120 px high
        text_area(ui, theme, &spec, &mut text);
        text_area_filling(ui, theme, &spec, 120.0, &mut text);
    });
    // Both frames carry the control border
    let frames = frames_of(harness.state(), CONTROL_BORDER);
    assert_eq!(frames.len(), 2, "frames of the areas: {frames:?}");
    // Each is as wide as asked
    for frame in frames {
        assert!(
            (frame.width() - 300.0).abs() < 0.5,
            "the area frame is {} wide",
            frame.width()
        );
    }
}

/// `--sx-color-bg-inset`, dark theme: the background of `.mono-box`.
const INSET_BG: Color32 = Color32::from_rgb(16, 17, 20);
/// `--sx-color-border`, dark theme: the 1 px frame of `.mono-box`.
const BORDER: Color32 = Color32::from_rgb(42, 43, 50);

/// Covers: [UI-S-01-03] `.mono-box { background: var(--sx-color-bg-inset); border: 1px solid var(--sx-color-border); border-radius:
/// var(--sx-radius-sm); padding: 10px 12px; font: 12px/18px var(--sx-font-mono); color: var(--sx-color-text-secondary) }`: the
/// read-only box of the output box and the error details. 300 x 120 px with two lines of text.
#[test]
fn a_mono_box_has_the_inset_look() {
    let harness = draw(|ui, theme, _| {
        // Both lines are one text; the frame is 300 wide and 120 high
        mono_box(
            ui,
            theme,
            ("s-mono", "Output"),
            (300.0, 120.0),
            "first line\nsecond line",
        );
    });
    let seen = harness.state();
    // The frame: inset fill and the 1 px border colour, 300 x 120 and 6 px corners
    let frames = frames_of(seen, BORDER);
    assert_eq!(frames.len(), 1, "frames of the box: {frames:?}");
    let frame = frames[0];
    assert!(
        (frame.width() - 300.0).abs() < 0.5,
        "the frame is {} wide",
        frame.width()
    );
    assert!(
        (frame.height() - 120.0).abs() < 0.5,
        "the frame is {} high",
        frame.height()
    );
    assert_eq!(fill_at(seen, frame), INSET_BG, "the fill of the box");
    // The two lines are one galley (the edit's text)
    let galley = seen
        .shapes
        .iter()
        // The text shape whose galley holds exactly the text of the box
        .find_map(|s| {
            // Only text shapes carry a galley
            if let Shape::Text(t) = s {
                // The one with the box's text
                return (t.galley.text() == "first line\nsecond line").then(|| t.clone());
            }
            None
        })
        .expect("the text was painted");
    // 12 px of padding plus the border from the left, 10 px plus the border from the top
    assert!(
        (galley.pos.x - frame.left() - 13.0).abs() < 1.0,
        "text x {}",
        galley.pos.x - frame.left()
    );
    assert!(
        (galley.pos.y - frame.top() - 11.0).abs() < 1.0,
        "text y {}",
        galley.pos.y - frame.top()
    );
    // The second line is 18 px under the first (`line-height: 18px`)
    let lines: Vec<f32> = galley.galley.rows.iter().map(|r| r.pos.y).collect();
    assert_eq!(lines.len(), 2, "rows of the text");
    assert!(
        (lines[1] - lines[0] - 18.0).abs() < 0.5,
        "the lines are {} px apart",
        lines[1] - lines[0]
    );
    // The text is `--sx-color-text-secondary` at 12 px
    let format = &galley.galley.job.sections[0].format;
    assert_eq!(format.color, Color32::from_rgb(167, 170, 179), "text colour");
    assert_eq!(format.font_id.size, 12.0, "font size");
}

/// Covers: [UI-K-3-01] `.field { display: flex; flex-direction: column; gap: 6px }`: the label is 13 px / 500 on the 18 px body line and the
/// control starts 6 px under it; a hint (12 px / 16 px, tertiary) sits 6 px under the control. The label is a column above the control, not
/// a cell beside it.
#[test]
fn a_field_puts_its_label_6_px_above_the_control_and_its_hint_6_px_under_it() {
    let harness = draw(|ui, theme, seen| {
        // The label, a one-line text field and a hint
        field(ui, theme, "Subject", Some("Shown in the inbox"), |ui| {
            let spec = TextFieldSpec {
                id: "s-f",
                label: "Subject",
                hint: "",
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: 300.0,
            };
            let mut text = String::new();
            text_field(ui, theme, &spec, &mut text);
        });
        seen.rects.insert("after", ui.min_rect());
    });
    let seen = harness.state();
    // The text field's frame carries the control border
    let frames = frames_of(seen, CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the field: {frames:?}");
    let frame = frames[0];
    // The label text and the hint text
    let text_of = |wanted: &str| {
        seen.shapes
            .iter()
            .find_map(|s| {
                // Only text shapes carry a galley
                if let Shape::Text(t) = s {
                    // The one with the wanted text
                    return (t.galley.text() == wanted).then(|| t.clone());
                }
                None
            })
            .expect("the text was painted")
    };
    let (label, hint) = (text_of("Subject"), text_of("Shown in the inbox"));
    // The label's line box is 18 px high and ends 6 px above the frame
    let label_bottom = label.pos.y + label.galley.size().y;
    assert!(
        (frame.top() - label_bottom - 6.0).abs() < 1.0,
        "the control is {} px under the label",
        frame.top() - label_bottom
    );
    assert!(
        (label.galley.size().y - 18.0).abs() < 0.5,
        "the label line is {} high",
        label.galley.size().y
    );
    // The label is 13 px semibold-ish (500)
    assert_eq!(
        label.galley.job.sections[0].format.font_id.size, 13.0,
        "label size"
    );
    // The hint is 12 px on 16 px, 6 px under the frame
    assert_eq!(hint.galley.job.sections[0].format.font_id.size, 12.0, "hint size");
    assert!(
        (hint.pos.y - frame.bottom() - 6.0).abs() < 1.0,
        "the hint is {} px under the control",
        hint.pos.y - frame.bottom()
    );
    assert!(
        (hint.galley.size().y - 16.0).abs() < 0.5,
        "the hint line is {} high",
        hint.galley.size().y
    );
}

/// Covers: [UI-K-3-02] `.textarea { padding: 8px 10px }` with the body's 18 px line: a text area of 6 rows is 6 * 18 + 2 * 8 + 2 = 126 px high,
/// its text starts 10 px plus the border from the left and 8 px plus the border from the top, and the lines are 18 px apart (old picture
/// `s-dest-03`: the message area is 126 px high).
#[test]
fn a_text_area_has_the_padding_and_the_line_of_the_old_textarea() {
    let harness = draw(|ui, theme, _| {
        let spec = TextAreaSpec {
            id: "s-area",
            label: "Notes",
            hint: "",
            rows: 6,
            read_only: false,
            mono: false,
            enabled: true,
            width: 300.0,
        };
        ui.set_width(300.0);
        let mut text = String::from("one\ntwo");
        text_area(ui, theme, &spec, &mut text);
    });
    let seen = harness.state();
    let frames = frames_of(seen, CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the area: {frames:?}");
    let frame = frames[0];
    // Six lines of 18 px, the padding and the border
    assert!(
        (frame.height() - 126.0).abs() < 0.5,
        "the area is {} high",
        frame.height()
    );
    // The text: one galley with two rows, 18 px apart, inside the padding
    let galley = seen
        .shapes
        .iter()
        .find_map(|s| {
            // Only text shapes carry a galley
            if let Shape::Text(t) = s {
                // The one with the area's text
                return (t.galley.text() == "one\ntwo").then(|| t.clone());
            }
            None
        })
        .expect("the text was painted");
    assert!(
        (galley.pos.x - frame.left() - 11.0).abs() < 1.0,
        "text x {}",
        galley.pos.x - frame.left()
    );
    assert!(
        (galley.pos.y - frame.top() - 9.0).abs() < 1.0,
        "text y {}",
        galley.pos.y - frame.top()
    );
    let rows: Vec<f32> = galley.galley.rows.iter().map(|r| r.pos.y).collect();
    assert!(
        (rows[1] - rows[0] - 18.0).abs() < 0.5,
        "the lines are {} px apart",
        rows[1] - rows[0]
    );
}

/// A text area of 6 rows in the 500 x 400 test window, as the email window's message.
fn draw_area() -> Harness<'static, Seen> {
    draw(|ui, theme, _| {
        // Six rows, 300 px wide
        let spec = TextAreaSpec {
            id: "s-area",
            label: "Notes",
            hint: "",
            rows: 6,
            read_only: false,
            mono: false,
            enabled: true,
            width: 300.0,
        };
        // The area takes the width of its ui, as in a dialog body
        ui.set_width(300.0);
        // One line of text; the rows come from the spec
        let mut text = String::from("one");
        text_area(ui, theme, &spec, &mut text);
    })
}

/// The frame of the only text area the harness drew.
fn area_frame(harness: &Harness<'static, Seen>) -> Rect {
    let frames = frames_of(harness.state(), CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the area: {frames:?}");
    frames[0]
}

/// Covers: [UI-K-3-03] A text area shows the resize grip a browser draws on a `<textarea>` (old picture `s-dest-03`): a 7 px diagonal line from
/// 9.5 px left of the frame's bottom-right corner and 3.5 px above it, to 3.5 px left and 9.5 px above, and a short one beside it.
#[test]
fn a_text_area_shows_a_resize_grip_in_its_bottom_right_corner() {
    let harness = draw_area();
    let corner = area_frame(&harness).max;
    // The line segments painted near the corner, by length
    let mut grip: Vec<f32> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only line segments can be the grip's strokes
            if let Shape::LineSegment { points, .. } = s {
                // Both ends inside the 12 px square at the corner
                let near = points
                    .iter()
                    .all(|p| (corner.x - p.x).abs() <= 12.0 && (corner.y - p.y).abs() <= 12.0);
                // Its length tells the long stroke from the short one
                return near.then(|| points[0].distance(points[1]));
            }
            None
        })
        .collect();
    grip.sort_by(f32::total_cmp);
    assert_eq!(grip.len(), 2, "the strokes in the corner: {grip:?}");
    // Short stroke 2 px along each axis, long stroke 6 px
    assert!(
        (grip[0] - 2.0 * 2.0_f32.sqrt()).abs() < 0.3,
        "short stroke {}",
        grip[0]
    );
    assert!(
        (grip[1] - 6.0 * 2.0_f32.sqrt()).abs() < 0.3,
        "long stroke {}",
        grip[1]
    );
}

/// Covers: [UI-K-3-04] Dragging the grip down makes the text area taller by the distance dragged and dragging it up stops at the area's own rows
/// (a browser textarea resizes the same way); nothing else on the page moves the frame.
#[test]
fn dragging_the_grip_resizes_the_text_area_down_to_its_rows() {
    let mut harness = draw_area();
    let before = area_frame(&harness);
    assert!(
        (before.height() - 126.0).abs() < 0.5,
        "the area starts {} high",
        before.height()
    );
    // The grip's centre, 6 px in from the corner
    let grip = before.max - Vec2::splat(6.0);
    harness.drag_at(grip);
    harness.run();
    harness.hover_at(grip + Vec2::new(0.0, 40.0));
    harness.run();
    harness.drop_at(grip + Vec2::new(0.0, 40.0));
    harness.run();
    let after = area_frame(&harness);
    assert!(
        (after.height() - 166.0).abs() < 1.0,
        "dragged 40 px down: {} high",
        after.height()
    );
    // Dragging up past the rows keeps the rows
    let grip = after.max - Vec2::splat(6.0);
    harness.drag_at(grip);
    harness.run();
    harness.hover_at(grip - Vec2::new(0.0, 200.0));
    harness.run();
    harness.drop_at(grip - Vec2::new(0.0, 200.0));
    harness.run();
    let least = area_frame(&harness);
    assert!(
        (least.height() - 126.0).abs() < 1.0,
        "dragged far up: {} high",
        least.height()
    );
    // The width is not changed by either drag
    assert!(
        (least.width() - before.width()).abs() < 0.5,
        "the width changed to {}",
        least.width()
    );
}

/// Covers: [UI-S-10-22] a text area that fills a given height has the browser's resize grip too (old pictures `s-tool-10`,
/// `s-upl-04`), and dragging it changes the height, down to 80 px
#[test]
fn a_filling_text_area_has_the_grip_and_it_resizes() {
    let mut harness = draw(|ui, theme, _| {
        // A box 200 px high whatever its text
        let spec = TextAreaSpec {
            id: "s-fill",
            label: "Result",
            hint: "",
            rows: 6,
            read_only: false,
            mono: false,
            enabled: true,
            width: 300.0,
        };
        ui.set_width(300.0);
        let mut text = String::from("one");
        text_area_filling(ui, theme, &spec, 200.0, &mut text);
    });
    let before = area_frame(&harness);
    let corner = before.max;
    // Both strokes lie in the 12 px square at the corner
    let strokes = harness
        .state()
        .shapes
        .iter()
        .filter(|s| {
            // Only line segments can be the grip's strokes
            matches!(s, Shape::LineSegment { points, .. } if points
                .iter()
                .all(|p| (corner.x - p.x).abs() <= 12.0 && (corner.y - p.y).abs() <= 12.0))
        })
        .count();
    assert_eq!(strokes, 2, "the strokes in the corner");
    let grip = corner - Vec2::splat(6.0);
    harness.drag_at(grip);
    harness.run();
    harness.hover_at(grip - Vec2::new(0.0, 50.0));
    harness.run();
    harness.drop_at(grip - Vec2::new(0.0, 50.0));
    harness.run();
    let after = area_frame(&harness);
    assert!(
        (before.height() - after.height() - 50.0).abs() < 1.0,
        "from {} to {}",
        before.height(),
        after.height()
    );
}

/// A big action button of the file-exists window: 540 wide, `Use new name` over a file name, the key cap `Enter` at the right.
fn draw_big(primary: bool) -> Harness<'static, Seen> {
    draw(move |ui, theme, _| {
        // The card as the old window shows it
        let spec = BigButtonSpec {
            id: "s-big",
            title: "Use new name",
            line: Some("shot (copy).png"),
            icon: Icon::Pencil,
            hint: Some("Enter"),
            primary,
            enabled: true,
            width: 400.0,
        };
        big_button(ui, theme, &spec);
    })
}

/// The first painted text that is exactly `wanted`.
fn text_shape(seen: &Seen, wanted: &str) -> egui::epaint::TextShape {
    seen.shapes
        .iter()
        .find_map(|s| {
            // Only text shapes carry a galley
            if let Shape::Text(t) = s {
                // The one with the wanted text
                return (t.galley.text() == wanted).then(|| t.clone());
            }
            None
        })
        .expect("the text was painted")
}

/// Covers: [UI-K-2-07] `.btn.big` (old picture `s-pipe-04`, 540 x 62 cards): height 62 = 14 px padding + 32 px tile + 14 px padding + the borders; the 32 px
/// tile is 17 px from the left and 15 px from the top; the 14 px / 600 title and the 12 px monospace line start 63 px from the left (tile + 14 px gap) and
/// are centred on the tile; the key cap ends 17 px from the right edge.
#[test]
fn a_big_button_has_the_tile_the_title_the_line_and_the_key_cap_of_the_old_card() {
    let harness = draw_big(false);
    let seen = harness.state();
    // The card and the key cap both have the control border; the card is the wide one
    let frames: Vec<Rect> = frames_of(seen, CONTROL_BORDER)
        .into_iter()
        .filter(|f| f.width() > 100.0)
        .collect();
    assert_eq!(frames.len(), 1, "frames of the card: {frames:?}");
    let card = frames[0];
    assert!(
        (card.height() - 62.0).abs() < 0.5,
        "the card is {} high",
        card.height()
    );
    assert!(
        (card.width() - 400.0).abs() < 0.5,
        "the card is {} wide",
        card.width()
    );
    // The tile: a 32 x 32 filled square 17 px from the left and 15 px from the top
    let tile = seen
        .shapes
        .iter()
        .find_map(|s| {
            // Only rectangles can be the tile
            if let Shape::Rect(r) = s {
                // 32 x 32 and filled
                return ((r.rect.size() - Vec2::splat(32.0)).abs().max_elem() < 0.5 && r.fill.a() > 0)
                    .then_some(r.rect);
            }
            None
        })
        .expect("the tile was painted");
    assert!(
        (tile.left() - card.left() - 17.0).abs() < 0.5,
        "tile x {}",
        tile.left() - card.left()
    );
    assert!(
        (tile.top() - card.top() - 15.0).abs() < 0.5,
        "tile y {}",
        tile.top() - card.top()
    );
    // The texts start after the tile and its 14 px gap
    let (title, line) = (
        text_shape(seen, "Use new name"),
        text_shape(seen, "shot (copy).png"),
    );
    assert!(
        (title.pos.x - card.left() - 63.0).abs() < 0.5,
        "title x {}",
        title.pos.x - card.left()
    );
    assert!(
        (line.pos.x - card.left() - 63.0).abs() < 0.5,
        "line x {}",
        line.pos.x - card.left()
    );
    assert_eq!(
        title.galley.job.sections[0].format.font_id.size, 14.0,
        "title size"
    );
    assert_eq!(line.galley.job.sections[0].format.font_id.size, 12.0, "line size");
    // The two lines (14 px, 3 px, 12 px) are centred on the card: 29 px, so 16.5 px from the top
    assert!(
        (title.pos.y - card.top() - 16.5).abs() < 1.0,
        "title y {}",
        title.pos.y - card.top()
    );
    assert!(
        (line.pos.y - card.top() - 33.5).abs() < 1.0,
        "line y {}",
        line.pos.y - card.top()
    );
    // The key cap ends 17 px from the right edge
    let cap = text_shape(seen, "Enter");
    assert!(
        (card.right() - (cap.pos.x + cap.galley.size().x) - 17.0 - 6.0).abs() < 1.0,
        "cap edge {}",
        card.right() - (cap.pos.x + cap.galley.size().x)
    );
}

/// Covers: [UI-K-2-08] The primary big button is the accent button (gradient fill, no control border) and its tile is a translucent white square (`.btn.big.primary .tile`).
#[test]
fn the_primary_big_button_is_the_accent_card_with_a_white_tile() {
    let harness = draw_big(true);
    let seen = harness.state();
    // No default-coloured frame as wide as the card (the key cap has its own small one): the card is not the plain one
    let wide: Vec<Rect> = frames_of(seen, CONTROL_BORDER)
        .into_iter()
        .filter(|f| f.width() > 100.0)
        .collect();
    assert!(
        wide.is_empty(),
        "the primary card has the default border: {wide:?}"
    );
    // The tile is white at 22 % (alpha 56) over the accent
    let tile_fill = seen
        .shapes
        .iter()
        .find_map(|s| {
            // The 32 x 32 square
            if let Shape::Rect(r) = s {
                // Its fill
                return ((r.rect.size() - Vec2::splat(32.0)).abs().max_elem() < 0.5).then_some(r.fill);
            }
            None
        })
        .expect("the tile was painted");
    assert_eq!(tile_fill, Color32::from_white_alpha(56), "tile fill");
}

/// Covers: [UI-K-3-05] `.input.mono`: the text of a mono field is 12 px monospace and the frame is the plain 34 px field.
#[test]
fn a_mono_field_has_12_px_monospace_text_in_the_plain_frame() {
    let harness = draw(|ui, theme, _| {
        // A one-line field with a value
        let spec = TextFieldSpec {
            id: "s-mono",
            label: "Name",
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 300.0,
        };
        let mut text = String::from("shot (copy)");
        text_field_mono(ui, theme, &spec, &mut text);
    });
    let seen = harness.state();
    // The frame is the field's: 300 x 34
    let frames = frames_of(seen, CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "frames of the field: {frames:?}");
    assert!(
        (frames[0].size() - Vec2::new(300.0, 34.0)).abs().max_elem() < 0.5,
        "the field is {:?}",
        frames[0].size()
    );
    // The text is monospace 12 px
    let text = text_shape(seen, "shot (copy)");
    let font = &text.galley.job.sections[0].format.font_id;
    assert_eq!(font.size, 12.0, "text size");
    assert_eq!(font.family, egui::FontFamily::Monospace, "text family");
}

/// Covers: [UI-S-10-18] the placeholder of a mono field is 12 px monospace too: it inherits the box's font (`.input.mono`)
#[test]
fn a_mono_fields_placeholder_is_monospace() {
    let harness = draw(|ui, theme, _| {
        // An empty field, so the placeholder shows
        let spec = TextFieldSpec {
            id: "s-mono-hint",
            label: "Result",
            hint: "Paste a hash",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 300.0,
        };
        let mut text = String::new();
        text_field_mono(ui, theme, &spec, &mut text);
    });
    let text = text_shape(harness.state(), "Paste a hash");
    let font = &text.galley.job.sections[0].format.font_id;
    assert_eq!(font.size, 12.0, "text size");
    assert_eq!(font.family, egui::FontFamily::Monospace, "text family");
}

/// Covers: [UI-S-10-19] a switch row whose label does not fit wraps it onto a second 18 px line, left of the switch
/// (`.switch-row`)
#[test]
fn a_switch_rows_long_label_wraps() {
    const WORDS: &str = "Copy recognized text automatically";
    let harness = draw(|ui, theme, seen| {
        // The width the OCR card leaves its rows
        ui.set_width(254.0);
        let mut on = false;
        let row = switch_row(ui, theme, "s-long", WORDS, &mut on, true);
        seen.rects.insert("long", row.rect);
    });
    let seen = harness.state();
    let row = seen.rects["long"];
    assert!(
        (row.height() - 54.0).abs() < 1.5,
        "the row is {} high",
        row.height()
    );
    let text = text_shape(seen, WORDS);
    let right = text.pos.x + text.galley.rect.right();
    assert!(
        right <= row.right() - 40.0,
        "the words run into the switch: {right}"
    );
}

/// Covers: [UI-K-3-06] `.num .suffix` (`sharex-design.html:316`): the unit of a number field ("px") is 12 px text in the tertiary colour inside the frame, 8 px before the 22 px spin column
/// and centred on the frame's middle line; the number keeps the room that is left.
#[test]
fn a_number_field_draws_its_unit_inside_the_frame_before_the_spin_column() {
    let harness = draw(|ui, theme, _| {
        // A 160 px field with the unit "px"
        let spec = NumberFieldSpec {
            id: "s-n",
            label: "QR code size:",
            min: 0.0,
            max: 4096.0,
            step: 1.0,
            enabled: true,
            width: 160.0,
            suffix: Some("px"),
        };
        let mut value = 300.0;
        number_field(ui, theme, &spec, &mut value);
    });
    let seen = harness.state();
    let frame = frames_of(seen, CONTROL_BORDER)[0];
    let up = harness.get_by(|n| n.author_id() == Some("s-n-up")).rect();
    let unit = text_shape(seen, "px");
    let font = &unit.galley.job.sections[0].format.font_id;
    // 12 px text
    assert_eq!(font.size, 12.0, "unit size");
    // The tertiary colour of the theme
    let tertiary = Theme::new(Mode::Dark, Accent::default_accent())
        .palette()
        .text_tertiary;
    assert_eq!(unit.galley.job.sections[0].format.color, tertiary, "unit colour");
    // Inside the frame, 8 px before the spin column, centred on the frame's middle line
    let at = unit.galley.rect.translate(unit.pos.to_vec2());
    assert!(
        frame.contains_rect(at),
        "the unit {at:?} is not inside the frame {frame:?}"
    );
    assert!(
        (up.left() - at.right() - 8.0).abs() <= 1.0,
        "the unit ends {} px before the spin column",
        up.left() - at.right()
    );
    assert!(
        (at.center().y - frame.center().y).abs() <= 1.0,
        "the unit is {} px off the frame's middle",
        at.center().y - frame.center().y
    );
    // The number is left of the unit
    let number = text_shape(seen, "300");
    assert!(
        number.pos.x + number.galley.size().x <= at.left(),
        "the number {:?} runs into the unit {at:?}",
        number.pos
    );
}

// ------------------------------------------------------------------------------------------------------ K-4 cards, banners, drop zone, kv grid, status bar

/// The icon images (textured rectangles) the frame painted.
fn icon_rects(seen: &Seen) -> Vec<Rect> {
    seen.shapes
        .iter()
        .filter_map(|s| {
            // Icons are textured rectangles
            if let Shape::Rect(r) = s {
                return r.brush.is_some().then_some(r.rect);
            }
            None
        })
        .collect()
}

/// Covers: [UI-K-4-01] `.card > .card-h` (`sharex-design.html:389`): a card with a heading has 16 px of padding inside its 1 px border; the heading row is 20 px high with an 18 px accent icon, 8 px before
/// the 15 px / 600 title; the next row is 14 px under it (2 px margin and the 12 px card gap).
#[test]
fn a_card_heading_has_an_18_px_icon_a_15_px_title_and_the_old_spacing() {
    let harness = draw(|ui, theme, _| {
        // A card with an icon, a title, an action and one row of text
        let spec = CardActionSpec {
            id: "s-card",
            title: "Hotkeys",
            icon: Some(Icon::Keyboard),
        };
        card_action(
            ui,
            theme,
            &spec,
            |_| (),
            |ui| {
                ui.label("Body row");
            },
        );
    });
    let seen = harness.state();
    let card = frames_of(seen, Color32::from_rgb(0x2B, 0x2C, 0x34))
        .first()
        .copied()
        .or_else(|| {
            frames_of(
                seen,
                Theme::new(Mode::Dark, Accent::default_accent()).palette().border,
            )
            .first()
            .copied()
        })
        .expect("the card frame");
    let icon = icon_rects(seen).into_iter().next().expect("the heading icon");
    assert!((icon.width() - 18.0).abs() < 0.5, "icon is {} px", icon.width());
    // 1 px border + 16 px padding before the icon, and the icon is 8 px before the title
    assert!(
        (icon.left() - card.left() - 17.0).abs() < 0.5,
        "icon x {}",
        icon.left() - card.left()
    );
    let title = text_shape(seen, "Hotkeys");
    assert_eq!(
        title.galley.job.sections[0].format.font_id.size, 15.0,
        "title size"
    );
    assert!(
        (title.pos.x - icon.right() - 8.0).abs() < 0.5,
        "title is {} px from the icon",
        title.pos.x - icon.right()
    );
    // The row under the heading: 14 px below the 20 px heading line
    let body = text_shape(seen, "Body row");
    let heading_top = card.top() + 17.0;
    assert!(
        (body.pos.y - (heading_top + 20.0 + 14.0)).abs() < 2.0,
        "body row y {} (heading line ends at {})",
        body.pos.y,
        heading_top + 20.0
    );
}

/// Covers: [UI-K-4-02] `.banner` (`sharex-design.html:395-396`): 10 px / 12 px padding, 6 px corners, a 1 px border in the tone at 40 % and a fill of the tone at 12 %; an 18 px icon in the tone, 10 px before the text.
#[test]
fn a_banner_has_the_tone_border_fill_and_an_18_px_icon() {
    let harness = draw(|ui, theme, _| {
        // An error banner as `s-tool-13` shows it
        banner(
            ui,
            theme,
            "s-banner",
            StatusKind::Error,
            "The file could not be read.",
        );
    });
    let seen = harness.state();
    let error = Theme::new(Mode::Dark, Accent::default_accent()).palette().error;
    let frame = frames_of(seen, error.gamma_multiply(0.40))
        .first()
        .copied()
        .expect("the banner frame in the tone at 40 %");
    assert_eq!(fill_at(seen, frame), error.gamma_multiply(0.12), "banner fill");
    // 1 + 10 + 18 + 10 + 1 = 40 px high
    assert!(
        (frame.height() - 40.0).abs() < 0.5,
        "the banner is {} high",
        frame.height()
    );
    let icon = icon_rects(seen).into_iter().next().expect("the banner icon");
    assert!((icon.width() - 18.0).abs() < 0.5, "icon is {} px", icon.width());
    assert!(
        (icon.left() - frame.left() - 13.0).abs() < 0.5,
        "icon x {}",
        icon.left() - frame.left()
    );
    let text = text_shape(seen, "The file could not be read.");
    assert!(
        (text.pos.x - icon.right() - 10.0).abs() < 0.5,
        "text is {} px from the icon",
        text.pos.x - icon.right()
    );
}

/// Covers: [UI-K-4-03] `.dropzone` (`sharex-design.html:504-505`): 24 px padding, the 28 px icon in the tertiary colour, 6 px under it the text, all centred, inside a 1.5 px dashed border in the hover border colour.
#[test]
fn a_drop_zone_has_a_dashed_border_a_28_px_icon_and_centred_text() {
    let harness = draw(|ui, theme, _| {
        // A drop zone as `s-shell-11` shows it
        drop_zone(ui, theme, "s-drop", Icon::Upload, "Drop files here");
    });
    let seen = harness.state();
    let hover = Theme::new(Mode::Dark, Accent::default_accent())
        .palette()
        .control_border_hover;
    // The dashes: line segments 1.5 px wide in the hover border colour
    let mut dashes = Vec::new();
    seen.shapes.iter().for_each(|s| {
        // Only line segments of the border colour count
        if let Shape::LineSegment { points, stroke } = s
            && stroke.width == 1.5
            && stroke.color == hover
        {
            dashes.extend(points.iter().copied());
        }
    });
    assert!(dashes.len() > 8, "{} dash points", dashes.len());
    let border = Rect::from_points(&dashes);
    // 3 px of border + 24 + 28 + 6 + 18 + 24 = 103 px high
    assert!(
        (border.height() - 100.5).abs() < 3.0,
        "the border is {} high",
        border.height()
    );
    let icon = icon_rects(seen).into_iter().next().expect("the icon");
    assert!((icon.width() - 28.0).abs() < 0.5, "icon is {} px", icon.width());
    assert!(
        (icon.center().x - border.center().x).abs() < 1.0,
        "icon is not centred"
    );
    // The text is 6 px under the icon, centred too
    let text = text_shape(seen, "Drop files here");
    assert!(
        (text.pos.y - icon.bottom() - 6.0).abs() < 2.0,
        "text is {} px under the icon",
        text.pos.y - icon.bottom()
    );
    assert!(
        (text.pos.x + text.galley.rect.center().x - border.center().x).abs() < 1.0,
        "text is not centred"
    );
}

/// Covers: [UI-K-4-04] `.kv` (`sharex-design.html:399`): two columns, the labels 180 px wide in the secondary colour and the values after a 14 px gap in the text colour, rows 6 px apart.
#[test]
fn a_kv_grid_has_a_180_px_label_column_a_14_px_gap_and_6_px_rows() {
    let harness = draw(|ui, theme, _| {
        // Two rows
        kv_grid(ui, theme, "s-kv", &[("Host", "example.com"), ("Port", "22")]);
    });
    let seen = harness.state();
    let (host, value) = (text_shape(seen, "Host"), text_shape(seen, "example.com"));
    assert!(
        (value.pos.x - host.pos.x - 194.0).abs() < 0.5,
        "the values start {} px from the labels",
        value.pos.x - host.pos.x
    );
    let port = text_shape(seen, "Port");
    // The second row is one text height and 6 px below the first
    let pitch = port.pos.y - host.pos.y;
    assert!(
        (pitch - (host.galley.size().y + 6.0)).abs() < 1.0,
        "row pitch {pitch}"
    );
}

/// Covers: [UI-K-4-05] `.statusbar` (`sharex-design.html:441`): 32 px high, 14 px at the sides, a 1 px line along the top, the toolbar colour behind, 12 px secondary text, segments 12 px apart.
#[test]
fn a_status_bar_is_32_px_high_with_a_top_line_and_12_px_text() {
    let harness = draw(|ui, theme, _| {
        // Two segments in a 400 px bar
        ui.set_width(400.0);
        status_bar(ui, theme, "s-status", &["Ready", "300 x 200"]);
    });
    let seen = harness.state();
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    let p = theme.palette();
    let bar = seen
        .shapes
        .iter()
        .find_map(|s| {
            // The filled rectangle in the toolbar colour
            if let Shape::Rect(r) = s {
                return (r.fill == p.bg_toolbar).then_some(r.rect);
            }
            None
        })
        .expect("the bar is painted in the toolbar colour");
    assert!(
        (bar.height() - 32.0).abs() < 0.5,
        "the bar is {} high",
        bar.height()
    );
    let first = text_shape(seen, "Ready");
    assert_eq!(
        first.galley.job.sections[0].format.font_id.size, 12.0,
        "text size"
    );
    assert!(
        (first.pos.x - bar.left() - 14.0).abs() < 0.5,
        "text x {}",
        first.pos.x - bar.left()
    );
    assert!(
        (first.pos.y + first.galley.size().y / 2.0 - bar.center().y).abs() < 2.0,
        "text is not on the middle line"
    );
    // The line along the top edge
    let line = seen.shapes.iter().any(|s| {
        // A 1 px line in the border colour at the bar's top
        if let Shape::LineSegment { points, stroke } = s {
            return stroke.color == p.border
                && (points[0].y - bar.top()).abs() < 1.0
                && points[0].y == points[1].y;
        }
        false
    });
    assert!(line, "no line along the top of the bar");
}

/// Covers: [UI-K-4-06] A status bar can start with an icon (`s-cu-01`, `s-cap-03`): 14 px glyph in the secondary colour, 12 px before the first segment.
#[test]
fn a_status_bar_can_start_with_an_icon() {
    let harness = draw(|ui, theme, _| {
        // One segment after an info icon
        ui.set_width(400.0);
        status_bar_icon(ui, theme, "s-status", Icon::Info, &["Ready"]);
    });
    let seen = harness.state();
    let icon = icon_rects(seen).into_iter().next().expect("the status icon");
    let text = text_shape(seen, "Ready");
    assert!((icon.width() - 14.0).abs() < 0.5, "icon is {} px", icon.width());
    assert!(
        (text.pos.x - icon.right() - 12.0).abs() < 1.0,
        "text is {} px after the icon",
        text.pos.x - icon.right()
    );
}

/// Covers: [UI-K-4-07] `.capsule` (`sharex-design.html:352-353`): 22 px high, 9 px at the sides, 12 px / 500 text, the accent fill and its foreground ink.
#[test]
fn a_capsule_is_22_px_high_with_9_px_padding() {
    // One capsule in the default window
    let harness = draw(|ui, theme, _| {
        capsule(ui, theme, "s-cap", "125%");
    });
    let seen = harness.state();
    let text = text_shape(seen, "125%");
    let node = harness.get_by(|n| n.author_id() == Some("s-cap")).rect();
    assert!(
        (node.height() - 22.0).abs() < 0.5,
        "the capsule is {} high",
        node.height()
    );
    assert!(
        (text.pos.x - node.left() - 9.0).abs() < 0.5,
        "text x {}",
        text.pos.x - node.left()
    );
    assert!(
        (node.width() - text.galley.size().x - 18.0).abs() < 0.5,
        "capsule width {}",
        node.width()
    );
}

/// Covers: [UI-K-4-08] A capsule with an icon (`.capsule .ic`): the 12 px glyph, 6 px before the text, 9 px padding.
#[test]
fn a_capsule_with_an_icon_has_the_glyph_6_px_before_the_text() {
    // One capsule with a check glyph
    let harness = draw(|ui, theme, _| {
        capsule_icon(ui, theme, "s-cap", Icon::Check, "Done");
    });
    let seen = harness.state();
    let node = harness.get_by(|n| n.author_id() == Some("s-cap")).rect();
    let icon = icon_rects(seen).into_iter().next().expect("the glyph");
    let text = text_shape(seen, "Done");
    assert!((icon.width() - 12.0).abs() < 0.5, "glyph is {} px", icon.width());
    assert!(
        (icon.left() - node.left() - 9.0).abs() < 0.5,
        "glyph x {}",
        icon.left() - node.left()
    );
    assert!(
        (text.pos.x - icon.right() - 6.0).abs() < 0.5,
        "text is {} px after the glyph",
        text.pos.x - icon.right()
    );
}

// ------------------------------------------------------------------------------------------------------ K-5 lists, trees, menus

/// The dark palette the K-5 tests compare against.
fn dark() -> Theme {
    Theme::new(Mode::Dark, Accent::default_accent())
}

/// A list box of three rows, the second one selected when `selected` says so.
fn draw_list(selected: Option<usize>) -> Harness<'static, Seen> {
    draw(move |ui, theme, _| {
        // Three plain rows in a 300 px column
        ui.set_width(300.0);
        let items = [
            ListItem {
                id: "s-a",
                label: "Alpha",
            },
            ListItem {
                id: "s-b",
                label: "Beta",
            },
            ListItem {
                id: "s-c",
                label: "Gamma",
            },
        ];
        list_box(ui, theme, "s-list", "Items", &items, selected);
    })
}

/// Covers: [UI-K-5-01] `.list` (`sharex-design.html:403`): the inset background, a 1 px border, 4 px of padding and rows 1 px apart.
#[test]
fn a_list_box_has_the_inset_frame_the_padding_and_the_row_gap() {
    let harness = draw_list(None);
    let seen = harness.state();
    let p = dark().palette();
    let frame = frames_of(seen, p.border)
        .first()
        .copied()
        .expect("the list frame");
    assert_eq!(fill_at(seen, frame), p.bg_inset, "frame fill");
    let (a, b) = (
        harness.get_by(|n| n.author_id() == Some("s-a")).rect(),
        harness.get_by(|n| n.author_id() == Some("s-b")).rect(),
    );
    // 1 px border + 4 px padding on each side of the rows
    assert!(
        (a.left() - frame.left() - 5.0).abs() < 0.5,
        "rows start {} px inside the frame",
        a.left() - frame.left()
    );
    assert!(
        (a.top() - frame.top() - 5.0).abs() < 0.5,
        "first row is {} px under the frame top",
        a.top() - frame.top()
    );
    assert!(
        (frame.right() - a.right() - 5.0).abs() < 0.5,
        "rows end {} px before the frame edge",
        frame.right() - a.right()
    );
    // The second row is 1 px under the first
    assert!(
        (b.top() - a.bottom() - 1.0).abs() < 0.5,
        "rows are {} px apart",
        b.top() - a.bottom()
    );
}

/// Covers: [UI-K-5-02] `.li` (`sharex-design.html:404`): rows 34 px high, the label 10 px from the row's left edge in 13 px text.
#[test]
fn a_list_row_is_34_px_high_with_10_px_padding() {
    // Three plain rows, none selected
    let harness = draw_list(None);
    let seen = harness.state();
    let row = harness.get_by(|n| n.author_id() == Some("s-a")).rect();
    assert!(
        (row.height() - 34.0).abs() < 0.5,
        "the row is {} high",
        row.height()
    );
    let label = text_shape(seen, "Alpha");
    assert!(
        (label.pos.x - row.left() - 10.0).abs() < 0.5,
        "label is {} px from the row's edge",
        label.pos.x - row.left()
    );
    assert_eq!(
        label.galley.job.sections[0].format.font_id.size, 13.0,
        "label size"
    );
}

/// Covers: [UI-K-5-03] `.li.on` (`sharex-design.html:405`): the selected row has the accent-subtle fill and a 3 px accent bar at its left edge, 7 px from the top and the bottom; the label keeps the text colour; a hovered row has the control hover fill.
#[test]
fn the_selected_list_row_has_the_tint_and_a_3_px_accent_bar() {
    let mut harness = draw_list(Some(1));
    let theme = dark();
    let p = theme.palette();
    let row = harness.get_by(|n| n.author_id() == Some("s-b")).rect();
    let seen = harness.state();
    assert_eq!(fill_of(seen, row), theme.accent.subtle, "selected row fill");
    // The bar: 3 px wide at the row's left edge, 7 px short of the top and the bottom
    let bar = seen
        .shapes
        .iter()
        .find_map(|s| {
            // A filled rectangle in the accent that is 3 px wide
            if let Shape::Rect(r) = s {
                return (r.fill == theme.accent.start && (r.rect.width() - 3.0).abs() < 0.1)
                    .then_some(r.rect);
            }
            None
        })
        .expect("the accent bar");
    assert!(
        (bar.left() - row.left()).abs() < 0.5,
        "bar x {}",
        bar.left() - row.left()
    );
    assert!(
        (bar.top() - row.top() - 7.0).abs() < 0.5 && (row.bottom() - bar.bottom() - 7.0).abs() < 0.5,
        "bar spans {} to {}",
        bar.top() - row.top(),
        row.bottom() - bar.bottom()
    );
    assert_eq!(
        text_shape(seen, "Beta").galley.job.sections[0].format.color,
        p.text,
        "selected label colour"
    );
    // A pointer over another row paints the control hover fill
    let other = harness.get_by(|n| n.author_id() == Some("s-c")).rect();
    harness.hover_at(other.center());
    harness.run();
    assert_eq!(
        fill_of(harness.state(), other),
        p.control_hover,
        "hovered row fill"
    );
}

/// Covers: [UI-K-5-04] `.tree .ti.child::before` (`sharex-design.html:413`): a child row is 22 px in from its parent and has a 1 px line in the border colour 12 px left of it, as high as the row.
#[test]
fn a_tree_child_row_has_the_vertical_guide_line() {
    let harness = draw(|ui, theme, _| {
        // One page with one child
        let mut page = TreeNode::leaf("page", "Page");
        page.children = vec![TreeNode::leaf("child", "Child")];
        tree(ui, theme, "s-tree", "Pages", &[page], None);
    });
    let seen = harness.state();
    let border = dark().palette().border;
    let child = harness.get_by(|n| n.author_id() == Some("child")).rect();
    let parent = harness.get_by(|n| n.author_id() == Some("page")).rect();
    assert!(
        (child.left() - parent.left() - 22.0).abs() < 0.5,
        "child is {} px in",
        child.left() - parent.left()
    );
    // The line: a thin rectangle or segment at x = child left - 12
    let line = seen.shapes.iter().any(|s| {
        // A 1 px wide filled rectangle in the border colour
        if let Shape::Rect(r) = s {
            return r.fill == border
                && (r.rect.width() - 1.0).abs() < 0.1
                && (r.rect.left() - (child.left() - 12.0)).abs() < 0.6
                && (r.rect.height() - child.height()).abs() < 0.6;
        }
        // Or a 1 px stroke
        if let Shape::LineSegment { points, stroke } = s {
            return stroke.color == border
                && stroke.width == 1.0
                && (points[0].x - (child.left() - 12.0)).abs() < 1.0
                && (points[0].y - points[1].y).abs() >= child.height() - 0.6;
        }
        false
    });
    assert!(line, "no guide line 12 px left of the child row");
}

/// Covers: [UI-K-5-05] `.menu .mi` (`sharex-design.html:418-420`): menu rows are 30 px high with the label 10 px from the edge; the hovered row has the accent gradient and its label the accent ink.
#[test]
fn a_menu_row_is_30_px_high_and_the_hovered_row_has_the_accent_gradient() {
    let mut harness = draw(|ui, theme, _| {
        // Two plain commands
        ui.set_width(220.0);
        let item = |id, label| {
            MenuEntry::Item(MenuItem {
                id,
                label,
                icon: None,
                shortcut: None,
                kind: MenuKind::Normal,
                enabled: true,
            })
        };
        menu_list(
            ui,
            theme,
            "s-menu",
            &[item("s-m1", "Copy"), item("s-m2", "Paste")],
        );
    });
    let row = harness.get_by(|n| n.author_id() == Some("s-m1")).rect();
    assert!(
        (row.height() - 30.0).abs() < 0.5,
        "the row is {} high",
        row.height()
    );
    let label = text_shape(harness.state(), "Copy");
    assert!(
        (label.pos.x - row.left() - 10.0).abs() < 0.5,
        "label is {} px from the edge",
        label.pos.x - row.left()
    );
    // Under the pointer: a gradient mesh over the row and the accent ink on the label
    let hovered = harness.get_by(|n| n.author_id() == Some("s-m2")).rect();
    harness.hover_at(hovered.center());
    harness.run();
    let seen = harness.state();
    let mesh = seen.shapes.iter().any(|s| matches!(s, Shape::Mesh(m) if m.calc_bounds().intersects(hovered) && m.calc_bounds().height() >= hovered.height() - 1.0));
    assert!(mesh, "no gradient mesh over the hovered row");
    assert_eq!(
        text_shape(seen, "Paste").galley.job.sections[0].format.color,
        dark().accent.foreground,
        "hovered label colour"
    );
}

// ------------------------------------------------------------------------------------------------------ K-6 type weights, scroll bars, toast

/// The font family of the text `wanted` painted by `seen`.
fn family_of(seen: &Seen, wanted: &str) -> egui::FontFamily {
    text_shape(seen, wanted).galley.job.sections[0]
        .format
        .font_id
        .family
        .clone()
}

/// Covers: [UI-K-6-01] The weights of the design (`sharex-design.html:326,345,378,389,411`): a checkbox label is 400, a button label 500, a field label 500, a list row 400, a tree page 500, a card title 600.
#[test]
fn the_label_roles_use_the_weights_of_the_design() {
    let harness = draw(|ui, theme, _| {
        // One of each role in one column
        ui.set_width(300.0);
        let mut on = false;
        toggle(
            ui,
            theme,
            "s-chk",
            "Check label",
            &mut on,
            ToggleKind::Checkbox,
            true,
        );
        button(
            ui,
            theme,
            "s-btn",
            "Button label",
            ButtonVariant::Default,
            false,
            true,
        );
        field(ui, theme, "Field label", None, |ui| {
            ui.label("x");
        });
        let items = [ListItem {
            id: "s-a",
            label: "List row",
        }];
        list_box(ui, theme, "s-list", "Items", &items, None);
        tree(
            ui,
            theme,
            "s-tree",
            "Pages",
            &[TreeNode::leaf("p", "Tree page")],
            None,
        );
        card_action(
            ui,
            theme,
            &CardActionSpec {
                id: "s-card",
                title: "Card title",
                icon: None,
            },
            |_| (),
            |_| (),
        );
    });
    let seen = harness.state();
    // Each role against its weight
    for (text, weight) in [
        ("Check label", 400),
        ("Button label", 500),
        ("Field label", 500),
        ("List row", 400),
        ("Tree page", 500),
        ("Card title", 600),
    ] {
        assert_eq!(
            family_of(seen, text),
            sx_ui_kit::fonts::weight_family(weight),
            "`{text}` is not at weight {weight}"
        );
    }
}

/// Covers: [UI-S-04-41] The page rows of the settings navigation are regular (old pictures `s-set-01*`, `s-set-02*`): `$TS`
/// draws them as `<button class="ti">`, and `.tree button.ti { font: inherit }` puts them back to the body weight 400, parents
/// and children alike (the plain `Tree` of rows keeps 500, UI-K-6-01).
#[test]
fn the_settings_navigation_rows_are_regular() {
    let harness = draw(|ui, theme, _| {
        ui.set_width(220.0);
        let nodes = [TreeNode {
            children: vec![TreeNode::leaf("c", "Child page")],
            ..TreeNode::leaf("p", "Parent page")
        }];
        let spec = SettingsNavSpec {
            id: "s-nav",
            search_label: "Search settings",
            tree_label: "Pages",
        };
        settings_navigation(ui, theme, &spec, &nodes, None);
    });
    let seen = harness.state();
    // Both levels are at the body weight
    for text in ["Parent page", "Child page"] {
        assert_eq!(
            family_of(seen, text),
            sx_ui_kit::fonts::weight_family(400),
            "`{text}` is not at weight 400"
        );
    }
}

/// The scroll bar handles the frame painted: filled rectangles up to 10 px wide that touch the right edge of the 500 px window.
fn scroll_handles(seen: &Seen) -> Vec<Rect> {
    seen.shapes
        .iter()
        .filter_map(|s| {
            // A visible (not transparent) thin rectangle at the right edge
            if let Shape::Rect(r) = s {
                return (r.fill.a() > 0
                    && r.rect.width() <= 10.0
                    && r.rect.right() > 485.0
                    && r.rect.height() < 380.0)
                    .then_some(r.rect);
            }
            None
        })
        .collect()
}

/// Covers: [UI-K-6-02] The page of a settings window shows its scroll bar while its content is taller than the window (the old `.page { overflow: auto }`), without a mouse over it.
#[test]
fn the_settings_page_shows_its_scroll_bar_when_the_content_overflows() {
    let harness = draw(|ui, theme, _| {
        // A page taller than the 400 px window
        settings_page(ui, theme, |ui| {
            ui.allocate_space(Vec2::new(100.0, 1200.0));
        });
    });
    assert!(
        !scroll_handles(harness.state()).is_empty(),
        "no scroll bar handle at the right edge"
    );
    // The old page's bar is Chromium's classic one: a 15 px track in the dark grey (45) at the right edge of the area (the harness insets
    // its area 8 px from the 500 px window) with an 8 px handle (107) in it
    let filled: Vec<(egui::Rect, u8)> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Plain filled rectangles with their grey level
            if let Shape::Rect(r) = s {
                return (r.fill.a() > 0 && r.fill.r() == r.fill.g()).then_some((r.rect, r.fill.r()));
            }
            None
        })
        .collect();
    assert!(
        filled
            .iter()
            .any(|(rect, grey)| *grey == 45 && rect.width() == 15.0 && rect.right() == 492.0),
        "no 15 px track at the right edge: {filled:?}"
    );
    assert!(
        filled
            .iter()
            .any(|(rect, grey)| *grey == 107 && rect.width() == 8.0),
        "no 8 px handle: {filled:?}"
    );
}

/// Covers: [UI-K-6-03] The settings navigation scrolls and shows its bar when the page tree is taller than the column (40 pages in the old window).
#[test]
fn the_settings_navigation_scrolls_and_shows_its_scroll_bar() {
    // Thirty pages, more than the 400 px window holds
    let nodes: Vec<TreeNode> = (0..30)
        .map(|n| TreeNode::leaf(&format!("n{n}"), &format!("Page {n}")))
        .collect();
    let harness = draw(move |ui, theme, _| {
        let spec = SettingsNavSpec {
            id: "s-nav",
            search_label: "Search settings",
            tree_label: "Pages",
        };
        // The column (`settings_nav`) holds the scroll area: the bar sits at the column's right edge, inside its 240 px
        settings_nav(ui, theme, "nav-panel", |ui| {
            settings_navigation(ui, theme, &spec, &nodes, Some("n0"));
        });
    });
    // An 8 px handle in the track at the right edge of the column (the harness insets the window's content by 8 px)
    let handles: Vec<Rect> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // The 8 px wide handle grey
            if let Shape::Rect(r) = s {
                return (r.fill == Color32::from_gray(107)
                    && r.rect.width() == 8.0
                    && r.rect.right() > 225.0
                    && r.rect.right() < 248.0)
                    .then_some(r.rect);
            }
            None
        })
        .collect();
    assert!(
        !handles.is_empty(),
        "no scroll bar handle at the right edge of the column"
    );
}

/// Covers: [UI-S-02-07] the classic scroll bar of the old flyout (`s-shell-03`): a 15 px track in the track colour (dark: 45) at the
/// right edge of the scrolled area, always drawn while the content overflows, with an 8 px handle (dark: 107) 4 px inside it.
#[test]
fn the_classic_scroll_bar_has_a_15_px_track_and_an_8_px_handle() {
    let harness = draw(|ui, theme, _| {
        // A 200 px high area holding 600 px of content: it overflows, so the bar shows
        classic_scroll_area(ui, theme, 200.0, |ui| {
            ui.allocate_space(Vec2::new(100.0, 600.0));
        });
    });
    let filled = |color: Color32| -> Vec<Rect> {
        harness
            .state()
            .shapes
            .iter()
            .filter_map(|s| {
                // Only filled rectangles of that colour
                if let Shape::Rect(r) = s
                    && r.fill == color
                {
                    // This one is wanted
                    return Some(r.rect);
                }
                None
            })
            .collect()
    };
    let tracks = filled(Color32::from_gray(45));
    let handles = filled(Color32::from_gray(107));
    // The widest rectangle in the track colour is the track
    let track = tracks
        .iter()
        .copied()
        .max_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("a track");
    assert_eq!(track.width(), 15.0, "track {track:?} among {tracks:?}");
    assert_eq!(handles.len(), 1, "one handle: {handles:?}");
    assert_eq!(handles[0].width(), 8.0, "handle {:?}", handles[0]);
    assert_eq!(
        handles[0].left() - track.left(),
        4.0,
        "handle in track {:?} {:?}",
        handles[0],
        track
    );
}

/// The frame of a classic scroll bar in `mode`: 200 px of viewport, 600 px of content, the shapes of what was painted.
fn classic_bar_shapes(mode: Mode) -> Vec<Shape> {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(500.0, 400.0))
        .build_ui_state(
            move |ui, seen: &mut Seen| {
                let theme = Theme::new(mode, Accent::default_accent());
                theme.apply(ui.ctx());
                // A 200 px high area holding 600 px of content: it overflows, so the bar shows
                classic_scroll_area(ui, &theme, 200.0, |ui| {
                    ui.allocate_space(Vec2::new(100.0, 600.0));
                });
                // The shapes are handed over at the end of the pass, so read them before the frame ends
                let layer = ui.layer_id();
                let mut shapes = Vec::new();
                ui.ctx().graphics(|g| {
                    // Only the layer of the root ui holds the bar
                    if let Some(list) = g.get(layer) {
                        list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                    }
                });
                seen.shapes = shapes;
            },
            Seen::default(),
        );
    harness.run();
    harness.run();
    harness.state().shapes.clone()
}

/// Covers: [UI-S-04-23] The classic bar's track has the 1 px lines Chromium draws at its two sides (old pictures `s-set-01-advanced`, `s-set-02-image`): a
/// left line (dark 61, light 232) and a right line (dark 81, light 237), each as high as the track and 1 px wide, the track colour between them.
#[test]
fn the_classic_scroll_bar_track_has_a_line_at_each_side() {
    // Dark and light, each with the grey values measured in the old pictures
    for (mode, left, right) in [(Mode::Dark, 61u8, 81u8), (Mode::Light, 232, 237)] {
        let shapes = classic_bar_shapes(mode);
        let lines = |grey: u8| -> Vec<Rect> {
            shapes
                .iter()
                .filter_map(|s| {
                    // A filled rectangle of that grey, 1 px wide and as high as the viewport
                    if let Shape::Rect(r) = s {
                        return (r.fill == Color32::from_gray(grey)
                            && r.rect.width() == 1.0
                            && r.rect.height() == 200.0)
                            .then_some(r.rect);
                    }
                    None
                })
                .collect()
        };
        let (l, r) = (lines(left), lines(right));
        assert_eq!((l.len(), r.len()), (1, 1), "{mode:?}: left {l:?} right {r:?}");
        // They are the two ends of the 15 px track: 14 px apart
        assert_eq!(
            r[0].left() - l[0].left(),
            14.0,
            "{mode:?}: left {l:?} right {r:?}"
        );
    }
}

/// Covers: [UI-S-04-24] The settings navigation column scrolls as a whole, the search box with the tree (old picture `s-set-02-image`: the bar's track runs the full height of the
/// column from the top edge, the search box 12 px in), and the first page row is 10 px under the search box.
#[test]
fn the_navigation_column_scrolls_as_a_whole_with_a_10_px_gap_under_the_search_box() {
    // Thirty pages, more than the 400 px window holds
    let nodes: Vec<TreeNode> = (0..30)
        .map(|n| TreeNode::leaf(&format!("n{n}"), &format!("Page {n}")))
        .collect();
    let harness = draw(move |ui, theme, _| {
        let spec = SettingsNavSpec {
            id: "s-nav",
            search_label: "Search settings",
            tree_label: "Pages",
        };
        settings_nav(ui, theme, "nav-panel", |ui| {
            settings_navigation(ui, theme, &spec, &nodes, Some("n0"));
        });
    });
    // The track (the 15 px rectangle in the track grey) starts at the top of the column, above the search box
    let track = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // The 15 px wide rectangle in the dark track colour
            if let Shape::Rect(r) = s {
                return (r.fill == Color32::from_gray(45) && r.rect.width() == 15.0).then_some(r.rect);
            }
            None
        })
        .next()
        .expect("a track");
    let search = harness.get_by(|n| n.author_id() == Some("s-nav-search")).rect();
    assert!(
        track.top() < search.top(),
        "track {track:?}, search box {search:?}"
    );
    // The first page row is 10 px under the search box's frame (the node is the edit area inside the 1 px border)
    let first = harness.get_by_label("Page 0").rect();
    assert!(
        (first.top() - (search.bottom() + 1.0) - 10.0).abs() < 0.5,
        "search {search:?}, first row {first:?}"
    );
}

/// Covers: [UI-S-04-05] A disabled field is drawn at full strength as `.input.disabled` says: the disabled fill, the usual border and the disabled text colour (the old picture's field: fill 28,29,33, border 52,53,61, text 86,89,99), not faded.
#[test]
fn a_disabled_number_field_keeps_its_border_and_takes_the_disabled_fill() {
    let harness = draw(|ui, theme, _| {
        // A disabled number field holding a value
        let spec = NumberFieldSpec {
            id: "s-n",
            label: "Maximum number of tasks to save:",
            min: 0.0,
            max: 10.0,
            step: 1.0,
            enabled: false,
            width: 120.0,
            suffix: None,
        };
        let mut value = 3.0;
        number_field(ui, theme, &spec, &mut value);
    });
    let p = Theme::new(Mode::Dark, Accent::default_accent()).palette();
    // The frame: a rectangle filled with the disabled colour whose 1 px border is the control border, both opaque
    let frames: Vec<(Color32, Color32)> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only rectangles carry a frame
            if let Shape::Rect(r) = s {
                return Some((r.fill, r.stroke.color));
            }
            None
        })
        .collect();
    assert!(
        frames.contains(&(p.control_disabled, p.control_border)),
        "no opaque frame with fill {:?} and border {:?}: {frames:?}",
        p.control_disabled,
        p.control_border
    );
}

/// Covers: [UI-S-04-42] A number field prints its value as the old number box does (`value={value}`, old picture
/// `s-set-02-capture`: the delay box reads "0", not "0.0"): the shortest form, rounded to the step's digits.
#[test]
fn a_number_field_prints_the_shortest_form_of_its_value() {
    let harness = draw(|ui, theme, _| {
        // Three boxes whose step has one decimal: a whole value, a half and a two-digit value
        for (id, value) in [("s-a", 0.0), ("s-b", 1.5), ("s-c", 20.0)] {
            let spec = NumberFieldSpec {
                id,
                label: id,
                min: 0.0,
                max: 60.0,
                step: 0.1,
                enabled: true,
                width: 110.0,
                suffix: None,
            };
            let mut value = value;
            number_field(ui, theme, &spec, &mut value);
        }
    });
    let painted: Vec<String> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only text shapes carry the value
            if let Shape::Text(t) = s {
                return Some(t.galley.job.text.clone());
            }
            None
        })
        .collect();
    // Each value in its shortest form
    for text in ["0", "1.5", "20"] {
        assert!(painted.iter().any(|t| t == text), "{text:?} not in {painted:?}");
    }
}

/// Covers: [UI-S-04-07] A select is the old `.select` (`s-set-01`, 260 px): the text starts 11 px from the left edge (1 px border + 10 px padding), the
/// 14 px chevron's box ends 11 px from the right edge, and a text too long for the room between them is cut with "…" (the old "Clipboard upload with
/// content vie…") instead of running under the chevron (the test's text is longer than the old one: it must not fit in 260 px).
#[test]
fn a_select_pads_its_text_and_cuts_a_long_one_with_an_ellipsis() {
    let harness = draw(|ui, theme, seen| {
        let options = [
            SelectOption {
                label: "Open main window",
                enabled: true,
            },
            SelectOption {
                label: "Clipboard upload with content viewer and a much longer tail",
                enabled: true,
            },
        ];
        // Two selects, 260 px wide, the second showing the long option
        for (n, id) in ["s-short", "s-long"].into_iter().enumerate() {
            let spec = SelectSpec {
                id,
                label: "Job",
                options: &options,
                placeholder: "",
                enabled: true,
                width: 260.0,
            };
            let mut chosen = Some(n);
            let picked = ui.scope(|ui| {
                select(ui, theme, &spec, &mut chosen);
            });
            // The first select is remembered as the short one, the second as the long one
            let name = if n == 0 { "short" } else { "long" };
            seen.rects.insert(name, picked.response.rect);
        }
    });
    let seen = harness.state();
    let short = seen.rects["short"];
    // The short text sits 11 px from the left edge
    let text = text_shape(seen, "Open main window");
    assert_eq!(
        text.pos.x - short.left(),
        11.0,
        "the text starts {} px from the left edge",
        text.pos.x - short.left()
    );
    // The long one is cut (the galley keeps the whole text, the painted line ends with the ellipsis)
    let long = seen.rects["long"];
    let cut = seen
        .shapes
        .iter()
        .find_map(|s| {
            // The text shape of the long option
            if let Shape::Text(t) = s {
                return t.galley.text().starts_with("Clipboard upload").then(|| t.clone());
            }
            None
        })
        .expect("the long option was painted");
    // The painted line ends with the ellipsis glyph
    let last = cut
        .galley
        .rows
        .first()
        .and_then(|row| row.glyphs.last())
        .map(|g| g.chr);
    assert_eq!(
        last,
        Some('…'),
        "the long option's line does not end with an ellipsis"
    );
    // Room: from 11 px in to 6 px before the 14 px chevron, which ends 11 px from the right edge
    let room = long.width() - 11.0 - (11.0 + 14.0 + 6.0);
    assert!(
        cut.galley.size().x <= room + 0.5,
        "the cut text is {} px wide, the room is {room}",
        cut.galley.size().x
    );
}

/// Covers: [UI-S-04-09] A colour input is the old `.picker` (`s-set-01-theme`, `#0000C0`): one 34 px frame 125 px wide (1 px border, 6 px, a 22 px swatch with
/// a 1 px border, 8 px, the hex in 13 px / 500, 8 px, a 12 px chevron, 8 px, 1 px border), not a swatch beside a text field.
#[test]
fn a_colour_input_is_one_picker_frame_with_the_swatch_the_hex_and_a_chevron() {
    let harness = draw(|ui, theme, seen| {
        let spec = ColorInputSpec {
            id: "s-colour",
            label: "Accent color:",
            enabled: true,
        };
        let mut colour = Color32::from_rgb(0, 0, 0xC0);
        // The frame is what the widget's response covers
        let picked = color_input(ui, theme, &spec, &mut colour);
        seen.rects.insert("picker", picked.rect);
    });
    let seen = harness.state();
    let frame = seen.rects["picker"];
    assert_eq!(frame.height(), 34.0, "the picker frame {frame:?}");
    // The text's width decides the frame's: 66 px of border, padding, swatch, gaps and chevron around it
    let hex = text_shape(seen, "#0000C0");
    let text_w = hex.galley.size().x;
    assert!(
        (frame.width() - (66.0 + text_w)).abs() <= 1.0,
        "the frame is {} px wide, 66 + the {text_w} px text expected",
        frame.width()
    );
    // The swatch: a 22 px square 7 px inside the frame (1 px border + 6 px padding), filled with the colour
    let swatch = seen
        .shapes
        .iter()
        .find_map(|s| {
            // A rectangle filled with the colour
            if let Shape::Rect(r) = s {
                return (r.fill == Color32::from_rgb(0, 0, 0xC0)).then_some(r.rect);
            }
            None
        })
        .expect("the swatch was painted");
    assert_eq!(
        [swatch.left() - frame.left(), swatch.width(), swatch.height()],
        [7.0, 22.0, 22.0],
        "the swatch {swatch:?} in {frame:?}"
    );
    // The hex starts 8 px after the swatch
    assert!(
        (hex.pos.x - (swatch.right() + 8.0)).abs() <= 1.0,
        "the hex starts at {}, the swatch ends at {}",
        hex.pos.x,
        swatch.right()
    );
    // A textured 12 px chevron whose box ends 9 px (1 px border + 8 px padding) before the frame's right edge
    let chevron = seen
        .shapes
        .iter()
        .find_map(|s| {
            // A textured 12 px rectangle
            if let Shape::Rect(r) = s {
                return (r.brush.is_some() && (r.rect.width() - 12.0).abs() < 0.5).then_some(r.rect);
            }
            None
        })
        .expect("the chevron was painted");
    assert!(
        (frame.right() - chevron.right() - 9.0).abs() <= 0.5,
        "the chevron {chevron:?} in {frame:?}"
    );
}

/// Covers: [UI-S-04-37] no scroll area fades the content at its edge: the old windows are Chromium's, whose scrolled lists cut a row at the
/// edge with its full brightness (picture `s-set-02d`: the last, half-visible row of the toolbar list is as bright as the others), so the
/// theme switches egui's edge fade (default strength 0.5) off for every area.
#[test]
fn a_scroll_area_does_not_fade_its_edge() {
    let ctx = egui::Context::default();
    // 1. The theme is installed as every window installs it
    Theme::new(Mode::Dark, Accent::default_accent()).apply(&ctx);
    // 2. The strength of the fade is zero in the style every area reads
    let strength = ctx.global_style().spacing.scroll.fade.strength;
    assert!(
        strength <= 0.0,
        "scroll areas fade their edge with strength {strength}"
    );
}

/// Covers: [UI-S-09-13][F-WIDGETS-NUMBER] typed text survives leaving the field with a click on another widget: the value is
/// committed (`NumberField` calls `onChange` on every keystroke, `fields.tsx:196`, so no typing is ever lost)
#[test]
fn a_number_field_keeps_its_typed_text_when_another_field_is_clicked() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(400.0, 200.0))
        .build_ui_state(
            |ui, values: &mut (f64, f64)| {
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                let spec = |id| NumberFieldSpec {
                    id,
                    label: "n",
                    min: 0.0,
                    max: 100.0,
                    step: 1.0,
                    enabled: true,
                    width: 120.0,
                    suffix: None,
                };
                number_field(ui, &theme, &spec("s-a"), &mut values.0);
                number_field(ui, &theme, &spec("s-b"), &mut values.1);
            },
            (5.0, 6.0),
        );
    h.run();
    // Type a new value into the first field and leave it with the pointer
    h.get_by(|n| n.author_id() == Some("s-a")).click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by(|n| n.author_id() == Some("s-a")).type_text("40");
    h.run();
    // A real pointer press on the second field
    let at = h.get_by(|n| n.author_id() == Some("s-b")).rect().center();
    // Press, then release
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
    h.run();
    assert_eq!(*h.state(), (40.0, 6.0));
}

/// Covers: [UI-S-10-27] a text area of only a few rows is still 80 px high (`.textarea { min-height: 80px }`; old picture
/// `s-tool-13`: the prompt box of 3 rows), while one of six rows keeps its own height
#[test]
fn a_text_area_is_at_least_80_high() {
    // Two areas: one of 3 rows, one of 6 rows
    let heights: Vec<f32> = [3_usize, 6]
        .into_iter()
        .map(|rows| {
            let harness = draw(move |ui, theme, _| {
                let spec = TextAreaSpec {
                    id: "s-rows",
                    label: "Rows",
                    hint: "",
                    rows,
                    read_only: false,
                    mono: false,
                    enabled: true,
                    width: 300.0,
                };
                ui.set_width(300.0);
                let mut text = String::new();
                text_area(ui, theme, &spec, &mut text);
            });
            area_frame(&harness).height()
        })
        .collect();
    assert!((heights[0] - 80.0).abs() < 0.5, "3 rows: {}", heights[0]);
    assert!((heights[1] - 126.0).abs() < 0.5, "6 rows: {}", heights[1]);
}

/// Covers: [UI-S-10-34] an inset list that fills (`.list.grow`) is as high as the room it is given, with few rows and with many
/// (the image list of the GIF maker, old picture `s-tool-18`: an empty box down to the hint)
#[test]
fn a_filling_list_takes_the_room_it_is_given() {
    // Two lists in a 300 high box: one with a single row, one with a hundred
    let heights: Vec<f32> = [1_usize, 100]
        .into_iter()
        .map(|count| {
            let harness = draw(move |ui, theme, _| {
                let names: Vec<String> = (0..count).map(|i| format!("row {i}")).collect();
                let ids: Vec<String> = (0..count).map(|i| format!("s-row-{i}")).collect();
                let rows: Vec<ListRow<'_>> = names
                    .iter()
                    .zip(&ids)
                    .map(|(label, id)| ListRow {
                        id,
                        label,
                        icon: None,
                        rule: false,
                        detail: None,
                    })
                    .collect();
                ui.set_width(300.0);
                // The room the list is given
                ui.allocate_ui_with_layout(
                    Vec2::new(300.0, 300.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        inset_filling_list_box(ui, theme, ("s-list", "Items"), &rows, None);
                    },
                );
            });
            frames_of(harness.state(), dark().palette().border)
                .first()
                .copied()
                .expect("the list frame")
                .height()
        })
        .collect();
    assert!((heights[0] - 300.0).abs() < 1.5, "one row: {}", heights[0]);
    assert!((heights[1] - 300.0).abs() < 1.5, "a hundred rows: {}", heights[1]);
}

/// Covers: [UI-S-10-38] `.badge.success`: the pill is the success colour at 16 % and its words are in the success colour
#[test]
fn a_success_badge_is_green_ink_on_a_light_green_pill() {
    let harness = draw(|ui, theme, _seen| {
        badge_success(ui, theme, "s-ok", "Ready");
    });
    let seen = harness.state();
    let success = Theme::new(Mode::Dark, Accent::default_accent()).palette().success;
    // The pill: a 22 px high rectangle of the success colour at 16 % (alpha 41 of 255), within one level per channel
    let pill = rects_of(seen)
        .into_iter()
        .find(|r| (r.rect.height() - 22.0).abs() < 0.01)
        .expect("a 22 px pill");
    let expected = Color32::from_rgba_unmultiplied(success.r(), success.g(), success.b(), 41);
    let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        near(pill.fill.r(), expected.r())
            && near(pill.fill.g(), expected.g())
            && near(pill.fill.b(), expected.b())
            && near(pill.fill.a(), expected.a()),
        "the pill {:?}, expected {expected:?}",
        pill.fill
    );
    // The words in the success colour
    let ink = seen.shapes.iter().find_map(|s| {
        // Only the text shape of the badge
        if let Shape::Text(t) = s {
            return (t.galley.text() == "Ready").then_some(t.fallback_color);
        }
        None
    });
    assert_eq!(ink, Some(success));
}

/// Covers: [UI-S-10-43] the toolbar band of a tool window is its row, 6 px of padding above and below, and the 1 px line under them
/// (`.toolbar { padding: 6px 10px; border-bottom: 1px }`): 47 px for a 34 px row, as in the old pictures `s-tool-09` and `s-tool-21`
#[test]
fn the_toolbar_band_is_its_row_the_padding_and_the_line() {
    let harness = draw(|ui, theme, _| {
        let spec = ToolSpec {
            id: "s-band",
            toolbar: Some(34.0),
            left: None,
            right: None,
            footer: false,
            main: Pane {
                width: 0.0,
                pad: 16,
                gap: 8.0,
            },
        };
        tool_frame(ui, theme, &spec, |ui, part| {
            // Only the bar has something in it
            if part == ToolPart::Toolbar {
                ui.label("bar");
            }
        });
    });
    let toolbar = dark().palette().bg_toolbar;
    let band = rects_of(harness.state())
        .into_iter()
        .find(|r| r.fill == toolbar)
        .expect("the band is painted in the toolbar colour");
    assert!(
        (band.rect.height() - 47.0).abs() < 0.01,
        "the band {:?}",
        band.rect
    );
}

/// Covers: [UI-S-10-46] a card laid out as a row (`.card.tool-inspect-head`) has 12 px of padding inside its border, its parts sit on
/// one middle line 12 px apart: a 44 px tile and a 20 px high part make a card 70 px high
#[test]
fn a_row_card_has_twelve_px_of_padding_and_its_parts_twelve_px_apart() {
    let harness = draw(|ui, theme, seen| {
        let card = card_row(ui, theme, |ui| {
            // A tile and a lower part
            let first = ui
                .allocate_exact_size(Vec2::new(44.0, 44.0), egui::Sense::hover())
                .0;
            let second = ui
                .allocate_exact_size(Vec2::new(50.0, 20.0), egui::Sense::hover())
                .0;
            seen.rects.insert("first", first);
            seen.rects.insert("second", second);
        });
        seen.rects.insert("card", card.response.rect);
    });
    let rects = &harness.state().rects;
    let (card, first, second) = (rects["card"], rects["first"], rects["second"]);
    // 1 px border and 12 px of padding at every side of the 44 px tile
    assert!((card.height() - 70.0).abs() < 0.01, "{card:?}");
    assert!(
        (first.left() - card.left() - 13.0).abs() < 0.01,
        "{first:?} in {card:?}"
    );
    assert!(
        (first.top() - card.top() - 13.0).abs() < 0.01,
        "{first:?} in {card:?}"
    );
    // The second part is 12 px from the first and on its middle line
    assert!((second.left() - first.right() - 12.0).abs() < 0.01, "{second:?}");
    assert!((second.center().y - first.center().y).abs() < 0.01, "{second:?}");
}

/// Covers: [UI-S-10-48] a flush list whose words are monospace (`ul.list.grow` of the clipboard viewer, rows `.mono.small`): the rows
/// touch the frame's border (1 px in), are 34 px high and carry their words in 12 px monospace
#[test]
fn a_flush_mono_list_has_rows_on_its_border_and_words_in_monospace() {
    let harness = draw(|ui, theme, _| {
        let rows = [
            ListRow {
                id: "s-a",
                label: "Text",
                icon: Some(Icon::FileText),
                rule: false,
                detail: None,
            },
            ListRow {
                id: "s-b",
                label: "Image",
                icon: Some(Icon::Image),
                rule: false,
                detail: None,
            },
        ];
        // A frame 300 wide and 200 high holds the list
        ui.allocate_ui_with_layout(
            Vec2::new(300.0, 200.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                flush_mono_list_box(ui, theme, ("s-list", "Formats"), &rows, Some(0));
            },
        );
    });
    let frame = frames_of(harness.state(), dark().palette().border)
        .first()
        .copied()
        .expect("the list frame");
    let row = harness.get_by(|n| n.author_id() == Some("s-a")).rect();
    // The row is inside the 1 px border and as wide as the frame leaves it
    assert!(
        (row.left() - frame.left() - 1.0).abs() < 0.6,
        "{row:?} in {frame:?}"
    );
    assert!(
        (row.top() - frame.top() - 1.0).abs() < 0.6,
        "{row:?} in {frame:?}"
    );
    assert!((row.height() - 34.0).abs() < 0.6, "{row:?}");
    // The words are 12 px monospace
    let font = harness.state().shapes.iter().find_map(|s| {
        // Only the text shape of the first row
        if let Shape::Text(t) = s {
            return (t.galley.text() == "Text").then(|| t.galley.job.sections[0].format.font_id.clone());
        }
        None
    });
    let font = font.expect("the words are painted");
    assert_eq!(font.family, egui::FontFamily::Monospace);
    assert!((font.size - 12.0).abs() < 0.01, "{font:?}");
}

/// Covers: [UI-S-10-49] a short text area (`<textarea class="input mono tool-fill">` of the clipboard viewer: two rows, no 80 px
/// minimum) is as high as it is told, 38 px, and is not made higher than that by its own minimum
#[test]
fn a_short_text_area_is_as_high_as_it_is_told() {
    let harness = draw(|ui, theme, _| {
        let spec = TextAreaSpec {
            id: "s-short",
            label: "Text",
            hint: "",
            rows: 1,
            read_only: true,
            mono: true,
            enabled: true,
            width: 300.0,
        };
        // One line of text in a column 300 wide; the area is told to be 38 px high
        let mut text = String::from("one line");
        ui.set_width(300.0);
        text_area_short(ui, theme, &spec, 38.0, &mut text);
    });
    let frames = frames_of(harness.state(), CONTROL_BORDER);
    assert_eq!(frames.len(), 1, "{frames:?}");
    assert!((frames[0].height() - 38.0).abs() < 0.6, "{:?}", frames[0]);
    assert!((frames[0].width() - 300.0).abs() < 0.6, "{:?}", frames[0]);
}

/// Covers: [UI-S-10-52] a card with its own padding (`.tool-monitor-panel { padding: 14px }`) keeps the card's border and the 12 px between
/// its rows: two 20 px rows make a card 2 + 28 + 20 + 12 + 20 = 82 px high
#[test]
fn a_card_can_have_its_own_padding() {
    let harness = draw(|ui, theme, seen| {
        let card = card_padded(ui, theme, 14.0, |ui| {
            // Two rows of 20 px
            let first = ui
                .allocate_exact_size(Vec2::new(100.0, 20.0), egui::Sense::hover())
                .0;
            let second = ui
                .allocate_exact_size(Vec2::new(100.0, 20.0), egui::Sense::hover())
                .0;
            seen.rects.insert("first", first);
            seen.rects.insert("second", second);
        });
        seen.rects.insert("card", card.response.rect);
    });
    let rects = &harness.state().rects;
    let (card, first, second) = (rects["card"], rects["first"], rects["second"]);
    assert!((card.height() - 82.0).abs() < 0.01, "{card:?}");
    assert!(
        (first.left() - card.left() - 15.0).abs() < 0.01,
        "{first:?} in {card:?}"
    );
    assert!((second.top() - first.bottom() - 12.0).abs() < 0.01, "{second:?}");
}

/// Covers: [UI-S-11-06] the step pills of the import wizard: `.badge.accent` is the accent colour with the accent's ink, `.badge.outline` has no
/// fill and a 1 px control border, both 22 high with 9 px at the sides of their words
#[test]
fn the_accent_and_outline_pills_have_their_own_look() {
    let harness = draw(|ui, theme, seen| {
        let accent = badge_accent(ui, theme, "s-accent", "What to import");
        let outline = badge_outline(ui, theme, "s-outline", "Source");
        seen.rects.insert("accent", accent.rect);
        seen.rects.insert("outline", outline.rect);
    });
    let seen = harness.state();
    let theme = dark();
    let (accent, outline) = (seen.rects["accent"], seen.rects["outline"]);
    assert!((accent.height() - 22.0).abs() < 0.01 && (outline.height() - 22.0).abs() < 0.01);
    // The accent pill is filled with the accent colour; the outline pill is not filled
    let fill_of = |rect: Rect| {
        rects_of(seen)
            .into_iter()
            .find(|r| (r.rect.min - rect.min).length() < 0.5 && (r.rect.size() - rect.size()).length() < 0.5)
            .map(|r| (r.fill, r.stroke.width, r.stroke.color))
    };
    let (accent_fill, _, _) = fill_of(accent).expect("the accent pill is painted");
    assert_eq!(accent_fill, theme.accent.start);
    let (outline_fill, width, colour) = fill_of(outline).expect("the outline pill is painted");
    assert_eq!(outline_fill, Color32::TRANSPARENT);
    assert!(
        (width - 1.0).abs() < 0.01 && colour == theme.palette().control_border,
        "{width} {colour:?}"
    );
    // The words of the accent pill are in the accent's ink
    let ink = seen.shapes.iter().find_map(|s| {
        // Only the text shape of the pill
        if let Shape::Text(t) = s {
            return (t.galley.text() == "What to import").then_some(t.fallback_color);
        }
        None
    });
    assert_eq!(ink, Some(theme.accent.foreground));
}
