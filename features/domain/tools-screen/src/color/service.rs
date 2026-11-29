//! The colour picker window's backing. Original: `ColorPickerWindow`; flow 15 §3; ported from
//! `$TS packages/core/src/services/color-picker-service.ts`. It keeps the recent colours and the palette choice, makes
//! the copy texts, reads the clipboard colour, runs the eyedropper and, in dialog mode, hands the accepted colour back.

use std::sync::{Arc, Mutex};
use sx_color::{
    ColorFormat, Rgba, STANDARD_COLORS, add_recent_color, brightness100, color_model_from_rgba,
    color_to_decimal, color_to_hex, describe_color_model, hue360, parse_color, recent_color_to_text,
    saturation100,
};
use sx_platform::clipboard::Clipboard;

/// The saved colour picker settings (`ApplicationConfig.RecentColors`, `ColorPickerOptions.RecentColorsSelected`).
pub trait ColorSettings: Send + Sync {
    /// The saved recent colours as text, newest first.
    fn recent(&self) -> Vec<String>;
    /// Saves the recent colours.
    fn set_recent(&self, colors: Vec<String>);
    /// Whether the recent palette (not the standard one) is shown.
    fn recent_selected(&self) -> bool;
    /// Saves the palette choice.
    fn set_recent_selected(&self, value: bool);
}

/// Settings held in memory only.
pub struct MemoryColorSettings {
    inner: Mutex<(Vec<String>, bool)>,
}

impl Default for MemoryColorSettings {
    fn default() -> Self {
        Self {
            inner: Mutex::new((Vec::new(), true)),
        }
    }
}

impl MemoryColorSettings {
    /// Runs `f` over the stored pair; a poisoned lock still holds usable data.
    fn with<R>(&self, f: impl FnOnce(&mut (Vec<String>, bool)) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut guard)
    }
}

impl ColorSettings for MemoryColorSettings {
    fn recent(&self) -> Vec<String> {
        self.with(|s| s.0.clone())
    }

    fn set_recent(&self, colors: Vec<String>) {
        self.with(|s| s.0 = colors);
    }

    fn recent_selected(&self) -> bool {
        self.with(|s| s.1)
    }

    fn set_recent_selected(&self, value: bool) {
        self.with(|s| s.1 = value);
    }
}

/// Which text form the Copy menu puts on the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorCopyKind {
    /// Every form, one per line.
    All,
    /// `r, g, b`.
    Rgb,
    /// `#RRGGBB`.
    Hex,
    /// Hue, saturation, brightness.
    Hsb,
    /// Cyan, magenta, yellow, key.
    Cmyk,
    /// The decimal value.
    Decimal,
}

impl ColorCopyKind {
    /// The kinds in menu order.
    pub const ALL: [ColorCopyKind; 6] = [
        ColorCopyKind::All,
        ColorCopyKind::Rgb,
        ColorCopyKind::Hex,
        ColorCopyKind::Hsb,
        ColorCopyKind::Cmyk,
        ColorCopyKind::Decimal,
    ];

    /// The id the menu items and commands use.
    pub fn id(self) -> &'static str {
        // One id per kind
        match self {
            ColorCopyKind::All => "all",
            ColorCopyKind::Rgb => "rgb",
            ColorCopyKind::Hex => "hex",
            ColorCopyKind::Hsb => "hsb",
            ColorCopyKind::Cmyk => "cmyk",
            ColorCopyKind::Decimal => "decimal",
        }
    }
}

/// What the window needs to draw its palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorPickerState {
    /// The recent colours, newest first.
    pub recent: Vec<Rgba>,
    /// The standard palette.
    pub standard: Vec<Rgba>,
    /// Whether the recent palette is the one shown.
    pub recent_selected: bool,
}

/// `(Math.round(n * 10) / 10).toFixed(1)`: one decimal, halves up.
fn one_decimal(n: f64) -> String {
    format!("{:.1}", (n * 10.0 + 0.5).floor() / 10.0)
}

