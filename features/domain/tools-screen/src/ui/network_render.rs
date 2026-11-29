//! Drawing of the network monitor (S-TOOL-28): status and choices, the four tiles, the latency chart and the
//! connection events. Every branch is one `render_*` call (convention §8); what to show was decided by the service.
//!
//! Original: `NetworkMonitorWindow`. Ported from `$TS network-monitor-window.tsx`.

use super::network_model::NetworkAction;
use super::widgets::{Choice, Look, render_button, render_primary, render_select, render_text};
use crate::system::network::MonitorView;
use egui::{Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use sx_contracts::message::MessageArg;
use sx_tools_data::network_monitor::{
    MONITOR_INTERVALS, MONITOR_RANGES, MONITOR_TARGETS, MonitorEvent, MonitorStatus, chart_geometry,
    event_log_text,
};
use sx_ui_kit::a11y;

/// The chart's size in points.
const CHART: (f32, f32) = (560.0, 160.0);

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a MonitorView,
}

/// The status word of one state.
fn status_text(draw: &Draw<'_>, status: &str) -> String {
    // One text per state of the original
    match status {
        "connected" => draw.look.i18n.tr("nm-status-connected"),
        "disconnected" => draw.look.i18n.tr("nm-status-disconnected"),
        "paused" => draw.look.i18n.tr("nm-status-paused"),
        _ => draw.look.i18n.tr("nm-status-checking"),
    }
}

/// The index of `id` among the ids; 0 when unknown.
fn index_of(ids: &[&str], id: &str) -> usize {
    ids.iter().position(|i| *i == id).unwrap_or(0)
}

/// A select over `labels`.
fn render_choice(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<NetworkAction>,
    (id, key): (&str, &str),
    (labels, selected, make): (Vec<String>, usize, fn(usize) -> NetworkAction),
) {
    let label = draw.look.i18n.tr(key);
    let choice = Choice {
        id,
        label: &label,
        options: &labels,
        selected: Some(selected),
        placeholder: "",
        enabled: true,
        width: 220.0,
    };
    render_select(ui, &draw.look, out, &choice, make);
}

/// The target list.
fn render_targets(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let ids: Vec<&str> = MONITOR_TARGETS.iter().map(|t| t.id).collect();
    let labels = MONITOR_TARGETS.iter().map(|t| t.label.to_owned()).collect();
    render_choice(
        ui,
        draw,
        out,
        ("nm-target", "nm-target-label"),
        (
            labels,
            index_of(&ids, &draw.view.target_id),
            NetworkAction::Target,
        ),
    );
}

/// The interval list.
fn render_intervals(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let ids: Vec<&str> = MONITOR_INTERVALS.iter().map(|t| t.id).collect();
    let labels = MONITOR_INTERVALS.iter().map(|t| t.label.to_owned()).collect();
    render_choice(
        ui,
        draw,
        out,
        ("nm-interval", "nm-interval-label"),
        (
            labels,
            index_of(&ids, &draw.view.interval_id),
            NetworkAction::Interval,
        ),
    );
}

/// The range list.
fn render_ranges(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let ids: Vec<&str> = MONITOR_RANGES.iter().map(|t| t.id).collect();
    let labels = MONITOR_RANGES.iter().map(|t| t.label.to_owned()).collect();
    render_choice(
        ui,
        draw,
        out,
        ("nm-range", "nm-range-label"),
        (labels, index_of(&ids, &draw.view.range_id), NetworkAction::Range),
    );
}

/// Pause while checking, Start otherwise.
fn render_action(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    // The button offers the opposite of what runs
    if draw.view.monitoring {
        render_button(
            ui,
            &draw.look,
            out,
            ("nm-pause", "nm-pause"),
            NetworkAction::Pause,
            true,
        );
    } else {
        render_primary(
            ui,
            &draw.look,
            out,
            ("nm-start", "nm-start"),
            NetworkAction::Start,
            true,
        );
    }
}

/// The four tiles.
fn render_tiles(ui: &mut Ui, draw: &Draw<'_>) {
    let s = &draw.view.summary;
    let tiles = [
        ("nm-current", "nm-current-label", s.current_text.clone()),
        ("nm-average", "nm-average-label", s.average_text.clone()),
        (
            "nm-availability",
            "nm-availability-label",
            s.availability_text.clone(),
        ),
        (
            "nm-disconnects",
            "nm-disconnects-label",
            draw.view.disconnects.to_string(),
        ),
    ];
    // A caption and a value per tile
    for (id, key, value) in tiles {
        render_text(ui, &draw.look, &format!("{id}-caption"), &draw.look.i18n.tr(key));
        render_text(ui, &draw.look, id, &value);
    }
}

