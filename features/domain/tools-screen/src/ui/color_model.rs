//! What the colour picker window (S-COM-06) shows and does. Pure state over the host's services: no drawing here.
//!
//! Original: `ColorPickerForm`. Ported from `$TS packages/ui-dom/src/tools/color-picker/color-picker-window.tsx`.

use crate::color::boxes::{
    ColorBoxValues, color_box_values, color_from_cmyk_boxes, color_from_decimal_box, color_from_hex_text,
    color_from_hsb_boxes, color_from_rgb_boxes,
};
use crate::color::field::{DrawStyle, color_from_field, field_point, slider_position};
use crate::color::service::{ColorCopyKind, ColorPickerState};
use crate::host::ScreenToolsHost;
use sx_color::Rgba;

/// The colour the standalone window opens on.
pub const RED: Rgba = Rgba {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

/// One of the numeric boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxId {
    /// Red 0..=255.
    Red,
    /// Green 0..=255.
    Green,
    /// Blue 0..=255.
    Blue,
    /// Alpha 0..=255.
    Alpha,
    /// Hue 0..=360.
    Hue,
    /// Saturation 0..=100.
    Saturation,
    /// Brightness 0..=100.
    Brightness,
    /// Cyan 0..=100.
    Cyan,
    /// Magenta 0..=100.
    Magenta,
    /// Yellow 0..=100.
    Yellow,
    /// Key 0..=100.
    Key,
    /// The decimal value.
    Decimal,
}

/// The number a numeric box shows.
pub fn get_box_value(boxes: &ColorBoxValues, id: BoxId) -> i32 {
    // Each box has its own field of the values
    match id {
        BoxId::Red => boxes.red,
        BoxId::Green => boxes.green,
        BoxId::Blue => boxes.blue,
        BoxId::Alpha => boxes.alpha,
        BoxId::Hue => boxes.hue,
        BoxId::Saturation => boxes.saturation,
        BoxId::Brightness => boxes.brightness,
        BoxId::Cyan => boxes.cyan,
        BoxId::Magenta => boxes.magenta,
        BoxId::Yellow => boxes.yellow,
        BoxId::Key => boxes.key,
        BoxId::Decimal => boxes.decimal,
    }
}

/// What the user asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum ColorAction {
    /// The pointer is at (x, y) of the field (fractions).
    Field(f64, f64),
    /// The pointer is at y of the slider (a fraction).
    Slider(f64),
    /// A mode was picked.
    Mode(usize),
    /// The hex box text changed.
    Hex(String),
    /// A numeric box changed.
    Box(BoxId, i32),
    /// A Copy menu item.
    Copy(ColorCopyKind),
    /// The eyedropper button.
    PickScreen,
    /// The clipboard button.
    PickClipboard,
    /// A palette swatch.
    Swatch(usize),
    /// Recent (true) or standard (false) palette.
    Palette(bool),
    /// The Previous swatch.
    SwapPrevious,
    /// OK (dialog mode).
    Ok,
    /// Cancel (dialog mode).
    Cancel,
}

/// What the window does after an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followup {
    /// Stay open.
    Stay,
    /// Hand the colour back and close.
    Accept(Rgba),
    /// Close without an answer.
    Close,
}

/// Everything drawn.
#[derive(Debug, Clone)]
pub struct ColorView {
    /// The colour.
    pub color: Rgba,
    /// The colour it replaced, once there is one.
    pub previous: Option<Rgba>,
    /// The mode.
    pub style: DrawStyle,
    /// The boxes.
    pub boxes: ColorBoxValues,
    /// The hex text as typed.
    pub hex: String,
    /// The marker in the field.
    pub field_point: (f64, f64),
    /// The marker on the slider.
    pub slider_y: f64,
    /// The palette shown.
    pub swatches: Vec<Rgba>,
    /// Whether it is the recent palette.
    pub recent_selected: bool,
    /// Dialog mode (OK and Cancel are shown).
    pub dialog: bool,
    /// An eyedropper pick is running.
    pub picking: bool,
}

/// The state of one window.
pub struct ColorState {
    host: ScreenToolsHost,
    session: Option<u64>,
    color: Rgba,
    previous: Option<Rgba>,
    style: DrawStyle,
    hex: String,
    palette: ColorPickerState,
    dialog: bool,
    picking: bool,
}

