//! The crop editor (S-STU-23): the whole recording with a frame around the visible part, and the frame's numbers in pixels.
//!
//! Original: none (deviation X19, plan v8 U-34).

use super::preview::{PreviewTexture, render_preview};
use super::{Look, StudioCmd};
use crate::controls::{RATIOS, get_patch};
use crate::crop_model::{HANDLES, Handle, drag, to_pixels, with_pixel, with_ratio};
use crate::edit::EditOp;
use crate::hub::CropOf;
use egui::{Color32, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use serde_json::json;
use sx_studio_model::{Crop, Editor};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, SPACE_12};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, NumberFieldSpec, SelectOption, SelectSpec, button_wide, field, number_field,
    panel_head, select,
};

/// Side of a handle, and of the place where it can be taken.
const HANDLE: f32 = 8.0;
const GRIP: f32 = 18.0;
/// How dark the hidden part is.
const SHADE: Color32 = Color32::from_black_alpha(150);

/// The numbers in the order of [`to_pixels`].
const FIELDS: [(&str, &str); 4] = [
    ("s-stu-23-x", "studio-crop-left"),
    ("s-stu-23-y", "studio-crop-top"),
    ("s-stu-23-width", "studio-crop-width"),
    ("s-stu-23-height", "studio-crop-height"),
];

/// What the crop editor keeps between frames.
#[derive(Debug, Default)]
pub struct CropState {
    /// The place in [`RATIOS`] whose shape is kept; `None` is free.
    ratio: Option<usize>,
    /// The handle that is held, and the crop when it was taken.
    held: Option<(Handle, Crop)>,
}

/// Width through height of a shape such as `16:9`. The first name is the recording's own shape.
fn get_ratio(index: usize, size: (u32, u32)) -> Option<f64> {
    let name = RATIOS.get(index)?;
    let own = f64::from(size.0) / f64::from(size.1).max(1.0);
    // Only the recording's own shape has no numbers
    name.split_once(':').map_or(Some(own), |(w, h)| {
        Some(w.parse::<f64>().ok()? / h.parse::<f64>().ok()?)
    })
}

/// What the open crop editor cuts.
#[derive(Clone, Copy)]
pub struct CropTarget<'a> {
    /// The recording or the webcam.
    pub of: CropOf,
    /// The part that is visible now.
    pub crop: &'a Crop,
    /// Width and height of all of it.
    pub size: (u32, u32),
}

impl<'a> CropTarget<'a> {
    /// The target `of` in `editor`; `sizes` are the ones of the recording and the webcam.
    pub fn new(of: CropOf, editor: &'a Editor, sizes: ((u32, u32), (u32, u32))) -> Self {
        // Each keeps its crop in its own place
        let (crop, size) = match of {
            CropOf::Recording => (&editor.frame.crop_region, sizes.0),
            CropOf::Webcam => (&editor.webcam.crop_region, sizes.1),
        };
        Self { of, crop, size }
    }
}

/// The command that stores a crop.
fn set_crop(of: CropOf, crop: Crop) -> StudioCmd {
    // The place of the value in the project
    let path = match of {
        CropOf::Recording => "cropRegion",
        CropOf::Webcam => "webcam/cropRegion",
    };
    let values = get_patch(path, serde_json::to_value(crop).unwrap_or_default());
    StudioCmd::new(
        "studio.edit",
        serde_json::to_value(EditOp::SetLook { values }).unwrap_or_default(),
    )
}

/// The visible part inside the drawn recording.
fn get_frame(crop: &Crop, picture: Rect) -> Rect {
    let at = |x: f64, y: f64| {
        pos2(
            picture.left() + picture.width() * x as f32,
            picture.top() + picture.height() * y as f32,
        )
    };
    Rect::from_min_max(at(crop.x, crop.y), at(crop.x + crop.width, crop.y + crop.height))
}

/// Where a handle sits on the frame.
fn get_spot(handle: Handle, frame: Rect) -> egui::Pos2 {
    frame.center()
        + vec2(
            f32::from(handle.x) * frame.width(),
            f32::from(handle.y) * frame.height(),
        ) / 2.0
}

