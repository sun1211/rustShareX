//! The pin hub: every pinned picture, the start-up window and the options, shared by the kernel handlers and the
//! windows. Original: `PinToScreen*` forms; `$TS packages/core/src/services/pin-service.ts`.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_capture_math::pin::{
    PinPoint, PinRect, PinSettings, PinSize, PinState, initial_pin_state, pin_image_size,
    pin_initial_position, pin_keep_center_position, pin_settings_to_options, pin_window_size,
    resolve_pin_settings,
};
use sx_platform::clipboard::Clipboard;
use sx_platform::fs::FileSystem;

/// Why a pin was not made; each maps to the original's message (the ids are in `i18n/en.ftl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinMessage {
    /// The file or clipboard bytes are no picture.
    UnableToLoad,
    /// The clipboard holds no picture.
    NoClipboardImage,
    /// The file dialog was cancelled.
    NoImageSelected,
    /// The region pick was cancelled.
    NoRegion,
}

impl PinMessage {
    /// The Fluent id of the message.
    pub fn key(self) -> &'static str {
        // One id per message
        match self {
            Self::UnableToLoad => "pin-error-load",
            Self::NoClipboardImage => "pin-error-clipboard",
            Self::NoImageSelected => "pin-error-file",
            Self::NoRegion => "pin-error-region",
        }
    }
}

/// A decoded picture shared between the hub and the windows.
#[derive(Clone, Debug)]
pub struct PinPicture {
    width: u32,
    height: u32,
    rgba: Arc<Vec<u8>>,
}

impl PinPicture {
    /// A picture from RGBA bytes; `None` when the size is zero or the byte count does not match.
    pub fn new(width: u32, height: u32, rgba: Arc<Vec<u8>>) -> Option<Self> {
        // An empty or mismatched buffer is no picture
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        // A picture needs a non-empty size and exactly width*height*4 bytes
        if width == 0 || height == 0 || rgba.len() != expected {
            // Malformed pixels never become a pin
            return None;
        }
        Some(Self { width, height, rgba })
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The RGBA bytes.
    pub fn rgba(&self) -> &Arc<Vec<u8>> {
        &self.rgba
    }

    /// The size as the geometry type.
    pub fn size(&self) -> PinSize {
        PinSize {
            width: i64::from(self.width),
            height: i64::from(self.height),
        }
    }
}

/// One pinned picture.
#[derive(Clone, Debug)]
pub struct PinEntry {
    /// Hub-unique id.
    pub id: u64,
    /// The picture.
    pub picture: PinPicture,
    /// Scale, opacity and minimised flag.
    pub state: PinState,
    /// The options this pin was made with (later saves change it).
    pub settings: PinSettings,
    /// Requested top-left of the picture in physical pixels (a region pin).
    pub requested: Option<PinPoint>,
    /// Window bounds in points once placed.
    pub bounds: Option<PinRect>,
}

/// The start-up window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartupState {
    /// Shown.
    pub open: bool,
    /// Stepped aside while a region is picked.
    pub hidden: bool,
    /// The last failure.
    pub error: Option<PinMessage>,
    /// A file dialog is wanted (the `FromFile` job).
    pub pick_file: bool,
}

/// The bounds of `entry` for `state` with its settings: the window resizes around its centre when the options say so.
fn resized_bounds(entry: &PinEntry, state: &PinState) -> Option<PinRect> {
    let next = pin_window_size(state, entry.picture.size(), &entry.settings);
    // Only a placed window has bounds to change
    let b = entry.bounds?;
    // Keep the centre fixed when the options ask for it, else keep the corner
    let at = if entry.settings.keep_center_location {
        pin_keep_center_position(
            PinPoint { x: b.x, y: b.y },
            PinSize {
                width: b.width,
                height: b.height,
            },
            next,
        )
    } else {
        PinPoint { x: b.x, y: b.y }
    };
    Some(PinRect {
        x: at.x,
        y: at.y,
        width: next.width,
        height: next.height,
    })
}

