//! The adapters over the platform traits: the frozen screen, the picker's clipboard and notice, and the mouse for the
//! highlighter. The desktop and the catalog both build the host from these.
//!
//! Original: `ScreenColorPickerForm`'s screenshot, `MouseHighlighter`'s global hook. Ported from `$TS`
//! `apps/desktop/src/main/{screen-color-picker-host,mouse-highlighter-host}.ts`.

use crate::highlighter::MouseSample;
use crate::polling::HighlighterBackend;
use crate::screen_picker::{FrozenShot, PickerEnv, ScreenFreezer, ScreenPickerOptions};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::cancel::CancelToken;
use sx_platform::capture::{CursorSource, DisplayCaptureRequest, ScreenCapturer};
use sx_platform::clipboard::Clipboard;
use sx_platform::displays::Displays;
use sx_platform::input::{InputHooks, MouseEvent};
use sx_tools_data::mouse_highlighter::HighlighterOptions;

/// Captures every display through the platform capturer, the one under the cursor first.
pub struct PlatformFreezer {
    capturer: Arc<dyn ScreenCapturer>,
    cursor: Arc<dyn CursorSource>,
}

impl PlatformFreezer {
    /// A freezer over the capturer and the cursor reader.
    pub fn new(capturer: Arc<dyn ScreenCapturer>, cursor: Arc<dyn CursorSource>) -> Self {
        Self { capturer, cursor }
    }
}

impl ScreenFreezer for PlatformFreezer {
    fn capture(&self) -> Vec<FrozenShot> {
        // A refused capture (no permission) leaves the tool with nothing to pick from
        let Ok(frames) = self
            .capturer
            .capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default())
        else {
            // No frames at all: the tool opens with nothing to pick from
            return Vec::new();
        };
        let at = self.cursor.snapshot().ok().flatten().map(|c| c.position);
        let mut shots: Vec<(bool, FrozenShot)> = frames
            .into_iter()
            .map(|f| {
                // The frame that holds the pointer comes first
                let under = at.is_some_and(|p| {
                    p.x >= f.bounds.x
                        && p.x < f.bounds.x + f.bounds.width
                        && p.y >= f.bounds.y
                        && p.y < f.bounds.y + f.bounds.height
                });
                let shot = FrozenShot {
                    width: f.image.width,
                    height: f.image.height,
                    rgba: Arc::new(f.image.data.to_vec()),
                    scale_factor: f.scale_factor,
                    display: String::new(),
                    origin: (f.bounds.x.round() as i32, f.bounds.y.round() as i32),
                };
                (under, shot)
            })
            .collect();
        // `false` sorts before `true`, so reverse the key; the sort is stable
        shots.sort_by_key(|(under, _)| !*under);
        shots.into_iter().map(|(_, shot)| shot).collect()
    }
}

/// Where an adapter reads its options: asked every time, so a later change of the settings is seen.
pub type OptionsSource<T> = Arc<dyn Fn() -> T + Send + Sync>;

/// The picker's clipboard and notice over the platform clipboard; the options are the original's defaults unless a source
/// is given.
pub struct PlatformPickerEnv {
    clipboard: Arc<dyn Clipboard>,
    notice: Box<dyn Fn(&str) + Send + Sync>,
    options: Option<OptionsSource<ScreenPickerOptions>>,
}

impl PlatformPickerEnv {
    /// An environment that copies to `clipboard` and tells `notice`.
    pub fn new(clipboard: Arc<dyn Clipboard>, notice: Box<dyn Fn(&str) + Send + Sync>) -> Self {
        Self {
            clipboard,
            notice,
            options: None,
        }
    }

    /// The same environment reading its options from `source` (the app's settings).
    #[must_use]
    pub fn with_options(mut self, source: OptionsSource<ScreenPickerOptions>) -> Self {
        self.options = Some(source);
        self
    }
}

impl PickerEnv for PlatformPickerEnv {
    fn options(&self) -> ScreenPickerOptions {
        // The settings' options when a source is given, otherwise the original's defaults
        self.options
            .as_ref()
            .map_or_else(ScreenPickerOptions::default, |source| source())
    }

    fn copy_text(&self, text: &str) {
        // A clipboard that refuses is told to nobody: the notice below still says what was meant
        let _ = self.clipboard.write_text(text);
    }

    fn notify(&self, text: &str) {
        (self.notice)(text);
    }
}

/// The mouse from the platform hook; positions are kept in points of the primary display.
pub struct PlatformMouse {
    hooks: Arc<dyn InputHooks>,
    displays: Arc<dyn Displays>,
    latest: Arc<Mutex<MouseSample>>,
    options: Option<OptionsSource<HighlighterOptions>>,
}

impl PlatformMouse {
    /// A mouse over the hook and the display list.
    pub fn new(hooks: Arc<dyn InputHooks>, displays: Arc<dyn Displays>) -> Self {
        Self {
            hooks,
            displays,
            latest: Arc::new(Mutex::new(MouseSample {
                x: 0.0,
                y: 0.0,
                buttons: [false; 3],
            })),
            options: None,
        }
    }

