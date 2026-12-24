//! The blocks of the timeline.

use super::TimelineData;
use crate::edit::EditOp;
use crate::timeline_model::{
    Block, BlockKind, Grab, Scale, blocks as blocks_of, caption_text, preview_of, span_px,
};
use crate::ui::{Look, StudioCmd};
use crate::waveform::{Waveforms, bars};
use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use serde_json::json;
use sx_studio_model::{AnnotationKind, Editor, Selection, ShownCue, ZOOM_SCALES};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{RADIUS_SM, SPACE_4, SPACE_6};

/// From this width a block shows its icon and its whole label.
const WIDE: f32 = 72.0;
/// From this width it shows its number.
const NARROW: f32 = 26.0;
/// Font size of a label, and the side of its icon.
const LABEL: f32 = 11.0;
const GLYPH: f32 = 12.0;
/// Width of one bar of a waveform with its gap.
const WAVE: f32 = 2.0;
/// How much of its colour the ground of a block has.
const TINT: f32 = 0.22;
/// The same for the block that a click would add.
const GHOST: f32 = 0.10;

/// The test id of a block.
pub fn get_block_id(kind: BlockKind, id: &str) -> String {
    format!("s-stu-block-{kind:?}-{id}").to_lowercase()
}

/// The glyph of a kind.
fn get_icon(kind: BlockKind) -> Icon {
    // One glyph each
    match kind {
        BlockKind::Clip => Icon::Film,
        BlockKind::Zoom => Icon::ZoomIn,
        BlockKind::Speed => Icon::Zap,
        BlockKind::Annotation => Icon::Type,
        BlockKind::Caption => Icon::MessageSquare,
        BlockKind::Audio => Icon::Volume2,
    }
}

/// The colour of a kind.
fn get_color(look: &Look<'_>, kind: BlockKind) -> Color32 {
    let palette = look.theme.palette();
    // Neighbouring rows differ
    match kind {
        BlockKind::Clip => look.theme.accent.start,
        BlockKind::Zoom => palette.info,
        BlockKind::Speed => palette.warning,
        BlockKind::Annotation => palette.success,
        BlockKind::Caption => palette.text_secondary,
        BlockKind::Audio => palette.task_continue,
    }
}

/// The pointer over a part of a block.
pub(super) fn get_pointer(grab: Grab) -> CursorIcon {
    // The ends move sideways
    match grab {
        Grab::Edge(_) => CursorIcon::ResizeHorizontal,
        Grab::Body => CursorIcon::Grab,
    }
}

/// The command that selects exactly `selection`.
pub(super) fn select(selection: &Selection) -> StudioCmd {
    StudioCmd::new("studio.select", json!({ "selection": selection }))
}

/// `1.5×`.
pub fn format_factor(factor: f64) -> String {
    format!("{factor}\u{d7}")
}

/// The number of a block and its whole label.
fn get_labels(look: &Look<'_>, editor: &Editor, captions: &[ShownCue], block: &Block) -> (String, String) {
    let tr = |key: &str| look.i18n.tr(key);
    // Every kind has another number
    match block.kind {
        BlockKind::Clip => {
            let place = editor
                .clips
                .iter()
                .position(|clip| clip.id == block.id)
                .unwrap_or(0);
            let speed = editor.clips.get(place).map_or(1.0, |clip| clip.safe_speed());
            let name = format!("{} {}", tr("studio-block-clip"), place + 1);
            // The usual speed is not worth a word
            let speed = (speed != 1.0).then(|| format_factor(speed));
            let long = speed.iter().fold(name, |name, speed| format!("{name} · {speed}"));
            (speed.unwrap_or_else(|| (place + 1).to_string()), long)
        }
        BlockKind::Zoom => {
            let zoom = editor.zooms.iter().find(|zoom| zoom.id == block.id);
            let depth = zoom.map_or(1, |zoom| usize::from(zoom.depth));
            let factor = ZOOM_SCALES.get(depth.saturating_sub(1)).copied().unwrap_or(1.0);
            let short = format_factor(factor);
            (short.clone(), format!("{} {short}", tr("studio-block-zoom")))
        }
        BlockKind::Speed => {
            let region = editor.speeds.iter().find(|region| region.id == block.id);
            let short = format_factor(region.map_or(1.0, |region| region.speed));
            (short.clone(), format!("{} {short}", tr("studio-block-speed")))
        }
        BlockKind::Annotation => (String::new(), get_annotation_label(look, editor, &block.id)),
        BlockKind::Caption => (String::new(), caption_text(captions, &block.id).to_owned()),
        BlockKind::Audio => {
            let sound = editor.audio.iter().find(|sound| sound.id == block.id);
            let path = sound.map_or("", |sound| sound.audio_path.as_str());
            (String::new(), crate::open::display_name(path))
        }
    }
}

