//! Main window behaviour that is not drawing: the title, what closing does, and the remembered bounds.
//!
//! Original: `MainWindow` title and progress, closing to the tray, remembered bounds.
//! Ported from: `$TS features/app-menu/main-window.ts`.

/// The window title: `ShareX - 42.0%` while uploads run, plain `ShareX` otherwise.
pub fn main_window_title(progress: Option<f64>) -> String {
    // No running task with a known progress: the plain title
    let Some(progress) = progress else {
        // Nothing to show
        return "ShareX".to_owned();
    };
    // JS `toFixed(1)` rounds an exact tie up, while Rust's `{:.1}` rounds it to even
    let tenths = (progress * 10.0).round() / 10.0;
    format!("ShareX - {tenths:.1}%")
}

/// What the close button needs to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloseSettings {
    /// The tray icon is shown; closing the window then hides it instead of quitting.
    pub show_tray: bool,
    /// The hint "ShareX is minimized to the system tray." has not been shown yet.
    pub first_time_minimize_to_tray: bool,
    /// The app is exiting (menu Exit, quit): the window must really close.
    pub exiting: bool,
    /// The desktop can show a tray icon; false on Linux without a StatusNotifier host.
    pub tray_available: bool,
}

/// What the close button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// Hide the window to the tray.
    Hide,
    /// Minimize it, because no tray icon could bring it back.
    Minimize,
    /// Close for real.
    Close,
}

/// The decision of the close button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClosePlan {
    /// Hide, minimize or close.
    pub action: CloseAction,
    /// Show the one-time hint toast.
    pub show_tray_hint: bool,
    /// Persist `FirstTimeMinimizeToTray = false`.
    pub clear_first_time_flag: bool,
}

/// Decides what the close button does (close hides to the tray; the first time a toast explains it).
pub fn plan_main_window_close(settings: &CloseSettings) -> ClosePlan {
    // Exiting, or no tray icon setting: close for real
    if settings.exiting || !settings.show_tray {
        // No hint and nothing to persist
        return ClosePlan {
            action: CloseAction::Close,
            show_tray_hint: false,
            clear_first_time_flag: false,
        };
    }
    // A tray host that is missing would strand a hidden window, so it only minimizes
    let action = if settings.tray_available {
        CloseAction::Hide
    } else {
        CloseAction::Minimize
    };
    ClosePlan {
        action,
        show_tray_hint: settings.first_time_minimize_to_tray,
        clear_first_time_flag: settings.first_time_minimize_to_tray,
    }
}

/// A window rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// The stored window geometry and the switches that say what to use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedBounds {
    /// Restore the remembered position.
    pub remember_position: bool,
    /// The remembered `(x, y)`, if the setting held a valid pair.
    pub position: Option<(f64, f64)>,
    /// Restore the remembered size.
    pub remember_size: bool,
    /// The remembered `(width, height)`, if the setting held a valid pair.
    pub size: Option<(f64, f64)>,
}

/// The rectangle to restore; position is absent when the OS should place the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainBounds {
    /// Left, when remembered.
    pub x: Option<f64>,
    /// Top, when remembered.
    pub y: Option<f64>,
    /// Width, at least 760.
    pub width: f64,
    /// Height, at least 200.
    pub height: f64,
}

/// A pair only counts when both numbers are finite.
fn finite_pair(pair: Option<(f64, f64)>) -> Option<(f64, f64)> {
    // Hand-edited settings can hold NaN or infinity
    pair.filter(|(a, b)| a.is_finite() && b.is_finite())
}

/// The window rectangle to restore: remembered position and/or size over the defaults (900 x 720, minimum width 760).
pub fn restored_main_bounds(saved: &SavedBounds) -> MainBounds {
    // A switch that is off ignores the stored value
    let position = if saved.remember_position {
        finite_pair(saved.position)
    } else {
        None
    };
    // The size is restored only when remembering it is on
    let size = if saved.remember_size {
        finite_pair(saved.size)
    } else {
        None
    };
    MainBounds {
        x: position.map(|(x, _)| x),
        y: position.map(|(_, y)| y),
        // A remembered size can never be smaller than the minimum
        width: size.map_or(900.0, |(width, _)| width.round().max(760.0)),
        height: size.map_or(720.0, |(_, height)| height.round().max(200.0)),
    }
}

/// What to store when the window moves or resizes: only the parts the user asked to remember.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RememberedBounds {
    /// `MainFormPosition`.
    pub position: Option<(f64, f64)>,
    /// `MainFormSize`.
    pub size: Option<(f64, f64)>,
}

/// The parts of the bounds to store.
pub fn bounds_to_remember(bounds: &Bounds, remember_position: bool, remember_size: bool) -> RememberedBounds {
    RememberedBounds {
        position: remember_position.then_some((bounds.x, bounds.y)),
        size: remember_size.then_some((bounds.width, bounds.height)),
    }
}
