//! What the screen colour picker overlay (S-CAP-02) shows and does: the preview that follows the pointer, the pixel
//! under it and the pick. Pure state over the screen picker service: no drawing here.
//!
//! Original: `ScreenColorPickerForm`. Ported from `$TS packages/ui-dom/src/tools/color-picker/screen-color-picker-window.tsx`.

use crate::screen_picker::{ScreenColorPickerService, ScreenPickerFrame, ScreenSample};
use std::sync::Arc;
use sx_color::Rgba;

/// Original: `MagnifierPixelCount`: the magnifier shows this many pixels square.
pub const MAGNIFIER_PIXELS: i32 = 15;
/// Each magnified pixel is drawn this many points wide.
pub const MAGNIFIER_ZOOM: f32 = 8.0;
/// Original: `PreviewOffset`.
pub const PREVIEW_OFFSET: f32 = 18.0;
/// The preview box width in points.
pub const PREVIEW_WIDTH: f32 = 140.0;
/// The preview box height in points.
pub const PREVIEW_HEIGHT: f32 = 190.0;

/// Original: `MovePreviewNextToCursor`: right and below the pointer, flipped to the other side near the edges, always
/// inside the window.
pub fn preview_position(pointer: (f32, f32), width: f32, height: f32) -> (f32, f32) {
    let mut x = pointer.0 + PREVIEW_OFFSET;
    let mut y = pointer.1 + PREVIEW_OFFSET;
    // Not enough room on the right: the box goes to the left of the pointer
    if x + PREVIEW_WIDTH > width {
        x = pointer.0 - PREVIEW_WIDTH - PREVIEW_OFFSET;
    }
    // Not enough room below: the box goes above the pointer
    if y + PREVIEW_HEIGHT > height {
        y = pointer.1 - PREVIEW_HEIGHT - PREVIEW_OFFSET;
    }
    // Always inside the window
    (
        x.max(0.0).min((width - PREVIEW_WIDTH).max(0.0)),
        y.max(0.0).min((height - PREVIEW_HEIGHT).max(0.0)),
    )
}

/// What the user did on the overlay (points are window coordinates).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScreenAction {
    /// The pointer moved.
    Move(f32, f32),
    /// The left button went down.
    Press(f32, f32),
    /// The left button came up; the flag is Ctrl (or Cmd).
    Release(f32, f32, bool),
    /// The right button came up.
    RightRelease,
    /// Esc.
    Cancel,
    /// An arrow key: (dx, dy) in pixel steps, Shift makes them ten.
    Arrow(i32, i32, bool),
}

/// What the window does after an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followup {
    /// Stay open.
    Stay,
    /// The pick ended (picked or cancelled): close the window.
    Close,
}

/// The preview box.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewView {
    /// Where the box sits, in points.
    pub position: (f32, f32),
    /// The colour under the pointer.
    pub color: Rgba,
    /// The info text.
    pub info_text: String,
    /// Whether the magnifier shows.
    pub show_magnifier: bool,
    /// The magnified pixels, row by row; `None` outside the picture.
    pub cells: Vec<Option<Rgba>>,
}

/// The pixel of the picture, if it is inside.
fn pixel_at(frame: &ScreenPickerFrame, x: i32, y: i32) -> Option<Rgba> {
    // Outside the picture there is no pixel
    if x < 0 || y < 0 || x >= frame.width as i32 || y >= frame.height as i32 {
        return None;
    }
    let i = (y as usize * frame.width as usize + x as usize) * 4;
    let px = frame.rgba.get(i..i + 3)?;
    Some(Rgba {
        r: px[0],
        g: px[1],
        b: px[2],
        a: 255,
    })
}

/// The state of the overlay.
pub struct ScreenState {
    picker: ScreenColorPickerService,
    frame: Option<ScreenPickerFrame>,
    sample: Option<ScreenSample>,
    pointer: Option<(f32, f32)>,
    press: Option<(i32, i32)>,
    window: (f32, f32),
}

impl ScreenState {
    /// A closed overlay over `picker`.
    pub fn new(picker: ScreenColorPickerService) -> Self {
        Self {
            picker,
            frame: None,
            sample: None,
            pointer: None,
            press: None,
            window: (1.0, 1.0),
        }
    }

    /// Whether a pick is running (the overlay is open).
    pub fn is_active(&self) -> bool {
        self.picker.active()
    }

