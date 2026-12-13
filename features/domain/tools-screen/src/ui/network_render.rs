//! Drawing of the network monitor (S-TOOL-28): status and choices, the four tiles, the latency chart and the
//! connection events. Every branch is one `render_*` call (convention §8); what to show was decided by the service.
//!
//! Original: `NetworkMonitorWindow`. Ported from `$TS network-monitor-window.tsx`.

use super::network_model::NetworkAction;
use super::widgets::{Choice, Look, render_select, render_small_button, render_styled, render_text};
use crate::system::network::MonitorView;
use egui::{Align, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use sx_contracts::message::MessageArg;
use sx_tools_data::network_monitor::{
    MONITOR_INTERVALS, MONITOR_RANGES, MONITOR_TARGETS, MonitorEvent, MonitorStatus, chart_geometry,
    event_log_text,
};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{RADIUS_MD, RADIUS_SM};
use sx_ui_kit::widgets::card;

/// The height of the chart (`.tool-chart`).
const CHART_HEIGHT: f32 = 220.0;

/// The height of the toolbar without its bottom border (6 px of padding around a 58 px field).
const TOOLBAR_HEIGHT: f32 = 70.0;

/// The padding of the toolbar at its sides and of the body around its blocks.
const SIDE_PADDING: f32 = 10.0;

/// The padding of the toolbar above and below its fields.
const TOOLBAR_PADDING_Y: f32 = 6.0;

/// The padding around the body (`.p16`) and the space between its blocks (`.g12`).
const BODY_PADDING: f32 = 16.0;

/// The space between two blocks of the body.
const BLOCK_GAP: f32 = 12.0;

/// The height of a stat tile and the space between two tiles (`.grid.cols4` gap 8 px).
const TILE_HEIGHT: f32 = 70.0;
const TILE_GAP: f32 = 8.0;

/// What a card adds around its content on each side: its border and its 16 px of padding.
const CARD_INSET: f32 = 17.0;

/// The width of the label column of a labelled row (`ROW_LABEL_MAX`), and the space after it.
const ROW_LABEL: f32 = 230.0;
const ROW_GAP: f32 = 16.0;

/// The widths of the three selects (`width="lg"`, `"sm"`, `"md"`).
const TARGET_WIDTH: f32 = 260.0;
const INTERVAL_WIDTH: f32 = 110.0;
const RANGE_WIDTH: f32 = 170.0;

/// The heights of the table's header row and of an event row.
const HEADER_ROW: f32 = 24.0;
const EVENT_ROW: f32 = 20.0;

/// The share of the table that the date column takes; the status column has the rest.
const DATE_SHARE: f32 = 0.656;

/// The padding at the sides of a table cell.
const CELL_PADDING: f32 = 3.0;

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

/// A select over `labels`, `width` wide.
fn render_choice(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<NetworkAction>,
    (id, key): (&str, &str),
    (labels, selected, make): (Vec<String>, usize, fn(usize) -> NetworkAction),
    width: f32,
) {
    let label = draw.look.i18n.tr(key);
    let choice = Choice {
        id,
        label: &label,
        options: &labels,
        selected: Some(selected),
        placeholder: "",
        enabled: true,
        width,
    };
    render_select(ui, &draw.look, out, &choice, make);
}

/// The caption over a select of the toolbar (`.field > label`, 13 px on an 18 px line).
fn render_field_caption(ui: &mut Ui, draw: &Draw<'_>, key: &str) {
    ui.label(
        RichText::new(draw.look.i18n.tr(key))
            .size(13.0)
            .line_height(Some(18.0))
            .color(draw.look.theme.palette().text),
    );
}

/// The target list, under its caption.
fn render_targets(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let ids: Vec<&str> = MONITOR_TARGETS.iter().map(|t| t.id).collect();
    let labels = MONITOR_TARGETS.iter().map(|t| t.label.to_owned()).collect();
    ui.vertical(|ui| {
        // The caption and the select are 6 px apart (`.field { gap: 6px }`)
        ui.spacing_mut().item_spacing.y = 6.0;
        render_field_caption(ui, draw, "nm-target-label");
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
            TARGET_WIDTH,
        );
    });
}