impl ColorState {
    /// A closed window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            palette: host.color().state(),
            host,
            session: None,
            color: RED,
            previous: None,
            style: DrawStyle::Hue,
            hex: color_box_values(RED).hex,
            dialog: false,
            picking: false,
        }
    }

    /// Whether a session is open.
    pub fn has_session(&self) -> bool {
        self.host.hub().color().is_some()
    }

    /// Takes over a new session: the starting colour, the palettes and the clipboard colour (Original: `OnOpened`).
    pub fn sync(&mut self) {
        // Without a session the model forgets the previous one
        let Some(session) = self.host.hub().color() else {
            // Nothing to show until a session opens
            self.session = None;
            return; // The model keeps no session
        };
        // The same session keeps its state
        if self.session == Some(session.id) {
            return;
        }
        self.session = Some(session.id);
        self.dialog = session.dialog.is_some();
        let start = session.dialog.unwrap_or(RED);
        self.color = start;
        self.previous = session.dialog.map(|_| start);
        self.style = DrawStyle::Hue;
        self.hex = color_box_values(start).hex;
        self.picking = false;
        self.palette = self.host.color().state();
        // A colour on the clipboard replaces the starting colour
        if let Some(clip) = self.host.color().clipboard_color() {
            self.choose(clip, true);
        }
    }

    /// Shows a new colour; the old one becomes Previous when asked (palette, tools), not while dragging.
    fn choose(&mut self, next: Rgba, remember: bool) {
        // Tools and palette clicks keep the colour they replace
        if remember {
            self.previous = Some(self.color);
        }
        self.color = next;
        self.hex = color_box_values(next).hex;
    }

    /// Looks for the end of a running eyedropper pick.
    pub fn poll(&mut self) {
        // Nothing is polled without a pick
        if !self.picking {
            return;
        }
        // Wait for the pick to finish
        let Some((color, palette)) = self.host.color().poll_pick() else {
            // Still picking: try again next frame
            return;
        };
        self.picking = false;
        self.palette = palette;
        // A cancelled pick keeps the current colour
        if let Some(color) = color {
            self.choose(color, true);
        }
    }

    /// Whether a pick is running (the window polls).
    pub fn is_busy(&self) -> bool {
        self.picking
    }

    /// What to draw.
    pub fn view(&self) -> ColorView {
        // The palette the toggle selected
        let swatches = if self.palette.recent_selected {
            self.palette.recent.clone()
        } else {
            self.palette.standard.clone()
        };
        ColorView {
            color: self.color,
            previous: self.previous,
            style: self.style,
            boxes: color_box_values(self.color),
            hex: self.hex.clone(),
            field_point: field_point(self.style, self.color),
            slider_y: slider_position(self.style, self.color),
            swatches,
            recent_selected: self.palette.recent_selected,
            dialog: self.dialog,
            picking: self.picking,
        }
    }

    /// The colour of a box edit.
    fn rgba_for_box(&self, id: BoxId, value: i32) -> Rgba {
        let b = color_box_values(self.color);
        // Each box edits its own model and keeps the rest
        match id {
            BoxId::Red => color_from_rgb_boxes(value, b.green, b.blue, b.alpha),
            BoxId::Green => color_from_rgb_boxes(b.red, value, b.blue, b.alpha),
            BoxId::Blue => color_from_rgb_boxes(b.red, b.green, value, b.alpha),
            BoxId::Alpha => color_from_rgb_boxes(b.red, b.green, b.blue, value),
            BoxId::Hue => color_from_hsb_boxes(value, b.saturation, b.brightness, b.alpha),
            BoxId::Saturation => color_from_hsb_boxes(b.hue, value, b.brightness, b.alpha),
            BoxId::Brightness => color_from_hsb_boxes(b.hue, b.saturation, value, b.alpha),
            BoxId::Cyan => color_from_cmyk_boxes(value, b.magenta, b.yellow, b.key, b.alpha),
            BoxId::Magenta => color_from_cmyk_boxes(b.cyan, value, b.yellow, b.key, b.alpha),
            BoxId::Yellow => color_from_cmyk_boxes(b.cyan, b.magenta, value, b.key, b.alpha),
            BoxId::Key => color_from_cmyk_boxes(b.cyan, b.magenta, b.yellow, value, b.alpha),
            BoxId::Decimal => Rgba {
                a: self.color.a,
                ..color_from_decimal_box(value)
            },
        }
    }

    /// Applies one action.
    pub fn apply(&mut self, action: ColorAction) -> Followup {
        // One arm per action
        match action {
            ColorAction::Field(x, y) => {
                self.choose(color_from_field(self.style, self.color, x, y, false), false)
            }
            ColorAction::Slider(y) => {
                self.choose(color_from_field(self.style, self.color, 0.0, y, true), false)
            }
            ColorAction::Mode(index) => self.style = DrawStyle::ALL.get(index).copied().unwrap_or(self.style),
            ColorAction::Hex(text) => self.apply_hex(text),
            ColorAction::Box(id, value) => self.choose(self.rgba_for_box(id, value), false),
            ColorAction::Copy(kind) => self.palette = self.host.color().copy(kind, self.color),
            ColorAction::PickScreen => self.picking = self.host.color().begin_pick(),
            ColorAction::PickClipboard => self.apply_clipboard(),
            ColorAction::Swatch(index) => self.apply_swatch(index),
            ColorAction::Palette(recent) => self.apply_palette(recent),
            ColorAction::SwapPrevious => self.apply_swap(),
            // OK hands the chosen colour back and closes the window
            ColorAction::Ok => return Followup::Accept(self.color),
            // Cancel closes the window without a colour
            ColorAction::Cancel => return Followup::Close,
        }
        Followup::Stay
    }

    /// Typing keeps the text as typed; the colour follows once the text is a colour (Original: `OnHexTextChanged`).
    fn apply_hex(&mut self, text: String) {
        // A half-typed value keeps the colour it had
        if let Some(parsed) = color_from_hex_text(&text) {
            self.color = parsed;
        }
        self.hex = text;
    }

    /// The clipboard button: no colour there changes nothing.
    fn apply_clipboard(&mut self) {
        // Only a colour on the clipboard is taken
        if let Some(clip) = self.host.color().clipboard_color() {
            self.choose(clip, true);
        }
    }

    /// A palette swatch becomes the colour; the old one becomes Previous.
    fn apply_swatch(&mut self, index: usize) {
        // The palette the toggle selected
        let list = if self.palette.recent_selected {
            &self.palette.recent
        } else {
            &self.palette.standard
        };
        // A stale index picks nothing
        if let Some(color) = list.get(index).copied() {
            self.choose(color, true);
        }
    }

    /// Switches the palette and remembers the choice.
    fn apply_palette(&mut self, recent: bool) {
        self.host.color().set_recent_selected(recent);
        self.palette.recent_selected = recent;
    }

    /// Clicking Previous swaps it with the current colour.
    fn apply_swap(&mut self) {
        // Without a Previous there is nothing to swap
        if let Some(previous) = self.previous {
            let old = self.color;
            self.choose(previous, false);
            self.previous = Some(old);
        }
    }
}
