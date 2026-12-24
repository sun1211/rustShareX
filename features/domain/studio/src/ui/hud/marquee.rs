//! The source button: a name that is too long ends in dots, and moves through the button while the pointer is on it.

use super::super::Look;
use egui::{Align2, Color32, FontId, Rect, Response, Sense, Ui, WidgetInfo, accesskit, vec2};
use std::time::Duration;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, ICON_MD, RADIUS_SM, SPACE_4, SPACE_8};

/// One round of the moving name in seconds, and the room between its end and its next start (Recordly `MarqueeText.css`).
const ROUND: f64 = 10.0;
const GAP: f32 = 20.0;
/// Time between two frames of the movement.
const FRAME: Duration = Duration::from_millis(33);

/// How far a name of `width` has moved after `seconds` on the pointer.
fn get_shift(width: f32, seconds: f64) -> f32 {
    // One round is the name and the gap after it
    let part = (seconds / ROUND).rem_euclid(1.0) as f32;
    part * (width + GAP)
}

/// Draws the moving name twice, so that the start follows the end.
fn render_moving(ui: &Ui, place: Rect, text: &str, (font, color): (&FontId, Color32), hovered_at: f64) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), color);
    let width = galley.size().x;
    let shift = get_shift(width, ui.input(|i| i.time) - hovered_at);
    let y = place.center().y - galley.size().y / 2.0;
    let painter = ui.painter().with_clip_rect(place);
    // The second one enters where the first one leaves
    for start in [0.0, width + GAP] {
        painter.galley(egui::pos2(place.left() + start - shift, y), galley.clone(), color);
    }
    ui.ctx().request_repaint_after(FRAME);
}

/// Draws the name with dots when it is too long.
fn render_still(ui: &Ui, place: Rect, text: &str, (font, color): (&FontId, Color32)) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font.clone(), color);
    // Cut off with dots at the end
    job.wrap = egui::text::TextWrapping::truncate_at_width(place.width());
    let galley = ui.painter().layout_job(job);
    let at = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), place);
    ui.painter().galley(at.min, galley, color);
}

/// The button: `label` is its name for assistive technology, `text` what is drawn in at most `width` points.
pub fn render_marquee(
    ui: &mut Ui,
    look: &Look<'_>,
    (label, text): (&str, &str),
    width: f32,
    enabled: bool,
) -> Response {
    let palette = look.theme.palette();
    let font = sx_ui_kit::fonts::font(12.0, 500);
    // A source cannot change while it is recorded
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let size = vec2(SPACE_8 + ICON_MD + SPACE_4 + width + SPACE_8, H_SM);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, enabled, label));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-01-source");
    // Dimmed while it cannot be clicked
    let color = if enabled {
        palette.text
    } else {
        palette.text_tertiary
    };
    // Shown only where a click works
    let fill = if response.hovered() && enabled {
        palette.control_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, RADIUS_SM, fill);
    let glyph = Rect::from_center_size(
        egui::pos2(rect.left() + SPACE_8 + ICON_MD / 2.0, rect.center().y),
        egui::Vec2::splat(ICON_MD),
    );
    Icon::Monitor.image(ICON_MD).tint(color).paint_at(ui, glyph);
    let place = Rect::from_min_size(
        egui::pos2(glyph.right() + SPACE_4, rect.top()),
        vec2(width, rect.height()),
    );
    let long = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), color)
        .size()
        .x
        > width + 1.0;
    // The moment the pointer came, for the start of the movement
    let since = response.id.with("since");
    let now = ui.input(|i| i.time);
    let hovered_at = ui.data_mut(|data| {
        let kept = data.get_temp::<f64>(since);
        // Forgotten when the pointer leaves
        let at = response.hovered().then(|| kept.unwrap_or(now));
        // One write per frame, or none
        match at {
            Some(at) => {
                data.insert_temp(since, at);
            }
            None => data.remove::<f64>(since),
        }
        at
    });
    // Only a long name under the pointer moves
    match hovered_at.filter(|_| long) {
        Some(at) => render_moving(ui, place, text, (&font, color), at),
        None => render_still(ui, place, text, (&font, color)),
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The name moves by its width and the gap in one round, then it starts again. Covers: [F-RL-REC-07]
    #[test]
    fn the_name_moves_once_through_in_ten_seconds() {
        assert_eq!(get_shift(180.0, 0.0), 0.0);
        assert_eq!(get_shift(180.0, 5.0), 100.0);
        assert_eq!(get_shift(180.0, 10.0), 0.0);
    }
}
