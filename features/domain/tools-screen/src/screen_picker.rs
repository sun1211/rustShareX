//! The screen colour picker's backing. Original: `ScreenColorPickerWindow`; flow 15 §3; ported from
//! `$TS packages/core/src/services/screen-color-picker-service.ts`. The screen is frozen when the tool starts, the window
//! follows the pointer and asks for the colour and info text under it, a click picks (Ctrl+click uses `FormatCtrl`),
//! Esc or a right click cancels. Every display is frozen with one window each; positions are virtual-screen pixels.

use std::sync::{Arc, Mutex};
use sx_color::Rgba;
use sx_tokens::{PixelColor, PixelPosition, format_pixel_info};

use crate::color::service::{EyedropperPoll, ScreenEyedropper};

/// One display as pixels.
#[derive(Debug, Clone)]
pub struct FrozenShot {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// RGBA bytes, row by row.
    pub rgba: Arc<Vec<u8>>,
    /// The backing scale of the display.
    pub scale_factor: f64,
    /// The display id; empty for a single unnamed display.
    pub display: String,
    /// Where the display sits in the virtual screen.
    pub origin: (i32, i32),
}

/// Every display as pixels, the one under the cursor first; empty when nothing can be captured.
pub trait ScreenFreezer: Send + Sync {
    /// Captures the screen now.
    fn capture(&self) -> Vec<FrozenShot>;
}

/// The `ScreenColorPickerOptions` the picker reads (Original: `Format`, `FormatCtrl`, `InfoText`, `ShowMagnifier`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenPickerOptions {
    /// What a click copies.
    pub format: String,
    /// What Ctrl+click copies.
    pub format_ctrl: String,
    /// The live text beside the pointer.
    pub info_text: String,
    /// Whether the magnifier shows.
    pub show_magnifier: bool,
}

impl Default for ScreenPickerOptions {
    fn default() -> Self {
        Self {
            format: "$HEX".to_owned(),
            format_ctrl: "$r255, $g255, $b255".to_owned(),
            info_text: "#$HEX".to_owned(),
            show_magnifier: true,
        }
    }
}

/// Where the picker gets its options and says "Copied to clipboard".
pub trait PickerEnv: Send + Sync {
    /// The current options.
    fn options(&self) -> ScreenPickerOptions;
    /// Puts text on the clipboard.
    fn copy_text(&self, text: &str);
    /// The "Copied to clipboard: …" toast.
    fn notify(&self, text: &str);
}

/// The picture a window shows.
#[derive(Debug, Clone)]
pub struct ScreenPickerFrame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// RGBA bytes.
    pub rgba: Arc<Vec<u8>>,
    /// The backing scale.
    pub scale_factor: f64,
    /// Whether the magnifier shows.
    pub show_magnifier: bool,
}

/// What the pointer is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenSample {
    /// The pixel colour.
    pub color: Rgba,
    /// The formatted info text.
    pub info_text: String,
}

/// A finished pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenPick {
    /// The colour.
    pub color: Rgba,
    /// Virtual-screen x.
    pub x: i32,
    /// Virtual-screen y.
    pub y: i32,
    /// Ctrl was held: `FormatCtrl` was used.
    pub ctrl: bool,
}

/// What a pick does with the colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickMode {
    /// Copy the formatted colour on click.
    Copy,
    /// Only report it (the eyedropper).
    Return,
}

/// How the current pick stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickOutcome {
    /// Not finished.
    Pending,
    /// Picked.
    Picked(ScreenPick),
    /// Cancelled.
    Cancelled,
}

struct Frozen {
    shot: FrozenShot,
    frame: ScreenPickerFrame,
}

struct Inner {
    pictures: Vec<Frozen>,
    mode: PickMode,
    outcome: PickOutcome,
    active: bool,
}

/// The screen colour picker service.
#[derive(Clone)]
pub struct ScreenColorPickerService {
    freezer: Arc<dyn ScreenFreezer>,
    env: Arc<dyn PickerEnv>,
    inner: Arc<Mutex<Inner>>,
}

/// The pixel at a point, `None` outside the picture.
fn pixel(shot: &FrozenShot, x: i32, y: i32) -> Option<Rgba> {
    // Outside the frozen picture there is no colour
    if x < 0 || y < 0 || x >= shot.width as i32 || y >= shot.height as i32 {
        return None;
    }
    let i = (y as usize * shot.width as usize + x as usize) * 4;
    let px = shot.rgba.get(i..i + 3)?;
    Some(Rgba {
        r: px[0],
        g: px[1],
        b: px[2],
        a: 255,
    })
}

/// A colour as the token formatter takes it.
fn token_color(c: Rgba) -> PixelColor {
    PixelColor {
        r: c.r,
        g: c.g,
        b: c.b,
    }
}

impl ScreenColorPickerService {
    /// A service over the outside.
    pub fn new(freezer: Arc<dyn ScreenFreezer>, env: Arc<dyn PickerEnv>) -> Self {
        Self {
            freezer,
            env,
            inner: Arc::new(Mutex::new(Inner {
                pictures: Vec::new(),
                mode: PickMode::Copy,
                outcome: PickOutcome::Cancelled,
                active: false,
            })),
        }
    }