/// The text of each Copy item. Original: `OnCopy*Click`.
pub fn color_copy_text(kind: ColorCopyKind, color: Rgba) -> String {
    let model = color_model_from_rgba(color);
    // Each menu item copies one form
    match kind {
        ColorCopyKind::All => describe_color_model(&model),
        ColorCopyKind::Rgb => format!("{}, {}, {}", color.r, color.g, color.b),
        ColorCopyKind::Hex => format!("#{}", color_to_hex(&color, ColorFormat::Rgb)),
        ColorCopyKind::Decimal => color_to_decimal(&color, ColorFormat::Rgb).to_string(),
        ColorCopyKind::Hsb => format!(
            "{}°, {}%, {}%",
            one_decimal(hue360(&model.hsb)),
            one_decimal(saturation100(&model.hsb)),
            one_decimal(brightness100(&model.hsb))
        ),
        ColorCopyKind::Cmyk => format!(
            "{}%, {}%, {}%, {}%",
            one_decimal(model.cmyk.cyan * 100.0),
            one_decimal(model.cmyk.magenta * 100.0),
            one_decimal(model.cmyk.yellow * 100.0),
            one_decimal(model.cmyk.key * 100.0)
        ),
    }
}

/// How far an eyedropper pick has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EyedropperPoll {
    /// The user has not clicked or cancelled yet.
    Pending,
    /// The clicked colour.
    Picked(Rgba),
    /// Esc, a right click or a closed window.
    Cancelled,
}

/// The eyedropper: freezes the screen and lets the user click a colour (the screen colour picker in "return" mode).
pub trait ScreenEyedropper: Send + Sync {
    /// Starts a pick; false when the screen could not be frozen.
    fn begin(&self) -> bool;
    /// Where the current pick stands.
    fn poll(&self) -> EyedropperPoll;
}

/// The colour picker service.
#[derive(Clone)]
pub struct ColorPickerService {
    settings: Arc<dyn ColorSettings>,
    clipboard: Arc<dyn Clipboard>,
    eyedropper: Arc<dyn ScreenEyedropper>,
}

impl ColorPickerService {
    /// A service over its three outside parts.
    pub fn new(
        settings: Arc<dyn ColorSettings>,
        clipboard: Arc<dyn Clipboard>,
        eyedropper: Arc<dyn ScreenEyedropper>,
    ) -> Self {
        Self {
            settings,
            clipboard,
            eyedropper,
        }
    }

    /// The recent colours read from the saved text; unreadable entries are skipped.
    fn recent_colors(&self) -> Vec<Rgba> {
        let stored: Vec<sx_sharex_json::Value> = self.settings.recent().into_iter().map(Into::into).collect();
        sx_color::recent_colors_from_settings(&stored)
    }

    /// The palette state.
    pub fn state(&self) -> ColorPickerState {
        ColorPickerState {
            recent: self.recent_colors(),
            standard: STANDARD_COLORS.to_vec(),
            recent_selected: self.settings.recent_selected(),
        }
    }

    /// Saves the palette choice.
    pub fn set_recent_selected(&self, value: bool) {
        self.settings.set_recent_selected(value);
    }

    /// The colour joins the front of the recent colours.
    pub fn add_recent(&self, color: Rgba) -> ColorPickerState {
        let next = add_recent_color(&self.recent_colors(), color);
        self.settings
            .set_recent(next.iter().map(recent_color_to_text).collect());
        self.state()
    }

    /// The colour in the clipboard text; `None` when there is none or the clipboard cannot be read.
    pub fn clipboard_color(&self) -> Option<Rgba> {
        // A clipboard that cannot be read has no colour
        let text = self.clipboard.read_text().ok().flatten()?;
        parse_color(&text)
    }

    /// Copies one text form of the colour; the colour joins the recent colours.
    pub fn copy(&self, kind: ColorCopyKind, color: Rgba) -> ColorPickerState {
        // A refused write still records the colour as used
        let _ = self.clipboard.write_text(&color_copy_text(kind, color));
        self.add_recent(color)
    }

    /// Starts the eyedropper; false when nothing could be frozen.
    pub fn begin_pick(&self) -> bool {
        self.eyedropper.begin()
    }

    /// The finished pick, `None` while it is still running. A picked colour joins the recent colours; a cancelled pick
    /// changes nothing.
    pub fn poll_pick(&self) -> Option<(Option<Rgba>, ColorPickerState)> {
        // A running pick has no answer yet; the two endings differ only in the recent colours
        match self.eyedropper.poll() {
            EyedropperPoll::Pending => None,
            EyedropperPoll::Cancelled => Some((None, self.state())),
            EyedropperPoll::Picked(color) => Some((Some(color), self.add_recent(color))),
        }
    }
}
