//! Drawing of the monitor test window (S-TOOL-27): the pattern over the whole window and the floating control
//! panel. Every branch is one `render_*` call (convention §8); what to show was decided in `monitor_test_model`.
//!
//! Original: `MonitorTestWindow`. Ported from `$TS monitor-test-window.tsx`.

use super::monitor_test_model::{GRADIENTS, Keys, MOTIONS, MonitorTestAction, PATTERNS, key_actions};
use super::widgets::{Choice, Look, render_button, render_primary, render_select, render_text};
use egui::{Color32, Mesh, Pos2, Rect, Sense, Shape, Ui, WidgetInfo, accesskit, pos2, vec2};
use sx_tools_data::monitor_test::{
    GradientDirection, MONITOR_TEST_MODES, MonitorPattern, MonitorTestMode, MonitorTestState,
    MotionDirection, PaintCommand, Rgb, gradient_line, hex_of, monitor_test_commands, to_byte,
};
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::{ColorInputSpec, NumberFieldSpec, color_input, number_field};

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// The test state.
    pub state: &'a MonitorTestState,
    /// The distance a Motion pattern has travelled.
    pub offset: f64,
}

/// A number box: its id, label key and bounds.
struct NumberBox {
    id: &'static str,
    key: &'static str,
    min: f64,
    max: f64,
    step: f64,
}

/// The egui colour of a `rgb(r, g, b)` CSS colour; unreadable colours are transparent.
fn css_color(css: &str) -> Color32 {
    let inner = css
        .trim()
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or("");
    let parts: Vec<u8> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    // Three bytes make a colour
    match parts.as_slice() {
        [r, g, b] => Color32::from_rgb(*r, *g, *b),
        _ => Color32::TRANSPARENT,
    }
}

/// A colour channel group as an egui colour.
fn paint_rgb(c: &Rgb) -> Color32 {
    Color32::from_rgb(to_byte(c.r), to_byte(c.g), to_byte(c.b))
}