    /// The same mouse reading its options from `source` (the app's settings).
    #[must_use]
    pub fn with_options(mut self, source: OptionsSource<HighlighterOptions>) -> Self {
        self.options = Some(source);
        self
    }

    /// The primary display's bounds in physical pixels and its scale.
    fn primary(&self) -> Option<(f64, f64, f64, f64, f64)> {
        let list = self.displays.list().ok()?;
        let d = list.iter().find(|d| d.is_primary).or_else(|| list.first())?;
        Some((
            d.bounds.x,
            d.bounds.y,
            d.bounds.width,
            d.bounds.height,
            d.scale_factor.max(1.0),
        ))
    }
}

impl HighlighterBackend for PlatformMouse {
    fn options(&self) -> HighlighterOptions {
        // The settings' options when a source is given, otherwise the original's defaults
        self.options
            .as_ref()
            .map_or_else(HighlighterOptions::default, |source| source())
    }

    fn read_mouse(&self) -> Option<MouseSample> {
        Some(*self.latest.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn has_buttons(&self) -> bool {
        true
    }

    fn area(&self) -> (f32, f32, f32, f32) {
        // Without a display list the overlay covers a default screen
        let Some((x, y, w, h, scale)) = self.primary() else {
            return (0.0, 0.0, 1280.0, 800.0);
        };
        (
            (x / scale) as f32,
            (y / scale) as f32,
            (w / scale) as f32,
            (h / scale) as f32,
        )
    }

    fn check(&self) -> Result<(), String> {
        let latest = Arc::clone(&self.latest);
        let scale = self.primary().map_or(1.0, |p| p.4);
        // Each event updates the shared sample; positions convert from pixels to points
        let sink = Box::new(move |event: MouseEvent| {
            let mut sample = latest.lock().unwrap_or_else(PoisonError::into_inner);
            // Moves update the position, buttons update the pressed set
            match event {
                MouseEvent::Move(p) => {
                    sample.x = p.x / scale;
                    sample.y = p.y / scale;
                }
                MouseEvent::Down(b, p) => {
                    sample.x = p.x / scale;
                    sample.y = p.y / scale;
                    // Buttons are 1 left, 2 right, 3 middle
                    if let Some(slot) = usize::from(b).checked_sub(1).filter(|s| *s < 3) {
                        sample.buttons[slot] = true;
                    }
                }
                MouseEvent::Up(b, p) => {
                    sample.x = p.x / scale;
                    sample.y = p.y / scale;
                    // Buttons are 1 left, 2 right, 3 middle
                    if let Some(slot) = usize::from(b).checked_sub(1).filter(|s| *s < 3) {
                        sample.buttons[slot] = false;
                    }
                }
            }
        });
        self.hooks.start(sink).map_err(|e| e.to_string())
    }
}

/// The options the picker and the highlighter read; a missing source means the original's defaults.
#[derive(Default)]
pub struct ScreenOptions {
    /// The screen colour picker's options.
    pub picker: Option<OptionsSource<ScreenPickerOptions>>,
    /// The mouse highlighter's options.
    pub highlighter: Option<OptionsSource<HighlighterOptions>>,
}

/// The host over the real platform with the original's default options; see [`platform_host_with`].
pub fn platform_host(
    platform: &sx_platform::bundle::Platform,
    notice: Box<dyn Fn(&str) + Send + Sync>,
) -> crate::host::ScreenToolsHost {
    platform_host_with(platform, notice, ScreenOptions::default())
}

/// The host over the real platform: frozen screen, clipboard, global mouse; the colour window keeps its settings in
/// memory until the settings store is reachable from here (listed in the R9-03 handoff). The picker and the highlighter
/// read their options from `options`.
pub fn platform_host_with(
    platform: &sx_platform::bundle::Platform,
    notice: Box<dyn Fn(&str) + Send + Sync>,
    options: ScreenOptions,
) -> crate::host::ScreenToolsHost {
    let freezer = Arc::new(PlatformFreezer::new(
        Arc::clone(&platform.capturer),
        Arc::clone(&platform.cursor),
    ));
    let mut env = PlatformPickerEnv::new(Arc::clone(&platform.clipboard), notice);
    // The settings' picker options, when the app gives them
    if let Some(source) = options.picker {
        env = env.with_options(source);
    }
    let env = Arc::new(env);
    let picker = crate::screen_picker::ScreenColorPickerService::new(freezer, env);
    let host = crate::host::ScreenToolsHost::new(
        Arc::new(crate::color::service::MemoryColorSettings::default()),
        Arc::clone(&platform.clipboard),
        picker,
    );
    let mut mouse = PlatformMouse::new(Arc::clone(&platform.hooks), Arc::clone(&platform.displays));
    // The settings' highlighter options, when the app gives them
    if let Some(source) = options.highlighter {
        mouse = mouse.with_options(source);
    }
    let mouse = Arc::new(mouse);
    // The highlighter's frames go to this host's hub
    let highlighter = crate::polling::polling_highlighter(mouse, host.hub().clone());
    host.with_highlighter(highlighter)
}