    /// The frozen picture, once a pick runs.
    pub fn frame(&self) -> Option<&ScreenPickerFrame> {
        self.frame.as_ref()
    }

    /// Takes over a new pick: its frozen picture replaces the old one and the pointer state starts again.
    pub fn sync(&mut self, window: (f32, f32)) {
        self.window = window;
        // No pick: the overlay holds nothing
        if !self.picker.active() {
            self.frame = None;
            return;
        }
        // No frame yet means nothing to show
        let Some(next) = self.picker.frame(None) else {
            return;
        };
        let same = self
            .frame
            .as_ref()
            .is_some_and(|f| Arc::ptr_eq(&f.rgba, &next.rgba));
        // The same freeze keeps its pointer state
        if same {
            return;
        }
        self.frame = Some(next);
        self.sample = None;
        self.pointer = None;
        self.press = None;
    }

    /// Picture pixels per point.
    fn scale(&self) -> f32 {
        self.frame
            .as_ref()
            .map_or(1.0, |f| f.width as f32 / self.window.0.max(1.0))
    }

    /// The picture pixel under a window point.
    fn to_picture(&self, x: f32, y: f32) -> (i32, i32) {
        let scale = self.scale();
        ((x * scale).floor() as i32, (y * scale).floor() as i32)
    }

    /// Asks the service for the colour under a point and moves the preview there.
    fn update(&mut self, x: f32, y: f32) {
        self.pointer = Some((x, y));
        let (px, py) = self.to_picture(x, y);
        // Outside the picture the box keeps its last colour
        if let Some(sample) = self.picker.sample(px, py, None) {
            self.sample = Some(sample);
        }
    }

    /// What the preview shows; `None` before the first pointer position and colour.
    pub fn preview(&self) -> Option<PreviewView> {
        let (frame, sample, pointer) = (self.frame.as_ref()?, self.sample.as_ref()?, self.pointer?);
        let (cx, cy) = self.to_picture(pointer.0, pointer.1);
        let radius = MAGNIFIER_PIXELS / 2;
        // The pixels around the pointer, row by row
        let cells = (-radius..=radius)
            .flat_map(|dy| (-radius..=radius).map(move |dx| (dx, dy)))
            .map(|(dx, dy)| pixel_at(frame, cx + dx, cy + dy))
            .collect();
        Some(PreviewView {
            position: preview_position(pointer, self.window.0, self.window.1),
            color: sample.color,
            info_text: sample.info_text.clone(),
            show_magnifier: frame.show_magnifier,
            cells,
        })
    }

    /// Applies one action.
    pub fn apply(&mut self, action: ScreenAction) -> Followup {
        // One arm per action
        match action {
            ScreenAction::Move(x, y) => self.update(x, y),
            ScreenAction::Press(x, y) => self.apply_press(x, y),
            ScreenAction::Release(_, _, ctrl) => return self.apply_release(ctrl),
            ScreenAction::RightRelease | ScreenAction::Cancel => return self.apply_cancel(),
            ScreenAction::Arrow(dx, dy, shift) => self.apply_arrow(dx, dy, shift),
        }
        Followup::Stay
    }

    /// The preview shows the pressed pixel so the info text matches what the click copies; the pixel is remembered.
    fn apply_press(&mut self, x: f32, y: f32) {
        self.update(x, y);
        self.press = Some(self.to_picture(x, y));
    }

    /// A left release picks the pixel that was pressed, with Ctrl taken from the release.
    fn apply_release(&mut self, ctrl: bool) -> Followup {
        // A release without a press picks nothing
        let Some((x, y)) = self.press.take() else {
            return Followup::Stay;
        };
        // A point outside the picture leaves the pick running
        if self.picker.finish(x, y, ctrl, None).is_none() {
            return Followup::Stay;
        }
        Followup::Close
    }

    /// Esc or a right click.
    fn apply_cancel(&mut self) -> Followup {
        self.picker.cancel();
        Followup::Close
    }

    /// Arrows move the sampled pixel by one picture pixel, Shift by ten.
    fn apply_arrow(&mut self, dx: i32, dy: i32, shift: bool) {
        // Shift moves ten pixels instead of one
        let step = if shift { 10.0 } else { 1.0 } / self.scale();
        let at = self.pointer.unwrap_or((0.0, 0.0));
        self.update(at.0 + dx as f32 * step, at.1 + dy as f32 * step);
    }
}