/// The interval list, under its caption.
fn render_intervals(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let ids: Vec<&str> = MONITOR_INTERVALS.iter().map(|t| t.id).collect();
    let labels = MONITOR_INTERVALS.iter().map(|t| t.label.to_owned()).collect();
    ui.vertical(|ui| {
        // The caption and the select are 6 px apart (`.field { gap: 6px }`)
        ui.spacing_mut().item_spacing.y = 6.0;
        render_field_caption(ui, draw, "nm-interval-label");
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
            INTERVAL_WIDTH,
        );
    });
}

/// The range list in its row: the label in a column of its own, then the select.
fn render_ranges(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let ids: Vec<&str> = MONITOR_RANGES.iter().map(|t| t.id).collect();
    let labels = MONITOR_RANGES.iter().map(|t| t.label.to_owned()).collect();
    ui.horizontal(|ui| {
        // The label column is 230 px wide and the select starts 16 px after it
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        // The column keeps its width whatever the label needs
        let (column, _) = ui.allocate_exact_size(vec2(ROW_LABEL, H_ROW), Sense::hover());
        let mut label = ui.new_child(
            UiBuilder::new()
                .max_rect(column)
                .id_salt("nm-range-caption")
                .layout(Layout::left_to_right(Align::Center)),
        );
        render_field_caption(&mut label, draw, "nm-range-label");
        render_choice(
            ui,
            draw,
            out,
            ("nm-range", "nm-range-label"),
            (labels, index_of(&ids, &draw.view.range_id), NetworkAction::Range),
            RANGE_WIDTH,
        );
    });
}

/// The height of a row that holds a select.
const H_ROW: f32 = 34.0;

/// Pause while checking, Start otherwise.
fn render_action(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    // The button offers the opposite of what runs
    if draw.view.monitoring {
        render_small_button(
            ui,
            &draw.look,
            out,
            ("nm-pause", "nm-pause"),
            (Icon::Pause, false),
            (NetworkAction::Pause, true),
        );
    } else {
        render_small_button(
            ui,
            &draw.look,
            out,
            ("nm-start", "nm-start"),
            (Icon::Play, true),
            (NetworkAction::Start, true),
        );
    }
}

/// The glyph and the colour of a status: the check in the success colour, the cross in the error colour, a clock for the
/// rest.
fn get_status_look(draw: &Draw<'_>, status: &str) -> (Icon, egui::Color32) {
    let p = draw.look.theme.palette();
    // One look per state of the original
    match status {
        "connected" => (Icon::CircleCheck, p.success),
        "disconnected" => (Icon::CircleX, p.error),
        _ => (Icon::Clock, p.text_secondary),
    }
}

/// The status of the toolbar: its glyph and its word, 6 px apart.
fn render_status(ui: &mut Ui, draw: &Draw<'_>) {
    let (icon, color) = get_status_look(draw, draw.view.status);
    let text = status_text(draw, draw.view.status);
    ui.scope(|ui| {
        // The glyph and the word are 6 px apart (`.h.g6`)
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add(icon.image(14.0).tint(color));
        render_styled(
            ui,
            "nm-status",
            &text,
            RichText::new(&text)
                .strong()
                .color(draw.look.theme.palette().text),
        );
    });
}

/// The 1 px line between the status and the choices (`.vsep`, 20 px high, 4 px either side).
fn render_vsep(ui: &mut Ui, draw: &Draw<'_>) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 20.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, draw.look.theme.palette().separator);
    // The margin of the line, on top of the gap the toolbar keeps between its items
    ui.add_space(VSEP_MARGIN);
}

/// The space between the status and the line, and between the line and the choices.
const VSEP_MARGIN: f32 = 7.0;