/// Everything behind the lock.
struct Inner {
    stack: Vec<PinEntry>,
    next_id: u64,
    startup: StartupState,
    awaiting_region: bool,
    options_open: bool,
    settings: PinSettings,
    stored: sx_sharex_json::Value,
    generation: u64,
}

/// Callback that wakes the UI after a state change.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared pin state; cheap to clone.
#[derive(Clone)]
pub struct PinHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl Default for PinHub {
    fn default() -> Self {
        Self::new()
    }
}

/// Locks, ignoring poison (a panicking window must not freeze the rest).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// JS `Math.round` for the move helpers.
fn js_round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

impl PinHub {
    /// An empty hub with the default options.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                stack: Vec::new(),
                next_id: 1,
                startup: StartupState::default(),
                awaiting_region: false,
                options_open: false,
                settings: resolve_pin_settings(None),
                stored: sx_sharex_json::Value::Null,
                generation: 0,
            })),
            waker: Arc::default(),
        }
    }

    /// Sets the callback that wakes the UI after a change from another thread.
    pub fn set_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        *lock(&self.waker) = Some(waker);
    }

    /// Bumps the change counter and wakes the UI.
    fn changed(&self, inner: &mut Inner) {
        inner.generation += 1;
        // Clone out so the callback runs without our lock held
        let waker = lock(&self.waker).clone();
        // Wakes the UI (when it is attached) so it redraws the new state
        if let Some(wake) = waker {
            wake();
        }
    }

    /// How many changes happened (windows redraw on a change).
    pub fn generation(&self) -> u64 {
        lock(&self.inner).generation
    }

    /// The current options.
    pub fn options(&self) -> PinSettings {
        lock(&self.inner).settings
    }

    /// Replaces the options with the stored `PinToScreenOptions` object (from the settings file).
    pub fn set_options(&self, stored: &serde_json::Value) {
        let mut inner = lock(&self.inner);
        // A value that is not valid JSON text keeps the current options
        if let Ok(value) = sx_sharex_json::read_json(&stored.to_string()) {
            inner.settings = resolve_pin_settings(Some(&value));
            inner.stored = value;
        }
    }

    /// Saves options: the new pins use them and the pin that opened the dialog follows. Returns the object to persist.
    pub fn save_options(&self, settings: PinSettings, pin: Option<u64>) -> serde_json::Value {
        let mut inner = lock(&self.inner);
        inner.settings = settings;
        let value = pin_settings_to_options(&settings, &inner.stored);
        inner.stored = value.clone();
        // The pin that opened the dialog takes the new options too
        if let Some(entry) = pin.and_then(|id| inner.stack.iter_mut().find(|e| e.id == id)) {
            entry.settings = settings;
            // A new border or shadow size changes the window around the same picture
            entry.bounds = resized_bounds(entry, &entry.state);
        }
        self.changed(&mut inner);
        // The writer is infallible for plain trees; a failure leaves the settings untouched
        sx_sharex_json::write_json(&value, sx_sharex_json::WriteOptions::default())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(serde_json::Value::Null)
    }

    /// Pins a picture; the window is placed when its viewport first opens (`place`).
    pub fn pin_picture(&self, picture: PinPicture, requested: Option<PinPoint>) -> u64 {
        let mut inner = lock(&self.inner);
        let id = inner.next_id;
        inner.next_id += 1;
        let settings = inner.settings;
        inner.stack.push(PinEntry {
            id,
            picture,
            state: initial_pin_state(&settings),
            settings,
            requested,
            bounds: None,
        });
        // The start-up window has done its job
        inner.startup.open = false;
        inner.startup.hidden = false;
        self.changed(&mut inner);
        id
    }

    /// Decodes picture bytes and pins them.
    pub fn pin_encoded(&self, bytes: &[u8], requested: Option<PinPoint>) -> Result<u64, PinMessage> {
        // Empty or undecodable bytes are "Unable to load the image."
        let image = sx_codecs::decode_image(bytes, true).map_err(|_| PinMessage::UnableToLoad)?;
        let picture = PinPicture::new(image.width(), image.height(), Arc::new(image.data().to_vec()))
            .ok_or(PinMessage::UnableToLoad)?;
        Ok(self.pin_picture(picture, requested))
    }

    /// Pins a picture file; a failure is also shown in the start-up window.
    pub fn pin_file(&self, fs: &dyn FileSystem, path: &Path) -> Result<u64, PinMessage> {
        // A read failure and a decode failure read the same to the user
        let result = fs
            .read(path)
            .map_err(|_| PinMessage::UnableToLoad)
            .and_then(|bytes| self.pin_encoded(&bytes, None));
        self.report(result)
    }

    /// Pins the clipboard picture; a failure is also shown in the start-up window.
    pub fn pin_clipboard(&self, clipboard: &dyn Clipboard) -> Result<u64, PinMessage> {
        let result = match clipboard.read_image() {
            Ok(Some(image)) => self.pin_encoded(&image.bytes, None),
            Ok(None) | Err(_) => Err(PinMessage::NoClipboardImage),
        };
        self.report(result)
    }

    /// Keeps a failure in the start-up window while it is open.
    fn report(&self, result: Result<u64, PinMessage>) -> Result<u64, PinMessage> {
        // Only a failure with the window open needs showing
        if let Err(message) = result {
            self.set_startup_error(message);
        }
        result
    }

    /// Pins a picked region over where it was captured (physical pixels); `None` when no pick was waiting.
    pub fn pin_region(&self, x: f64, y: f64, picture: PinPicture) -> Option<u64> {
        {
            let mut inner = lock(&self.inner);
            // A region that nobody asked for belongs to another feature
            if !inner.awaiting_region {
                return None;
            }
            inner.awaiting_region = false;
        }
        let at = PinPoint {
            x: js_round(x),
            y: js_round(y),
        };
        Some(self.pin_picture(picture, Some(at)))
    }

    /// The pins, oldest first.
    pub fn entries(&self) -> Vec<PinEntry> {
        lock(&self.inner).stack.clone()
    }

    /// One pin.
    pub fn entry(&self, id: u64) -> Option<PinEntry> {
        lock(&self.inner).stack.iter().find(|e| e.id == id).cloned()
    }

    /// The window bounds of a pin once placed.
    pub fn bounds(&self, id: u64) -> Option<PinRect> {
        self.entry(id).and_then(|e| e.bounds)
    }

    /// How many pins exist.
    pub fn count(&self) -> usize {
        lock(&self.inner).stack.len()
    }

    /// Places a pin on `work_area` (points); `scale` converts a requested physical location to points.
    pub fn place(&self, id: u64, work_area: PinRect, scale: f64) {
        let mut inner = lock(&self.inner);
        // An unknown (already closed) pin has nothing to place
        let Some(entry) = inner.stack.iter_mut().find(|e| e.id == id) else {
            // Nothing to do for a closed pin
            return;
        };
        let size = pin_window_size(&entry.state, entry.picture.size(), &entry.settings);
        // The requested physical point becomes points
        let requested = entry.requested.map(|p| PinPoint {
            x: js_round(p.x as f64 / scale),
            y: js_round(p.y as f64 / scale),
        });
        let at = pin_initial_position(requested, &entry.settings, work_area, size);
        entry.bounds = Some(PinRect {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
        });
        self.changed(&mut inner);
    }

    /// Applies a new state; the window resizes around its centre when the options say so.
    pub fn update(&self, id: u64, state: PinState) {
        let mut inner = lock(&self.inner);
        // An unknown (already closed) pin has nothing to update
        let Some(entry) = inner.stack.iter_mut().find(|e| e.id == id) else {
            // Nothing to do for a closed pin
            return;
        };
        entry.bounds = resized_bounds(entry, &state);
        entry.state = state;
        self.changed(&mut inner);
    }

    /// The picture's drawn size for the current state.
    pub fn image_size(entry: &PinEntry) -> PinSize {
        pin_image_size(&entry.state, entry.picture.size(), &entry.settings)
    }

    /// Moves a pin by whole points.
    pub fn move_by(&self, id: u64, dx: i64, dy: i64) {
        // Moves the pin by a relative step and notifies the UI
        let mut inner = lock(&self.inner);
        // Only a pin that is placed has bounds to shift
        if let Some(b) = inner
            .stack
            .iter_mut()
            .find(|e| e.id == id)
            .and_then(|e| e.bounds.as_mut())
        {
            b.x += dx;
            b.y += dy;
        }
        self.changed(&mut inner);
    }

    /// Moves a pin to a point (rounded like the original).
    pub fn move_to(&self, id: u64, x: f64, y: f64) {
        // Moves the pin to an absolute position and notifies the UI
        let mut inner = lock(&self.inner);
        // Only a pin that is placed has bounds to set
        if let Some(b) = inner
            .stack
            .iter_mut()
            .find(|e| e.id == id)
            .and_then(|e| e.bounds.as_mut())
        {
            b.x = js_round(x);
            b.y = js_round(y);
        }
        self.changed(&mut inner);
    }

    /// The pin's picture as PNG bytes (for the clipboard).
    pub fn copy_png(&self, id: u64) -> Option<Vec<u8>> {
        let picture = self.entry(id)?.picture;
        let image =
            sx_raster::RgbaImage::new(picture.width(), picture.height(), picture.rgba().as_ref().clone())
                .ok()?;
        sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
            .ok()?
            .bytes
    }

    /// Closes one pin.
    pub fn close(&self, id: u64) {
        let mut inner = lock(&self.inner);
        inner.stack.retain(|e| e.id != id);
        self.changed(&mut inner);
    }

    /// Closes every pin.
    pub fn close_all(&self) {
        let mut inner = lock(&self.inner);
        inner.stack.clear();
        self.changed(&mut inner);
    }

    /// The start-up window state.
    pub fn startup(&self) -> StartupState {
        lock(&self.inner).startup
    }

    /// Shows the start-up window (the `PinToScreen` job without a file).
    pub fn open_startup(&self) {
        let mut inner = lock(&self.inner);
        inner.startup = StartupState {
            open: true,
            ..StartupState::default()
        };
        self.changed(&mut inner);
    }

    /// Hides the start-up window for good.
    pub fn close_startup(&self) {
        let mut inner = lock(&self.inner);
        inner.startup = StartupState::default();
        inner.awaiting_region = false;
        self.changed(&mut inner);
    }

    /// Shows a failure in the start-up window (and back from a region pick).
    pub fn set_startup_error(&self, message: PinMessage) {
        let mut inner = lock(&self.inner);
        // The window shows only while open; a headless job failure has no window to tell
        if inner.startup.open {
            inner.startup.error = Some(message);
            inner.startup.hidden = false;
        }
        self.changed(&mut inner);
    }

    /// A file dialog is wanted: the start-up window opens and asks for it.
    pub fn request_file_pick(&self) {
        let mut inner = lock(&self.inner);
        inner.startup = StartupState {
            open: true,
            pick_file: true,
            ..StartupState::default()
        };
        self.changed(&mut inner);
    }

    /// Takes the file-dialog request once.
    pub fn take_file_pick(&self) -> bool {
        let mut inner = lock(&self.inner);
        std::mem::take(&mut inner.startup.pick_file)
    }

    /// A region pick starts: the start-up window steps aside.
    pub fn begin_region_pick(&self) {
        let mut inner = lock(&self.inner);
        inner.awaiting_region = true;
        inner.startup.hidden = true;
        self.changed(&mut inner);
    }

    /// The region pick ended without a picture: the window returns with the message.
    pub fn region_pick_cancelled(&self) {
        let mut inner = lock(&self.inner);
        inner.awaiting_region = false;
        inner.startup.hidden = false;
        // The cancel is only reported to an open window
        if inner.startup.open {
            inner.startup.error = Some(PinMessage::NoRegion);
        }
        self.changed(&mut inner);
    }

    /// Whether a region pick is waiting.
    pub fn is_awaiting_region(&self) -> bool {
        lock(&self.inner).awaiting_region
    }

    /// Whether the options window is open.
    pub fn options_open(&self) -> bool {
        lock(&self.inner).options_open
    }

    /// Opens or closes the options window.
    pub fn set_options_open(&self, open: bool) {
        let mut inner = lock(&self.inner);
        inner.options_open = open;
        self.changed(&mut inner);
    }
}