/// The points of each segment of an SVG path made of `M x,y` and `L x,y` steps.
fn path_segments(path: &str) -> Vec<Vec<Pos2>> {
    let mut segments: Vec<Vec<Pos2>> = Vec::new();
    let mut rest = path;
    // A step is its letter followed by `x,y`
    while !rest.is_empty() {
        let kind = rest.chars().next().unwrap_or('M');
        let end = rest[1..].find(['M', 'L']).map_or(rest.len(), |i| i + 1);
        let coords: Vec<f32> = rest[1..end].split(',').filter_map(|v| v.parse().ok()).collect();
        // A move starts a segment, a line extends it
        if let [x, y] = coords.as_slice() {
            let point = pos2(*x, *y);
            // An `L` continues the last segment; an `M`, or an `L` with no segment yet, starts a new one
            match (kind, segments.last_mut()) {
                ('L', Some(last)) => last.push(point),
                _ => segments.push(vec![point]),
            }
        }
        rest = &rest[end..];
    }
    segments
}

/// The chart: the line and one marker per failed check.
fn render_chart(ui: &mut Ui, draw: &Draw<'_>) {
    let range = MONITOR_RANGES
        .iter()
        .find(|r| r.id == draw.view.range_id)
        .and_then(|r| r.ms);
    let now = draw.view.chart.last().map_or(0, |s| s.time);
    let geometry = chart_geometry(
        &draw.view.chart,
        now,
        range,
        f64::from(CHART.0),
        f64::from(CHART.1),
    );
    let (rect, _) = ui.allocate_exact_size(vec2(CHART.0, CHART.1), Sense::hover());
    let palette = draw.look.theme.palette();
    ui.painter().rect_filled(rect, 0.0, palette.bg_inset);
    // One polyline per unbroken run of good checks
    for segment in path_segments(&geometry.path) {
        let points = segment.iter().map(|p| rect.min + p.to_vec2()).collect();
        ui.painter().add(egui::Shape::line(
            points,
            Stroke::new(2.0, draw.look.theme.accent.start),
        ));
    }
    let line = ui.interact(rect, ui.scope_id().with("nm-chart"), Sense::hover());
    a11y::annotate(ui.ctx(), &line, "nm-chart-line");
    // A short red marker at the foot of the chart per failed check
    for (i, x) in geometry.failures.iter().enumerate() {
        let marker = Rect::from_min_size(rect.min + vec2(*x as f32 - 1.0, CHART.1 - 8.0), vec2(2.0, 8.0));
        ui.painter().rect_filled(marker, 0.0, palette.error);
        let node = ui.interact(marker, ui.scope_id().with(("nm-failure", i)), Sense::hover());
        a11y::annotate(ui.ctx(), &node, "nm-chart-failure");
    }
    let max = draw.look.i18n.tr_args(
        "nm-chart-max",
        &[("ms", MessageArg::Int(geometry.max_latency as i64))],
        None,
    );
    render_text(ui, &draw.look, "nm-chart-max", &max);
}

/// One event row: the local date and the status word.
fn render_event(ui: &mut Ui, draw: &Draw<'_>, event: &MonitorEvent) {
    let line = event_log_text(event, draw.view.offset_minutes);
    // The log line is "<date> - <status>"; the row shows the date and the translated status word
    let date = line.split(" - ").next().unwrap_or_default();
    // One word per state, in the window's language
    let word = match event.status {
        MonitorStatus::Connected => status_text(draw, "connected"),
        MonitorStatus::Disconnected => status_text(draw, "disconnected"),
    };
    render_text(ui, &draw.look, "nm-event", &format!("{date} {word}"));
}

/// The event list, or the note that there is none.
fn render_events(ui: &mut Ui, draw: &Draw<'_>) {
    // An empty log says so
    if draw.view.events.is_empty() {
        return render_text(ui, &draw.look, "nm-no-events", &draw.look.i18n.tr("nm-no-events"));
    }
    // Newest first, as the service keeps them
    for event in &draw.view.events {
        render_event(ui, draw, event);
    }
}

/// The three buttons of the event list.
fn render_event_buttons(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let any = !draw.view.events.is_empty();
    render_button(
        ui,
        &draw.look,
        out,
        ("nm-copy", "nm-copy-all"),
        NetworkAction::Copy,
        any,
    );
    render_button(
        ui,
        &draw.look,
        out,
        ("nm-clear", "nm-clear-log"),
        NetworkAction::Clear,
        any,
    );
    render_button(
        ui,
        &draw.look,
        out,
        ("nm-open-log", "nm-open-log"),
        NetworkAction::OpenLog,
        true,
    );
}

/// Draws the window and returns what the user did.
pub fn show_network(ui: &mut Ui, draw: &Draw<'_>) -> Vec<NetworkAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-28"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-28");
    // Top to bottom: status, what is checked and how often, the start/pause button and the live tiles
    render_text(ui, &draw.look, "nm-status", &status_text(draw, draw.view.status));
    render_targets(ui, draw, &mut out);
    render_intervals(ui, draw, &mut out);
    render_action(ui, draw, &mut out);
    render_tiles(ui, draw);
    // The history: range buttons and the chart over the chosen range
    render_text(ui, &draw.look, "nm-history", &draw.look.i18n.tr("nm-history"));
    render_ranges(ui, draw, &mut out);
    render_chart(ui, draw);
    // The connection events with their buttons
    render_text(ui, &draw.look, "nm-events", &draw.look.i18n.tr("nm-events"));
    render_event_buttons(ui, draw, &mut out);
    render_events(ui, draw);
    out
}