/// The toolbar: its bar, the status and the two choices on the left, the start / pause button at the right end.
fn render_toolbar(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>, bar: Rect) {
    let p = draw.look.theme.palette();
    ui.painter().rect_filled(bar, 0.0, p.bg_toolbar);
    // The 1 px border along the bottom edge
    ui.painter()
        .hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, p.border));
    let row = Rect::from_min_max(
        pos2(bar.left() + SIDE_PADDING, bar.top() + TOOLBAR_PADDING_Y),
        pos2(bar.right() - SIDE_PADDING, bar.bottom() - 1.0 - TOOLBAR_PADDING_Y),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(row)
            .id_salt("nm-toolbar-left")
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            // 4 px between the items of the toolbar (`.toolbar { gap: 4px }`)
            ui.spacing_mut().item_spacing.x = 4.0;
            render_status(ui, draw);
            ui.add_space(VSEP_MARGIN);
            render_vsep(ui, draw);
            render_targets(ui, draw, out);
            render_intervals(ui, draw, out);
        },
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(row)
            .id_salt("nm-toolbar-right")
            .layout(Layout::right_to_left(Align::Center)),
        |ui| render_action(ui, draw, out),
    );
}

/// The rectangles of the four tiles in a row `row` wide: equal widths with 8 px between them.
fn get_tile_rects(row: Rect) -> [Rect; 4] {
    let width = (row.width() - 3.0 * TILE_GAP) / 4.0;
    // One rectangle per tile, left to right
    [0.0, 1.0, 2.0, 3.0].map(|i| {
        Rect::from_min_size(
            pos2(row.left() + i * (width + TILE_GAP), row.top()),
            vec2(width, TILE_HEIGHT),
        )
    })
}

/// The caption and the value of one tile: the caption 17 px inside the tile at its top, the 24 px value under it.
fn render_tile(ui: &mut Ui, draw: &Draw<'_>, tile: Rect, (id, caption, value): (&str, &str, &str)) {
    let p = draw.look.theme.palette();
    ui.painter().rect(
        tile,
        RADIUS_MD,
        p.bg_card,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let caption_rect = Rect::from_min_size(
        pos2(tile.left() + CARD_INSET, tile.top() + CARD_INSET),
        vec2(tile.width() - 2.0 * CARD_INSET, 14.0),
    );
    let value_rect = Rect::from_min_size(
        pos2(tile.left() + CARD_INSET, tile.top() + 32.0),
        vec2(tile.width() - 2.0 * CARD_INSET, 28.0),
    );
    // The texts are children of the tile's row: they do not move the cursor of the body
    let mut caption_ui = ui.new_child(UiBuilder::new().max_rect(caption_rect).id_salt((id, "caption")));
    render_styled(
        &mut caption_ui,
        &format!("{id}-caption"),
        caption,
        RichText::new(caption)
            .size(12.0)
            .line_height(Some(14.0))
            .color(p.text_secondary),
    );
    let mut value_ui = ui.new_child(UiBuilder::new().max_rect(value_rect).id_salt((id, "value")));
    render_styled(
        &mut value_ui,
        id,
        value,
        RichText::new(value)
            .size(24.0)
            .line_height(Some(28.0))
            .strong()
            .color(p.text),
    );
}

/// The four tiles in one row.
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
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), TILE_HEIGHT), Sense::hover());
    // A caption and a value per tile, each in its own rectangle
    for (rect, (id, key, value)) in get_tile_rects(row).into_iter().zip(tiles) {
        render_tile(ui, draw, rect, (id, &draw.look.i18n.tr(key), &value));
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

/// The "Max … ms" note in the chart's top right corner, 10 px from the right edge and 8 px from the top.
fn render_chart_max(ui: &mut Ui, draw: &Draw<'_>, chart: Rect, max_latency: f64) {
    let max = draw.look.i18n.tr_args(
        "nm-chart-max",
        &[("ms", MessageArg::Int(max_latency as i64))],
        None,
    );
    let corner = Rect::from_min_max(
        pos2(chart.left() + 10.0, chart.top() + 8.0),
        pos2(chart.right() - 10.0, chart.top() + 24.0),
    );
    // A child of the chart's row, so it does not move the cursor of the card
    let mut note = ui.new_child(
        UiBuilder::new()
            .max_rect(corner)
            .id_salt("nm-chart-max")
            .layout(Layout::right_to_left(Align::Center)),
    );
    render_styled(
        &mut note,
        "nm-chart-max",
        &max,
        RichText::new(&max)
            .size(12.0)
            .line_height(Some(16.0))
            .color(draw.look.theme.palette().text_tertiary),
    );
}

/// The chart: the line and one marker per failed check, as wide as the card's content.
fn render_chart(ui: &mut Ui, draw: &Draw<'_>) {
    let range = MONITOR_RANGES
        .iter()
        .find(|r| r.id == draw.view.range_id)
        .and_then(|r| r.ms);
    let now = draw.view.chart.last().map_or(0, |s| s.time);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), CHART_HEIGHT), Sense::hover());
    let geometry = chart_geometry(
        &draw.view.chart,
        now,
        range,
        f64::from(rect.width()),
        f64::from(rect.height()),
    );
    let palette = draw.look.theme.palette();
    ui.painter().rect(
        rect,
        RADIUS_SM,
        palette.bg_inset,
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    // The middle line of the chart (`M0 H/2 H W` in the original)
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, palette.border));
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
        let marker = Rect::from_min_size(
            rect.min + vec2(*x as f32 - 1.0, rect.height() - 8.0),
            vec2(2.0, 8.0),
        );
        ui.painter().rect_filled(marker, 0.0, palette.error);
        let node = ui.interact(marker, ui.scope_id().with(("nm-failure", i)), Sense::hover());
        a11y::annotate(ui.ctx(), &node, "nm-chart-failure");
    }
    render_chart_max(ui, draw, rect, geometry.max_latency);
}