    /// Runs `f` over the state; a poisoned lock still holds usable data.
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut guard)
    }

    /// Freezes the screen and starts a pick; false when nothing could be captured.
    pub fn begin(&self, mode: PickMode) -> bool {
        let shots = self.freezer.capture();
        // Without a capture there is nothing to pick from
        if shots.is_empty() {
            return false;
        }
        let show_magnifier = self.env.options().show_magnifier;
        // Each display keeps its own picture, scale and origin
        let pictures = shots
            .into_iter()
            .map(|shot| Frozen {
                frame: ScreenPickerFrame {
                    width: shot.width,
                    height: shot.height,
                    rgba: Arc::clone(&shot.rgba),
                    scale_factor: shot.scale_factor,
                    show_magnifier,
                },
                shot,
            })
            .collect();
        self.with(|i| {
            i.pictures = pictures;
            i.mode = mode;
            i.outcome = PickOutcome::Pending;
            i.active = true;
        });
        true
    }

    /// The freezer the service captures with (the ruler freezes through the same one).
    pub fn freezer(&self) -> Arc<dyn ScreenFreezer> {
        Arc::clone(&self.freezer)
    }

    /// Whether a pick is running (its windows are open).
    pub fn active(&self) -> bool {
        self.with(|i| i.active)
    }

    /// The ids of the frozen displays, the default (cursor) one first; empty for a single unnamed display.
    pub fn displays(&self) -> Vec<String> {
        self.with(|i| {
            i.pictures
                .iter()
                .map(|p| p.shot.display.clone())
                .filter(|d| !d.is_empty())
                .collect()
        })
    }

    /// The frozen picture of a display (default: the first one).
    pub fn frame(&self, display: Option<&str>) -> Option<ScreenPickerFrame> {
        self.with(|i| Self::find(&i.pictures, display).map(|p| p.frame.clone()))
    }

    /// The picture of `display`, the first when none is named.
    fn find<'a>(pictures: &'a [Frozen], display: Option<&str>) -> Option<&'a Frozen> {
        // A named display must match; otherwise the first one is the default
        match display {
            Some(name) => pictures.iter().find(|p| p.shot.display == name),
            None => pictures.first(),
        }
    }

    /// The colour under a picture pixel, with its virtual-screen position.
    fn at(&self, x: i32, y: i32, display: Option<&str>) -> Option<(Rgba, PixelPosition)> {
        self.with(|i| {
            let picture = Self::find(&i.pictures, display)?;
            let color = pixel(&picture.shot, x, y)?;
            // The position is a screen pixel, so the display's own origin is added
            Some((
                color,
                PixelPosition {
                    x: picture.shot.origin.0 + x,
                    y: picture.shot.origin.1 + y,
                },
            ))
        })
    }

    /// The colour and info text under a picture pixel; `None` outside the picture (the info text keeps its last value).
    pub fn sample(&self, x: i32, y: i32, display: Option<&str>) -> Option<ScreenSample> {
        let (color, position) = self.at(x, y, display)?;
        let text = format_pixel_info(
            &self.env.options().info_text,
            &token_color(color),
            &position,
            "\n",
        );
        Some(ScreenSample {
            color,
            info_text: text,
        })
    }

    /// A click: the pick at a picture pixel; `None` when the point is outside the picture.
    pub fn finish(&self, x: i32, y: i32, ctrl: bool, display: Option<&str>) -> Option<ScreenPick> {
        // A click outside the picture picks nothing
        let (color, position) = self.at(x, y, display)?;
        // The pick records the colour, its pixel and the Ctrl state
        let pick = ScreenPick {
            color,
            x: position.x,
            y: position.y,
            ctrl,
        };
        // "copy" puts the Format (or FormatCtrl with Ctrl) text on the clipboard and says so
        // Only the copy mode touches the clipboard
        if self.with(|i| i.mode) == PickMode::Copy {
            let options = self.env.options();
            // Ctrl picks the second format
            let template = if ctrl {
                &options.format_ctrl
            } else {
                &options.format
            };
            let text = format_pixel_info(template, &token_color(color), &position, "\n");
            self.env.copy_text(&text);
            self.env.notify(&format!("Copied to clipboard: {text}"));
        }
        self.with(|i| {
            i.outcome = PickOutcome::Picked(pick);
            i.active = false;
        });
        Some(pick)
    }

    /// Esc, a right click or closing the window.
    pub fn cancel(&self) {
        self.with(|i| {
            // A pick that already ended keeps its outcome
            if i.active {
                i.outcome = PickOutcome::Cancelled;
            }
            i.active = false;
        });
    }

    /// How the current pick stands.
    pub fn outcome(&self) -> PickOutcome {
        self.with(|i| i.outcome)
    }
}

/// The eyedropper over a screen colour picker in "return" mode.
pub struct PickerEyedropper(pub ScreenColorPickerService);

impl ScreenEyedropper for PickerEyedropper {
    fn begin(&self) -> bool {
        self.0.begin(PickMode::Return)
    }

    fn poll(&self) -> EyedropperPoll {
        // The pick's outcome maps one to one
        match self.0.outcome() {
            PickOutcome::Pending => EyedropperPoll::Pending,
            PickOutcome::Picked(p) => EyedropperPoll::Picked(p.color),
            PickOutcome::Cancelled => EyedropperPoll::Cancelled,
        }
    }
}