/// The words of a text, or what else the annotation is.
fn get_annotation_label(look: &Look<'_>, editor: &Editor, id: &str) -> String {
    let annotation = editor.annotations.iter().find(|one| one.id == id);
    // It was removed in the same frame
    let Some(annotation) = annotation else {
        // No text
        return String::new();
    };
    let first = annotation.content.lines().next().unwrap_or_default().trim();
    // Only a text has words; a picture holds its path there
    let key = match annotation.kind {
        AnnotationKind::Text if !first.is_empty() => return first.to_owned(),
        AnnotationKind::Text => "studio-block-text",
        AnnotationKind::Image => "studio-block-image",
        AnnotationKind::Figure => "studio-block-arrow",
        AnnotationKind::Blur => "studio-block-blur",
    };
    look.i18n.tr(key)
}

/// Whether `selection` names the block.
pub fn is_selected(selection: &Selection, block: &Block) -> bool {
    // Each kind has a place of its own
    let one = match block.kind {
        BlockKind::Clip => &selection.clip,
        BlockKind::Zoom => &selection.zoom,
        BlockKind::Speed => &selection.speed,
        BlockKind::Annotation => &selection.annotation,
        BlockKind::Caption => &selection.caption,
        BlockKind::Audio => &selection.audio,
    };
    let more = block.kind == BlockKind::Clip && selection.more_clips.contains(&block.id);
    more || one.as_deref() == Some(block.id.as_str())
}

/// The place of a block inside its row.
fn get_place(block: &Block, scale: &Scale, row: Rect) -> Rect {
    let (left, right) = span_px(block, scale);
    Rect::from_min_max(
        pos2(row.left() + left as f32, row.top() + 2.0),
        pos2(row.left() + right as f32, row.bottom() - 2.0),
    )
}

/// The icon and the label of a wide block.
fn render_wide(ui: &Ui, look: &Look<'_>, kind: BlockKind, text: &str, place: Rect) {
    // The glyph first, the text cut off at the end of the block
    let color = look.theme.palette().text;
    let side = vec2(GLYPH, GLYPH);
    let glyph = Rect::from_center_size(place.left_center() + vec2(SPACE_6 + GLYPH / 2.0, 0.0), side);
    get_icon(kind).image(GLYPH).tint(color).paint_at(ui, glyph);
    let at = pos2(glyph.right() + SPACE_4, place.center().y);
    ui.painter().with_clip_rect(place.intersect(ui.clip_rect())).text(
        at,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(LABEL),
        color,
    );
}

/// The glyph of a narrow block that has no number.
fn render_glyph(ui: &Ui, look: &Look<'_>, kind: BlockKind, place: Rect) {
    let glyph = Rect::from_center_size(place.center(), vec2(GLYPH, GLYPH));
    let image = get_icon(kind).image(GLYPH);
    image.tint(look.theme.palette().text).paint_at(ui, glyph);
}

/// The number of a narrow block.
fn render_narrow(ui: &Ui, look: &Look<'_>, text: &str, place: Rect) {
    ui.painter().text(
        place.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(LABEL),
        look.theme.palette().text,
    );
}