/// The pointer over a handle.
fn get_pointer(handle: Handle) -> CursorIcon {
    // The direction in which it moves
    match (handle.x, handle.y) {
        (0, 0) => CursorIcon::Move,
        (0, _) => CursorIcon::ResizeVertical,
        (_, 0) => CursorIcon::ResizeHorizontal,
        (x, y) if x == y => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    }
}

/// The hidden part, the frame and its handles.
fn paint(ui: &Ui, look: &Look<'_>, picture: Rect, frame: Rect) {
    let painter = ui.painter();
    // Above, below, left and right of the frame
    for shade in [
        Rect::from_min_max(picture.min, pos2(picture.right(), frame.top())),
        Rect::from_min_max(pos2(picture.left(), frame.bottom()), picture.max),
        Rect::from_min_max(pos2(picture.left(), frame.top()), frame.left_bottom()),
        Rect::from_min_max(frame.right_top(), pos2(picture.right(), frame.bottom())),
    ] {
        painter.rect_filled(shade, 0.0, SHADE);
    }
    let accent = look.theme.accent.start;
    painter.rect_stroke(frame, 0.0, Stroke::new(1.5, accent), StrokeKind::Inside);
    // The middle has no mark
    for handle in HANDLES.iter().filter(|handle| (handle.x, handle.y) != (0, 0)) {
        let mark = Rect::from_center_size(get_spot(*handle, frame), Vec2::splat(HANDLE));
        painter.rect(
            mark,
            1.0,
            Color32::WHITE,
            Stroke::new(1.0, accent),
            StrokeKind::Outside,
        );
    }
}

/// The handles take the pointer; answers the changed crop.
fn ask_handles(
    ui: &Ui,
    crop: &Crop,
    (picture, size): (Rect, (u32, u32)),
    state: &mut CropState,
) -> Option<Crop> {
    let frame = get_frame(crop, picture);
    let mut changed = None;
    // The middle lies under the others, so it comes first
    for handle in HANDLES.iter().rev() {
        // The middle moves the frame, a handle only one side
        let place = if (handle.x, handle.y) == (0, 0) {
            frame
        } else {
            Rect::from_center_size(get_spot(*handle, frame), Vec2::splat(GRIP))
        };
        let id = format!("s-stu-23-handle-{}-{}", handle.x, handle.y);
        let response = ui.interact(place, Id::unique(&id), Sense::drag());
        sx_ui_kit::a11y::annotate(ui.ctx(), &response, &id);
        // The crop at the start of the drag, so that rounding never adds up
        if response.drag_started() {
            state.held = Some((*handle, *crop));
        }
        // The pointer shows the direction
        if response.hovered() || response.dragged() {
            ui.set_cursor_icon(get_pointer(*handle));
        }
        changed = get_dragged(ui, &response, (picture, size), state).or(changed);
    }
    changed
}

/// The crop that a held handle makes now.
fn get_dragged(
    ui: &Ui,
    response: &egui::Response,
    (picture, size): (Rect, (u32, u32)),
    state: &CropState,
) -> Option<Crop> {
    let (handle, from) = state.held.as_ref().filter(|_| response.dragged())?;
    let moved = response.total_drag_delta()?;
    let scale = f64::from(size.0) / f64::from(picture.width().max(1.0));
    let by = (f64::from(moved.x) * scale, f64::from(moved.y) * scale);
    let square = ui.input(|input| input.modifiers.shift);
    let kept = state.ratio.and_then(|index| get_ratio(index, size));
    // Shift makes a square whatever shape is chosen
    let ratio = if square { Some(1.0) } else { kept };
    Some(drag(from, *handle, by, ratio, size))
}

/// The recording with the frame over it.
pub fn render_crop_stage(
    ui: &mut Ui,
    look: &Look<'_>,
    (texture, area): (&PreviewTexture, Rect),
    CropTarget { of, crop, size }: CropTarget<'_>,
    state: &mut CropState,
    out: &mut Vec<StudioCmd>,
) {
    let picture = render_preview(ui, look, texture, area);
    // The frame follows the pointer in the same picture
    let changed = ask_handles(ui, crop, (picture, size), state);
    let frame = get_frame(changed.as_ref().unwrap_or(crop), picture);
    paint(ui, look, picture, frame);
    out.extend(changed.map(|crop| set_crop(of, crop)));
}

