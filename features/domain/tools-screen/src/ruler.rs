//! The ruler's backing. Original: `RulerOverlayControl`; flow 15 §11; ported from
//! `$TS packages/core/src/services/ruler-service.ts`. The screen is frozen when the tool starts; the window sends the
//! pointer and keys as inputs in picture pixels and draws the view it gets back.

use crate::screen_picker::ScreenFreezer;
use std::sync::{Arc, Mutex};
use sx_platform::clipboard::Clipboard;
use sx_tools_data::ruler::{PixelImage, PixelPoint, RulerAxis, RulerSession, RulerView};

/// One input from the window, in picture pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RulerInput {
    /// The pointer moved.
    Move(i32, i32),
    /// Left button down.
    Down(i32, i32),
    /// Left button up.
    Up(i32, i32),
    /// Middle click.
    Middle(i32, i32),
    /// Right button up: removes the measurement under it.
    Remove(i32, i32),
    /// The wheel: `delta_y` is +1 for more tolerance, -1 for less.
    Wheel(f64, i32, i32),
    /// Arrow keys move the pointer.
    Nudge(i32, i32),
    /// Sets the axis.
    Axis(RulerAxis),
    /// Flips the axis.
    ToggleAxis,
    /// Removes every measurement.
    Clear,
    /// Copies the newest measurement's text.
    Copy,
}

/// What an input led to.
#[derive(Debug, Clone, PartialEq)]
pub struct RulerReply {
    /// What the overlay draws now.
    pub view: RulerView,
    /// A right click removed a measurement.
    pub removed: bool,
    /// The text that was copied.
    pub copied: Option<String>,
}

/// The frozen picture of the ruler.
#[derive(Debug, Clone)]
pub struct RulerFrame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// RGBA bytes.
    pub rgba: Arc<Vec<u8>>,
    /// The backing scale of the display.
    pub scale_factor: f64,
}

struct Running {
    session: RulerSession,
    frame: RulerFrame,
}

/// The ruler service; clones share one state.
#[derive(Clone)]
pub struct RulerService {
    freezer: Arc<dyn ScreenFreezer>,
    clipboard: Arc<dyn Clipboard>,
    inner: Arc<Mutex<Option<Running>>>,
}

impl RulerService {
    /// A service over the outside.
    pub fn new(freezer: Arc<dyn ScreenFreezer>, clipboard: Arc<dyn Clipboard>) -> Self {
        Self {
            freezer,
            clipboard,
            inner: Arc::new(Mutex::new(None)),
        }
    }

    /// Runs `f` over the state; a poisoned lock still holds usable data.
    fn with<R>(&self, f: impl FnOnce(&mut Option<Running>) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut guard)
    }

    /// Freezes the screen and starts a session; false when nothing could be captured.
    pub fn begin(&self) -> bool {
        // The first display is the one under the cursor
        let Some(shot) = self.freezer.capture().into_iter().next() else {
            return false;
        };
        let image = PixelImage {
            width: shot.width as i32,
            height: shot.height as i32,
            data: shot.rgba.as_ref().clone(),
        };
        let frame = RulerFrame {
            width: shot.width,
            height: shot.height,
            rgba: shot.rgba,
            scale_factor: shot.scale_factor,
        };
        self.with(|r| {
            *r = Some(Running {
                session: RulerSession::new(image),
                frame,
            });
        });
        true
    }

    /// Whether a session is open (its window is shown).
    pub fn active(&self) -> bool {
        self.with(|r| r.is_some())
    }

    /// The frozen picture.
    pub fn frame(&self) -> Option<RulerFrame> {
        self.with(|r| r.as_ref().map(|x| x.frame.clone()))
    }

    /// The current view.
    pub fn view(&self) -> Option<RulerView> {
        self.with(|r| r.as_ref().map(|x| x.session.view()))
    }

    /// Ends the session (its window closes).
    pub fn close(&self) {
        self.with(|r| *r = None);
    }

    /// Applies one input; `None` without a session.
    pub fn input(&self, input: RulerInput) -> Option<RulerReply> {
        let (view, removed, copied) = self.with(|r| {
            let s = &mut r.as_mut()?.session;
            let mut removed = false;
            let mut copied = None;
            // Each input maps to one session call
            match input {
                RulerInput::Move(x, y) => s.pointer_move(PixelPoint { x, y }),
                RulerInput::Down(x, y) => s.pointer_down(PixelPoint { x, y }),
                RulerInput::Up(x, y) => s.pointer_up(PixelPoint { x, y }),
                RulerInput::Middle(x, y) => s.middle_click(PixelPoint { x, y }),
                RulerInput::Remove(x, y) => removed = s.remove_at(PixelPoint { x, y }),
                RulerInput::Wheel(d, x, y) => s.wheel(d, PixelPoint { x, y }),
                RulerInput::Nudge(dx, dy) => s.nudge(dx, dy),
                RulerInput::Axis(a) => s.set_axis(a),
                RulerInput::ToggleAxis => s.toggle_axis(),
                RulerInput::Clear => s.clear(),
                RulerInput::Copy => copied = s.copy_text(),
            }
            Some((s.view(), removed, copied))
        })?;
        // A refused write still reports what was meant to be copied
        if let Some(text) = &copied {
            let _ = self.clipboard.write_text(text);
        }
        Some(RulerReply {
            view,
            removed,
            copied,
        })
    }
}