/// A gradient over `rect` between its two colours: each corner takes the colour at its place along the line.
fn paint_gradient(ui: &Ui, rect: Rect, line: [f32; 4], colors: (Color32, Color32)) {
    let [x0, y0, x1, y1] = line;
    let (dx, dy) = (x1 - x0, y1 - y0);
    let length = (dx * dx + dy * dy).max(f32::EPSILON);
    let mut mesh = Mesh::default();
    // One vertex per corner, shaded by its projection on the gradient line
    for (fx, fy) in [(0.0_f32, 0.0_f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let t = (((fx - x0) * dx + (fy - y0) * dy) / length).clamp(0.0, 1.0);
        let at = pos2(rect.left() + fx * rect.width(), rect.top() + fy * rect.height());
        mesh.colored_vertex(at, colors.0.lerp_to_gamma(colors.1, t));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

/// One paint command over the window.
fn render_command(ui: &Ui, rect: Rect, command: &PaintCommand) {
    // Rectangles are filled; a gradient fills the whole surface
    match command {
        PaintCommand::Rect {
            x,
            y,
            width,
            height,
            fill,
        } => render_fill_rect(ui, rect, [*x, *y, *width, *height], fill),
        PaintCommand::Gradient {
            x0,
            y0,
            x1,
            y1,
            from,
            to,
            width,
            height,
        } => render_fill_gradient(ui, rect, ([*x0, *y0, *x1, *y1], [*width, *height]), (from, to)),
    }
}

/// A filled rectangle given as `[x, y, width, height]` in window units, kept inside the window.
fn render_fill_rect(ui: &Ui, rect: Rect, [x, y, width, height]: [f64; 4], fill: &str) {
    // Window units → screen points: offset by the window's top-left corner
    let area = Rect::from_min_size(
        rect.min + vec2(x as f32, y as f32),
        vec2(width as f32, height as f32),
    );
    ui.painter()
        .rect_filled(area.intersect(rect), 0.0, css_color(fill));
}

/// A gradient whose line `[x0, y0, x1, y1]` is given in surface units; `([line], [width, height])` scales it to 0..1.
fn render_fill_gradient(
    ui: &Ui,
    rect: Rect,
    (line, [width, height]): ([f64; 4], [f64; 2]),
    (from, to): (&str, &str),
) {
    // Divide by the surface size so the line is relative to the rectangle that is painted
    let unit = [
        (line[0] / width) as f32,
        (line[1] / height) as f32,
        (line[2] / width) as f32,
        (line[3] / height) as f32,
    ];
    paint_gradient(ui, rect, unit, (css_color(from), css_color(to)));
}

/// The pattern over the whole window.
fn render_surface(ui: &mut Ui, draw: &Draw<'_>) {
    let rect = ui.ctx().content_rect();
    let commands = monitor_test_commands(
        draw.state,
        f64::from(rect.width()),
        f64::from(rect.height()),
        draw.offset,
    );
    // One command at a time, in order
    for command in &commands {
        render_command(ui, rect, command);
    }
}

/// The label key of a mode.
fn mode_key(mode: MonitorTestMode) -> &'static str {
    // One text per mode
    match mode {
        MonitorTestMode::Grayscale => "mt-mode-grayscale",
        MonitorTestMode::Rgb => "mt-mode-rgb",
        MonitorTestMode::Gradient => "mt-mode-gradient",
        MonitorTestMode::Pattern => "mt-mode-pattern",
        MonitorTestMode::Motion => "mt-mode-motion",
    }
}

/// One mode button; the current one carries the accent.
fn render_mode(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>, mode: MonitorTestMode) {
    let id = format!("mt-mode-{}", mode_key(mode).trim_start_matches("mt-mode-"));
    let target = (id.as_str(), mode_key(mode));
    // The chosen mode is the primary button
    if draw.state.mode == mode {
        render_primary(ui, &draw.look, out, target, MonitorTestAction::Mode(mode), true);
    } else {
        render_button(ui, &draw.look, out, target, MonitorTestAction::Mode(mode), true);
    }
}

/// A number box that reports the new value through `make`.
fn render_number(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<MonitorTestAction>,
    nb: &NumberBox,
    (value, make): (f64, fn(f64) -> MonitorTestAction),
) {
    let label = draw.look.i18n.tr(nb.key);
    let spec = NumberFieldSpec {
        id: nb.id,
        label: &label,
        min: nb.min,
        max: nb.max,
        step: nb.step,
        enabled: true,
        width: 160.0,
        suffix: None,
    };
    let mut shown = value;
    // A change reports the new value
    if number_field(ui, draw.look.theme, &spec, &mut shown).changed() {
        out.push(make(shown));
    }
}

/// A colour box that reports the new colour through `make`.
fn render_color(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<MonitorTestAction>,
    (id, key): (&str, &str),
    (rgb, make): (&Rgb, fn([u8; 3]) -> MonitorTestAction),
) {
    let label = draw.look.i18n.tr(key);
    let spec = ColorInputSpec {
        id,
        label: &label,
        enabled: true,
    };
    let mut color = paint_rgb(rgb);
    // A change reports the new bytes
    if color_input(ui, draw.look.theme, &spec, &mut color).changed() {
        out.push(make([color.r(), color.g(), color.b()]));
    }
}

/// A list of labelled options as a select box.
fn render_options(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<MonitorTestAction>,
    (id, key): (&str, &str),
    (labels, selected, make): (Vec<String>, usize, fn(usize) -> MonitorTestAction),
) {
    let label = draw.look.i18n.tr(key);
    let choice = Choice {
        id,
        label: &label,
        options: &labels,
        selected: Some(selected),
        placeholder: "",
        enabled: true,
        width: 200.0,
    };
    render_select(ui, &draw.look, out, &choice, make);
}

/// The brightness of Grayscale.
fn render_grayscale(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    let nb = NumberBox {
        id: "mt-gray",
        key: "mt-brightness",
        min: 0.0,
        max: 255.0,
        step: 1.0,
    };
    render_number(
        ui,
        draw,
        out,
        &nb,
        (f64::from(draw.state.gray), MonitorTestAction::Gray),
    );
}

/// The channels of Rgb.
fn render_rgb(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    render_text(ui, &draw.look, "mt-rgb", &hex_of(&draw.state.rgb));
    render_color(
        ui,
        draw,
        out,
        ("mt-color", "mt-color"),
        (&draw.state.rgb, MonitorTestAction::Color),
    );
    let channels = [
        (
            "mt-red",
            "mt-red",
            draw.state.rgb.r,
            MonitorTestAction::Red as fn(f64) -> MonitorTestAction,
        ),
        ("mt-green", "mt-green", draw.state.rgb.g, MonitorTestAction::Green),
        ("mt-blue", "mt-blue", draw.state.rgb.b, MonitorTestAction::Blue),
    ];
    // One box per channel
    for (id, key, value, make) in channels {
        let nb = NumberBox {
            id,
            key,
            min: 0.0,
            max: 255.0,
            step: 1.0,
        };
        render_number(ui, draw, out, &nb, (value, make));
    }
}

/// The index of the gradient direction.
fn gradient_index(direction: GradientDirection) -> usize {
    GRADIENTS.iter().position(|g| g.0 == direction).unwrap_or(0)
}

/// The direction and colours of Gradient.
fn render_gradient(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    // The line the gradient runs along is shown as text, the way the original panel lists it
    render_text(
        ui,
        &draw.look,
        "mt-gradient",
        &format!("{:?}", gradient_line(draw.state.gradient_direction)),
    );
    let labels = GRADIENTS.iter().map(|g| g.1.to_owned()).collect();
    render_options(
        ui,
        draw,
        out,
        ("mt-gradient-direction", "mt-direction"),
        (
            labels,
            gradient_index(draw.state.gradient_direction),
            MonitorTestAction::Direction,
        ),
    );
    render_color(
        ui,
        draw,
        out,
        ("mt-gradient-start", "mt-start-color"),
        (&draw.state.gradient_start, MonitorTestAction::Start),
    );
    render_color(
        ui,
        draw,
        out,
        ("mt-gradient-end", "mt-end-color"),
        (&draw.state.gradient_end, MonitorTestAction::End),
    );
}

/// The index of the pattern.
fn pattern_index(pattern: MonitorPattern) -> usize {
    PATTERNS.iter().position(|p| p.0 == pattern).unwrap_or(0)
}

/// The pattern and cell size of Pattern.
fn render_pattern(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    // Heading of the pattern controls, then the kind select and the cell size (1..=100 px)
    render_text(
        ui,
        &draw.look,
        "mt-pattern",
        &draw.look.i18n.tr("mt-pattern-label"),
    );
    let labels = PATTERNS.iter().map(|p| p.1.to_owned()).collect();
    render_options(
        ui,
        draw,
        out,
        ("mt-pattern-kind", "mt-pattern-label"),
        (
            labels,
            pattern_index(draw.state.pattern),
            MonitorTestAction::Pattern,
        ),
    );
    let nb = NumberBox {
        id: "mt-cell",
        key: "mt-cell-label",
        min: 1.0,
        max: 100.0,
        step: 1.0,
    };
    render_number(
        ui,
        draw,
        out,
        &nb,
        (f64::from(draw.state.pattern_size), MonitorTestAction::Cell),
    );
}

/// The index of the motion direction.
fn motion_index(direction: MotionDirection) -> usize {
    MOTIONS.iter().position(|m| m.0 == direction).unwrap_or(0)
}

/// The direction and speed of Motion.
fn render_motion(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    // Heading of the motion controls, then the direction select and the speed (100..=2000 px/s)
    render_text(ui, &draw.look, "mt-motion", &draw.look.i18n.tr("mt-mode-motion"));
    let labels = MOTIONS.iter().map(|m| m.1.to_owned()).collect();
    render_options(
        ui,
        draw,
        out,
        ("mt-motion-direction", "mt-direction"),
        (
            labels,
            motion_index(draw.state.motion_direction),
            MonitorTestAction::Motion,
        ),
    );
    let nb = NumberBox {
        id: "mt-speed",
        key: "mt-speed-label",
        min: 100.0,
        max: 2000.0,
        step: 50.0,
    };
    render_number(
        ui,
        draw,
        out,
        &nb,
        (draw.state.motion_speed, MonitorTestAction::Speed),
    );
}

/// The controls of the current mode.
fn render_mode_controls(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    // Each mode has its own controls
    match draw.state.mode {
        MonitorTestMode::Grayscale => render_grayscale(ui, draw, out),
        MonitorTestMode::Rgb => render_rgb(ui, draw, out),
        MonitorTestMode::Gradient => render_gradient(ui, draw, out),
        MonitorTestMode::Pattern => render_pattern(ui, draw, out),
        MonitorTestMode::Motion => render_motion(ui, draw, out),
    }
}

/// The contents of the panel.
fn render_panel_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    render_text(ui, &draw.look, "mt-title", &draw.look.i18n.tr("mt-title"));
    render_text(ui, &draw.look, "mt-subtitle", &draw.look.i18n.tr("mt-subtitle"));
    render_button(
        ui,
        &draw.look,
        out,
        ("mt-close", "mt-close"),
        MonitorTestAction::Close,
        true,
    );
    // One button per mode
    for mode in MONITOR_TEST_MODES {
        render_mode(ui, draw, out, mode);
    }
    render_mode_controls(ui, draw, out);
}

/// The floating panel; it is hidden while idle.
fn render_panel(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<MonitorTestAction>) {
    // The panel is hidden while idle
    if !draw.state.controls_visible {
        return;
    }
    let theme = draw.look.theme;
    egui::Area::new(ui.scope_id().with("mt-panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(16.0, 16.0))
        .show(ui.ctx(), |ui| {
            let panel = sx_ui_kit::widgets::card(ui, theme, |ui| {
                ui.set_max_width(320.0);
                render_panel_body(ui, draw, out);
            });
            // Naming the group gives its node a rectangle: the panel is found and cropped by it
            panel
                .response
                .widget_info(|| WidgetInfo::labeled(accesskit::Role::Group, true, "Monitor test"));
            a11y::annotate(ui.ctx(), &panel.response, "mt-panel");
        });
}

/// What this frame's keys and wheel were.
fn read_keys(ui: &Ui) -> Keys {
    ui.input(|i| Keys {
        escape: i.key_pressed(egui::Key::Escape),
        space: i.key_pressed(egui::Key::Space),
        left: i.key_pressed(egui::Key::ArrowLeft),
        right: i.key_pressed(egui::Key::ArrowRight),
        wheel: -f64::from(i.smooth_scroll_delta.y),
    })
}

/// Draws the window and returns what the user did.
pub fn show_monitor_test(ui: &mut Ui, draw: &Draw<'_>) -> Vec<MonitorTestAction> {
    let mut out = key_actions(read_keys(ui));
    // The window shows its own state through one root node
    let rect = ui.ctx().content_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-27"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-27");
    render_surface(ui, draw);
    render_panel(ui, draw, &mut out);
    out
}