/// The heading of a card: the glyph and the title (15 px on a 20 px line), 8 px apart; the title carries `id`.
fn render_card_heading(ui: &mut Ui, draw: &Draw<'_>, icon: Icon, (id, key): (&str, &str)) {
    let p = draw.look.theme.palette();
    let title = draw.look.i18n.tr(key);
    ui.scope(|ui| {
        // The row is the heading's 20 px line, not the theme's control height; the glyph and the title are 8 px apart
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
        ui.horizontal(|ui| {
            ui.add(icon.image(16.0).tint(draw.look.theme.accent.start));
            render_styled(
                ui,
                id,
                &title,
                RichText::new(&title)
                    .size(15.0)
                    .strong()
                    .line_height(Some(20.0))
                    .color(p.text),
            );
        });
        // The heading's own 2 px margin
        ui.add_space(2.0);
    });
}

/// The "Latency history" card: its heading, the range row and the chart.
fn render_history(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    card(ui, draw.look.theme, |ui| {
        // The card is as wide as the room there is
        ui.set_min_width(ui.available_width());
        render_card_heading(ui, draw, Icon::ChartSpline, ("nm-history", "nm-history"));
        render_ranges(ui, draw, out);
        render_chart(ui, draw);
    });
}

/// The columns of the events table: where the status column starts, and the table's left edge and width.
fn get_table_columns(table: Rect) -> (f32, f32, f32) {
    (
        table.left() + table.width() * DATE_SHARE,
        table.left(),
        table.width(),
    )
}

/// Paints `text` with its left edge at `x`, vertically centred on `middle`.
fn render_cell(ui: &Ui, text: &str, at: Pos2, (size, color): (f32, egui::Color32)) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::proportional(size), color);
    let top = at.y - galley.size().y / 2.0;
    ui.painter().galley(pos2(at.x, top), galley, color);
}

/// Paints `text` centred on `centre`, vertically centred as well.
fn render_header_cell(ui: &Ui, text: &str, centre: Pos2, color: egui::Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::proportional(12.0), color);
    ui.painter().galley(centre - galley.size() / 2.0, galley, color);
}

/// The header of the events table: "Date" and "Status", each centred over its column.
fn render_table_header(ui: &mut Ui, draw: &Draw<'_>) {
    // The header row is as wide as the table; its two cells are centred over the columns
    let p = draw.look.theme.palette();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER_ROW), Sense::hover());
    let (split, left, width) = get_table_columns(rect);
    let middle = rect.center().y;
    render_header_cell(
        ui,
        &draw.look.i18n.tr("nm-date"),
        pos2((left + split) / 2.0, middle),
        p.text_secondary,
    );
    render_header_cell(
        ui,
        &draw.look.i18n.tr("nm-status-column"),
        pos2((split + left + width) / 2.0, middle),
        p.text_secondary,
    );
}