/// A button as wide as the panel.
fn render_button(ui: &mut Ui, look: &Look<'_>, (id, text, icon): (&str, &str, Icon), is_main: bool) -> bool {
    let label = look.i18n.tr(text);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: Some(icon),
        hint: None,
        // The main button has the accent
        variant: if is_main {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Default
        },
        active: is_main,
        enabled: true,
        height: H_MD,
    };
    // It fills the column
    let width = ui.available_width();
    button_wide(ui, look.theme, &spec, width).clicked()
}

/// The shape that the frame keeps; answers the crop with a newly chosen one.
fn render_shape(
    ui: &mut Ui,
    look: &Look<'_>,
    (crop, size): (&Crop, (u32, u32)),
    state: &mut CropState,
) -> Option<Crop> {
    let free = look.i18n.tr("studio-crop-free");
    let own = look.i18n.tr("studio-ratio-native");
    let rest = RATIOS.iter().skip(1).copied();
    let options: Vec<SelectOption<'_>> = [free.as_str(), own.as_str()]
        .into_iter()
        .chain(rest)
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let mut picked = Some(state.ratio.map_or(0, |index| index + 1));
    // The first entry is the free shape
    let before = picked;
    let label = look.i18n.tr("studio-crop-shape");
    field(ui, look.theme, &label, None, |ui| {
        let spec = SelectSpec {
            id: "s-stu-23-shape",
            label: &label,
            options: &options,
            placeholder: "",
            enabled: true,
            width: ui.available_width(),
        };
        select(ui, look.theme, &spec, &mut picked)
    });
    // The frame takes the new shape at once
    if picked == before {
        return None;
    }
    state.ratio = picked.and_then(|index| index.checked_sub(1));
    let ratio = state.ratio.and_then(|index| get_ratio(index, size))?;
    Some(with_ratio(crop, ratio, size))
}

/// The numbers of the frame, its shape, and the way out.
pub fn render_crop_panel(
    ui: &mut Ui,
    look: &Look<'_>,
    CropTarget { of, crop, size }: CropTarget<'_>,
    state: &mut CropState,
    out: &mut Vec<StudioCmd>,
) {
    ui.spacing_mut().item_spacing.y = SPACE_12;
    panel_head(ui, look.theme, "s-stu-23", &look.i18n.tr("studio-crop"), |_| ());
    let mut changed = render_shape(ui, look, (crop, size), state);
    let ratio = state.ratio.and_then(|index| get_ratio(index, size));
    // Left, top, width and height
    for (index, ((id, key), now)) in FIELDS.iter().zip(to_pixels(crop, size)).enumerate() {
        let label = look.i18n.tr(key);
        let mut value = now.round();
        let edited = field(ui, look.theme, &label, None, |ui| {
            let spec = NumberFieldSpec {
                id,
                label: &label,
                min: 0.0,
                max: f64::from(size.0.max(size.1)),
                step: 1.0,
                enabled: true,
                width: ui.available_width(),
                suffix: Some("px"),
            };
            number_field(ui, look.theme, &spec, &mut value).changed()
        });
        changed = edited
            .then(|| with_pixel(crop, index, value, ratio, size))
            .or(changed);
    }
    out.extend(changed.map(|crop| set_crop(of, crop)));
    ui.label(look.i18n.tr("studio-crop-hint"));
    // The whole recording again
    if render_button(
        ui,
        look,
        ("s-stu-23-reset", "studio-crop-reset", Icon::RotateCcw),
        false,
    ) {
        out.push(set_crop(of, Crop::default()));
    }
    // The crop is stored already
    if render_button(ui, look, ("s-stu-23-done", "studio-crop-done", Icon::Check), true) {
        out.push(StudioCmd::new("studio.crop", json!({ "open": false })));
    }
}
