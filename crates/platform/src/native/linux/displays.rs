//! `Displays` on X11: the RandR monitors, the work area of the window manager and the scale the UI toolkit uses (R5-02).
//!
//! Original: `Screen.AllScreens` / `SystemEvents.DisplaySettingsChanged`.

use super::LinuxPlatform;
use super::wayland;
use super::x11::{X11, lost, refused};
use crate::displays::{DisplayInfo, Displays, DisplaysSink};
use crate::error::{PlatformError, PlatformResult};
use std::sync::{Arc, Mutex, PoisonError};
use sx_geometry::{Physical, Rect};
use x11rb::connection::Connection;
use x11rb::protocol::randr::{ConnectionExt as _, NotifyMask};
use x11rb::protocol::xproto::ConnectionExt as _;

/// The pixels per inch that mean "one device pixel per UI point".
const BASE_DPI: f64 = 96.0;

/// Where layout changes go; `None` until the first sink, which also starts the thread that listens.
static SINK: Mutex<Option<Arc<DisplaysSink>>> = Mutex::new(None);

/// The scale of a monitor from its size in pixels and millimetres, in steps of a twelfth.
///
/// The same formula as `winit` (`calc_dpi_factor`): the windows are laid out with that scale, so this one must agree with it.
fn scale_of_size(pixels: (u16, u16), millimetres: (u32, u32)) -> f64 {
    // A monitor that does not know its size (virtual machines, projectors) is not scaled
    if millimetres.0 == 0 || millimetres.1 == 0 {
        return 1.0;
    }
    let area = f64::from(pixels.0) * f64::from(pixels.1);
    let per_mm = (area / (f64::from(millimetres.0) * f64::from(millimetres.1))).sqrt();
    let scale = ((per_mm * (12.0 * 25.4 / BASE_DPI)).round() / 12.0).max(1.0);
    // A factor above 20 is a wrong size report, not a real screen
    if scale > 20.0 { 1.0 } else { scale }
}

/// The scale the user chose for the whole desktop (`Xft.dpi`), when there is one.
fn desktop_scale(x: &X11) -> Option<f64> {
    let resources = x11rb::resource_manager::new_from_default(&x.conn).ok()?;
    let dpi: f64 = resources.get_value("Xft.dpi", "").ok().flatten()?;
    // Values below 96 make text smaller, never a window
    (dpi > 0.0).then(|| (dpi / BASE_DPI).max(1.0))
}

/// The part of `bounds` that the window manager leaves to windows; all of it when it says nothing usable.
fn work_area(x: &X11, bounds: Rect<Physical>) -> PlatformResult<Rect<Physical>> {
    let desktop = x
        .values(x.root, x.atoms._NET_CURRENT_DESKTOP)?
        .first()
        .copied()
        .unwrap_or(0) as usize;
    let areas = x.values(x.root, x.atoms._NET_WORKAREA)?;
    // Four numbers per desktop: x, y, width, height
    let Some([left, top, width, height]) = areas.as_chunks::<4>().0.get(desktop) else {
        return Ok(bounds);
    };
    let area = Rect::new(
        f64::from(*left),
        f64::from(*top),
        f64::from(*width),
        f64::from(*height),
    );
    let inside = area.intersect(&bounds);
    // An area that misses this monitor says nothing about it
    if inside.width > 0.0 && inside.height > 0.0 {
        Ok(inside)
    } else {
        Ok(bounds)
    }
}

/// The monitors now, in the order of the server.
pub(super) fn monitors(x: &X11) -> PlatformResult<Vec<DisplayInfo>> {
    let reply = x
        .conn
        .randr_get_monitors(x.root, true)
        .map_err(lost)?
        .reply()
        .map_err(refused)?;
    let chosen = desktop_scale(x);
    let has_primary = reply.monitors.iter().any(|m| m.primary);
    let mut out = Vec::new();
    // One entry per active monitor
    for (index, m) in reply.monitors.iter().enumerate() {
        let name = x
            .conn
            .get_atom_name(m.name)
            .map_err(lost)?
            .reply()
            .map_err(refused)?
            .name;
        let name = String::from_utf8_lossy(&name).into_owned();
        let bounds = Rect::new(
            f64::from(m.x),
            f64::from(m.y),
            f64::from(m.width),
            f64::from(m.height),
        );
        out.push(DisplayInfo {
            // The output name ("HDMI-1") is unique on a server and stays the same between two listings
            id: name.clone(),
            name,
            bounds,
            work_area: work_area(x, bounds)?,
            scale_factor: chosen.unwrap_or_else(|| {
                scale_of_size(
                    (m.width, m.height),
                    (m.width_in_millimeters, m.height_in_millimeters),
                )
            }),
            // Without a primary monitor in the settings the first one counts
            is_primary: if has_primary { m.primary } else { index == 0 },
        });
    }
    // The server always has a screen; no monitor means RandR knows nothing about it
    if out.is_empty() {
        return Err(PlatformError::NotFound("no display".into()));
    }
    Ok(out)
}

/// Listens on a connection of its own until the server goes away, and tells the sink of the moment about each change.
fn listen(x: &X11) {
    // Blocks while nothing changes; an error is the end of the connection
    while x.conn.wait_for_event().is_ok() {
        // One change arrives as several events (screen, each output): what is queued already belongs to it
        while let Ok(Some(_)) = x.conn.poll_for_event() {}
        notify();
    }
}

/// Tells the sink of the moment that the layout changed.
fn notify() {
    let sink = SINK.lock().unwrap_or_else(PoisonError::into_inner).clone();
    // Called without the lock so the sink may set another one
    if let Some(sink) = sink {
        (*sink)();
    }
}

/// Starts the thread that listens to the X server.
fn watch_x11() -> PlatformResult<()> {
    let x = X11::connect()?;
    x.conn
        .randr_select_input(x.root, NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE)
        .map_err(lost)?
        .check()
        .map_err(refused)?;
    std::thread::Builder::new()
        .name("sx-displays".into())
        .spawn(move || listen(&x))
        .map(|_| ())
        .map_err(|e| PlatformError::Io(format!("display listener: {e}")))
}

impl Displays for LinuxPlatform {
    fn list(&self) -> PlatformResult<Vec<DisplayInfo>> {
        // A Wayland session tells its outputs itself
        if wayland::is_session() {
            return wayland::displays();
        }
        monitors(&*X11::shared()?)
    }

    fn set_change_sink(&self, sink: DisplaysSink) -> PlatformResult<()> {
        let mut slot = SINK.lock().unwrap_or_else(PoisonError::into_inner);
        // The first sink starts the listener; later ones only replace the slot
        if slot.is_none() {
            // Each kind of session has its own listener
            if wayland::is_session() {
                wayland::watch(notify)?;
            } else {
                watch_x11()?;
            }
        }
        *slot = Some(Arc::new(sink));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::scale_of_size;

    /// Covers: [F-CAP-06] the scale follows the pixel density in twelfths, never below 1, and nonsense sizes count as 1.
    #[test]
    fn the_scale_follows_the_pixel_density() {
        // 24" full HD (531 x 299 mm) is about 92 dpi; 27" 4K (597 x 336 mm) about 163 dpi: 1.7 rounds to 20 twelfths
        assert_eq!(scale_of_size((1920, 1080), (531, 299)), 1.0);
        assert_eq!(scale_of_size((3840, 2160), (597, 336)), 20.0 / 12.0);
        // Unknown and impossible sizes
        assert_eq!(scale_of_size((1920, 1080), (0, 0)), 1.0);
        assert_eq!(scale_of_size((1920, 1080), (1, 1)), 1.0);
    }
}