/// One event row: the local date and the status word in their columns; the row is one node with both as its name.
fn render_event(ui: &mut Ui, draw: &Draw<'_>, event: &MonitorEvent) {
    let line = event_log_text(event, draw.view.offset_minutes);
    // The log line is "<date> - <status>"; the row shows the date and the translated status word
    let date = line.split(" - ").next().unwrap_or_default();
    // One word per state, in the window's language
    let word = match event.status {
        MonitorStatus::Connected => status_text(draw, "connected"),
        MonitorStatus::Disconnected => status_text(draw, "disconnected"),
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), EVENT_ROW), Sense::hover());
    a11y::annotate(ui.ctx(), &response, "nm-event");
    a11y::set_label(ui.ctx(), &response, &format!("{date} {word}"));
    let (split, left, _) = get_table_columns(rect);
    let text = (13.0, draw.look.theme.palette().text);
    render_cell(ui, date, pos2(left + CELL_PADDING, rect.center().y), text);
    render_cell(ui, &word, pos2(split + CELL_PADDING, rect.center().y), text);
}

/// The event table with its header, or the note that there is no event.
fn render_events(ui: &mut Ui, draw: &Draw<'_>) {
    // An empty log says so
    if draw.view.events.is_empty() {
        return render_text(ui, &draw.look, "nm-no-events", &draw.look.i18n.tr("nm-no-events"));
    }
    // The header and the rows touch each other
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        render_table_header(ui, draw);
        // Newest first, as the service keeps them
        for event in &draw.view.events {
            render_event(ui, draw, event);
        }
    });
}

/// The three small buttons of the event list, in one row 6 px apart.
fn render_event_buttons(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    let any = !draw.view.events.is_empty();
    ui.scope(|ui| {
        // A row of small buttons: 28 px high, 6 px apart
        ui.spacing_mut().interact_size.y = 28.0;
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.horizontal(|ui| {
            render_small_button(
                ui,
                &draw.look,
                out,
                ("nm-copy", "nm-copy-all"),
                (Icon::Copy, false),
                (NetworkAction::Copy, any),
            );
            render_small_button(
                ui,
                &draw.look,
                out,
                ("nm-clear", "nm-clear-log"),
                (Icon::Eraser, false),
                (NetworkAction::Clear, any),
            );
            render_small_button(
                ui,
                &draw.look,
                out,
                ("nm-open-log", "nm-open-log"),
                (Icon::ExternalLink, false),
                (NetworkAction::OpenLog, true),
            );
        });
    });
}

/// The "Connection events" card: its heading, the three buttons and the table.
fn render_events_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    card(ui, draw.look.theme, |ui| {
        // The card is as wide as the room there is
        ui.set_min_width(ui.available_width());
        render_card_heading(ui, draw, Icon::List, ("nm-events", "nm-events"));
        render_event_buttons(ui, draw, out);
        render_events(ui, draw);
    });
}

/// The body: the tiles, the history card and the events card, one under the other 12 px apart; it scrolls when they do
/// not fit.
fn render_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<NetworkAction>) {
    // The blocks scroll together when the window is too small for them
    egui::ScrollArea::vertical()
        .id_salt("nm-body")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = BLOCK_GAP;
            render_tiles(ui, draw);
            render_history(ui, draw, out);
            render_events_card(ui, draw, out);
        });
}

/// Draws the window and returns what the user did.
pub fn show_network(ui: &mut Ui, draw: &Draw<'_>) -> Vec<NetworkAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-28"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-28");
    // Top to bottom: the toolbar (status, what is checked and how often, start / pause), then the scrolling body
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), TOOLBAR_HEIGHT + 1.0));
    render_toolbar(ui, draw, &mut out, bar);
    let body = Rect::from_min_max(
        pos2(rect.left() + BODY_PADDING, bar.bottom() + BODY_PADDING),
        pos2(rect.right() - BODY_PADDING, rect.bottom()),
    );
    ui.scope_builder(UiBuilder::new().max_rect(body).id_salt("nm-body-area"), |ui| {
        render_body(ui, draw, &mut out)
    });
    out
}