/// The loudness of a sound over its block, once it is known.
fn render_wave(ui: &Ui, editor: &Editor, waves: &Waveforms, block: &Block, (place, color): (Rect, Color32)) {
    let sound = editor.audio.iter().find(|sound| sound.id == block.id);
    // Only sounds have one, and it is read in the background
    let Some(peaks) = sound.and_then(|sound| waves.known(&sound.audio_path, 0)) else {
        // Nothing to draw yet
        return;
    };
    let count = (place.width() / WAVE) as usize;
    let length = (block.end_ms - block.start_ms) as f64;
    let half = place.height() / 2.0 - 2.0;
    let painter = ui.painter().with_clip_rect(place.intersect(ui.clip_rect()));
    // One line per bar, as high as it is loud
    for (index, loud) in bars(&peaks, length, count).into_iter().enumerate() {
        let x = place.left() + (index as f32 + 0.5) * WAVE;
        let high = (loud * half).max(0.5);
        let line = [pos2(x, place.center().y - high), pos2(x, place.center().y + high)];
        painter.line_segment(line, Stroke::new(1.0, color.gamma_multiply(0.7)));
    }
}

/// One block; its label gives way to its number or its glyph, and that to nothing, as it gets narrower.
pub(super) fn render_block(
    ui: &Ui,
    look: &Look<'_>,
    (data, captions): (&TimelineData<'_>, &[ShownCue]),
    block: &Block,
    (scale, row): (&Scale, Rect),
) -> Response {
    let (editor, selection) = (data.editor, data.selection);
    let place = get_place(block, scale, row);
    let id = get_block_id(block.kind, &block.id);
    // The pieces of a caption are blocks of their own
    let response = ui.interact(place, Id::unique((&id, block.start_ms)), Sense::click_and_drag());
    let (short, long) = get_labels(look, editor, captions, block);
    let is_picked = is_selected(selection, block);
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, &id);
    sx_ui_kit::a11y::set_label(ui.ctx(), &response, &long);
    sx_ui_kit::a11y::set_selected(ui.ctx(), &response, is_picked);
    let color = get_color(look, block.kind);
    ui.painter()
        .rect_filled(place, RADIUS_SM, color.gamma_multiply(TINT));
    render_wave(ui, editor, data.waves, block, (place, color));
    // The selected block has a strong edge
    let edge = if is_picked {
        Stroke::new(2.0, look.theme.palette().text)
    } else {
        Stroke::new(1.0, color)
    };
    ui.painter()
        .rect_stroke(place, RADIUS_SM, edge, StrokeKind::Inside);
    // As much as there is room for
    if place.width() >= WIDE {
        render_wide(ui, look, block.kind, &long, place);
    } else if place.width() >= NARROW && short.is_empty() {
        render_glyph(ui, look, block.kind, place);
    } else if place.width() >= NARROW {
        render_narrow(ui, look, &short, place);
    }
    response
}

/// The outline of the block that a click would add.
pub(super) fn render_ghost(
    ui: &Ui,
    look: &Look<'_>,
    data: &TimelineData<'_>,
    (all, op): (&[Block], &EditOp),
    (scale, row): (&Scale, Rect),
) {
    // No ghost where the click would be refused
    let Some(after) = preview_of(data.editor, op, data.source_ms) else {
        return;
    };
    let known = |block: &Block| {
        all.iter()
            .any(|one| (one.kind, &one.id) == (block.kind, &block.id))
    };
    // The operation added nothing
    let Some(block) = blocks_of(&after).into_iter().find(|block| !known(block)) else {
        // No ghost
        return;
    };
    let (place, color) = (get_place(&block, scale, row), get_color(look, block.kind));
    ui.painter()
        .rect_filled(place, RADIUS_SM, color.gamma_multiply(GHOST));
    ui.painter().rect_stroke(
        place,
        RADIUS_SM,
        Stroke::new(1.0, color.gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
    render_narrow(ui, look, "+", place);
}
