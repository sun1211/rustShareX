//! `WindowInspector` and `WindowController` on X11, through the properties every window manager keeps (EWMH) (R5-03).
//!
//! Original: `NativeMethods.EnumWindows` + `DwmGetWindowAttribute`, `WindowInfo.TopMost` / `Opacity` / borderless.

use super::LinuxPlatform;
use super::displays::monitors;
use super::x11::{X11, lost, refused};
use crate::error::{PlatformError, PlatformResult};
use crate::windows::{WindowController, WindowDetail, WindowInfo, WindowInspector};
use sx_geometry::{Physical, Point, Rect};
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, MapState, PropMode, Window,
};
use x11rb::wrapper::ConnectionExt as _;

/// The desktop number that means "on every virtual desktop".
const ALL_DESKTOPS: u32 = u32::MAX;

/// A window as listed, with the number X11 knows it by.
pub(super) struct Found {
    pub xid: Window,
    pub info: WindowInfo,
}

/// Where the window's own pixels are, without the frame of the window manager.
pub(super) fn client_rect(x: &X11, window: Window) -> PlatformResult<Rect<Physical>> {
    // Which failure it is decides what the caller does
    let gone = |error: ReplyError| match error {
        // The window closed since it was listed
        ReplyError::X11Error(_) => PlatformError::NotFound(format!("window {window}")),
        ReplyError::ConnectionError(e) => lost(e),
    };
    let size = x.conn.get_geometry(window).map_err(lost)?.reply().map_err(gone)?;
    let origin = x
        .conn
        .translate_coordinates(window, x.root, 0, 0)
        .map_err(lost)?
        .reply()
        .map_err(gone)?;
    Ok(Rect::new(
        f64::from(origin.dst_x),
        f64::from(origin.dst_y),
        f64::from(size.width),
        f64::from(size.height),
    ))
}

/// Four border widths (left, right, top, bottom) kept in `property`, `None` when the window has none.
fn borders(x: &X11, window: Window, property: u32) -> PlatformResult<Option<[f64; 4]>> {
    let values = x.values(window, property)?;
    Ok(values.first_chunk::<4>().map(|sides| sides.map(f64::from)))
}

/// The rectangle a person sees as the window: with the title bar and borders, without an invisible shadow.
fn visible_rect(x: &X11, window: Window) -> PlatformResult<Rect<Physical>> {
    let own = client_rect(x, window)?;
    // Programs that draw their own title bar include a shadow in their window and say how wide it is
    if let Some([left, right, top, bottom]) = borders(x, window, x.atoms._GTK_FRAME_EXTENTS)? {
        return Ok(Rect::new(
            own.x + left,
            own.y + top,
            own.width - left - right,
            own.height - top - bottom,
        ));
    }
    // Otherwise the window manager put a frame around it
    let [left, right, top, bottom] = borders(x, window, x.atoms._NET_FRAME_EXTENTS)?.unwrap_or_default();
    Ok(Rect::new(
        own.x - left,
        own.y - top,
        own.width + left + right,
        own.height + top + bottom,
    ))
}

/// The program file of a process, empty when it cannot be read.
fn process_name(pid: Option<u32>) -> String {
    // A window need not tell its process, then it has no name
    let Some(pid) = pid else { return String::new() };
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok();
    // The link of another user's process is private; its short name is not
    exe.as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .or_else(|| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok())
        .map(|name| name.trim().to_owned())
        .unwrap_or_default()
}

/// The title: the UTF-8 one, else the old one.
fn title(x: &X11, window: Window) -> PlatformResult<String> {
    // Programs of before EWMH only set WM_NAME
    let text = match x.text(window, x.atoms._NET_WM_NAME)? {
        Some(text) => Some(text),
        None => x.text(window, AtomEnum::WM_NAME.into())?,
    };
    Ok(text.unwrap_or_default())
}

/// The process a window says it belongs to.
fn pid(x: &X11, window: Window) -> PlatformResult<Option<u32>> {
    Ok(x.values(window, x.atoms._NET_WM_PID)?.first().copied())
}

/// Everything the traits tell about one top-level window; `None` when it closed meanwhile or has no size.
fn describe_window(x: &X11, window: Window) -> PlatformResult<Option<Found>> {
    // A window without an area, or one that just closed, is left out
    let bounds = match visible_rect(x, window) {
        Ok(bounds) if bounds.width > 0.0 && bounds.height > 0.0 => bounds,
        // Left out, not an error
        Ok(_) | Err(PlatformError::NotFound(_)) => return Ok(None),
        // The connection itself failed
        Err(e) => return Err(e),
    };
    let state = x.values(window, x.atoms._NET_WM_STATE)?;
    let has = |atom: u32| state.contains(&atom);
    Ok(Some(Found {
        xid: window,
        info: WindowInfo {
            id: window.to_string(),
            title: title(x, window)?,
            process_name: process_name(pid(x, window)?),
            bounds,
            is_minimized: has(x.atoms._NET_WM_STATE_HIDDEN),
            is_maximized: has(x.atoms._NET_WM_STATE_MAXIMIZED_HORZ)
                && has(x.atoms._NET_WM_STATE_MAXIMIZED_VERT),
            parent_id: None,
        },
    }))
}

/// Whether the window is on the virtual desktop that shows now.
fn on_current_desktop(x: &X11, window: Window, current: Option<u32>) -> PlatformResult<bool> {
    let own = x.values(window, x.atoms._NET_WM_DESKTOP)?.first().copied();
    // A manager without desktops, a window without a number and a "sticky" window are always shown
    Ok(match (own, current) {
        (Some(own), Some(current)) => own == ALL_DESKTOPS || own == current,
        _ => true,
    })
}

/// The viewable direct children of `window`, top first.
fn viewable_children(x: &X11, window: Window) -> PlatformResult<Vec<Window>> {
    // A window can close at any moment
    let tree = match x.conn.query_tree(window).map_err(lost)?.reply() {
        Ok(tree) => tree,
        // The window closed: it has no children
        Err(ReplyError::X11Error(_)) => return Ok(Vec::new()),
        Err(e) => return Err(refused(e)),
    };
    let mut out = Vec::new();
    // The server lists them bottom first
    for child in tree.children.into_iter().rev() {
        let attributes = x.conn.get_window_attributes(child).map_err(lost)?.reply();
        // Hidden and vanished children do not count
        if attributes.is_ok_and(|a| a.map_state == MapState::VIEWABLE) {
            out.push(child);
        }
    }
    Ok(out)
}

/// The top-level windows, top first.
fn top_level(x: &X11) -> PlatformResult<Vec<Found>> {
    let mut ids = x.values(x.root, x.atoms._NET_CLIENT_LIST_STACKING)?;
    // The manager lists them bottom first; without a manager the children of the root are the windows
    if ids.is_empty() {
        ids = viewable_children(x, x.root)?;
    } else {
        ids.reverse();
    }
    let current = x.values(x.root, x.atoms._NET_CURRENT_DESKTOP)?.first().copied();
    let mut out = Vec::new();
    // One entry per window of the desktop that shows
    for id in ids {
        // A window of another virtual desktop is not on the screen
        if on_current_desktop(x, id, current)? {
            out.extend(describe_window(x, id)?);
        }
    }
    Ok(out)
}

/// Adds the visible child windows of `parent` and theirs to `out`, top first.
fn add_children(x: &X11, parent: &Found, out: &mut Vec<Found>) -> PlatformResult<()> {
    // One entry per child, followed by its own children
    for xid in viewable_children(x, parent.xid)? {
        // A child counts when it has an area
        let bounds = match client_rect(x, xid) {
            // Helper windows of 1x1 pixel and less are not controls
            Ok(b) if b.width > 1.0 && b.height > 1.0 => b,
            Ok(_) | Err(PlatformError::NotFound(_)) => continue,
            // The connection itself failed
            Err(e) => return Err(e),
        };
        let child = Found {
            xid,
            info: WindowInfo {
                id: xid.to_string(),
                title: title(x, xid)?,
                process_name: parent.info.process_name.clone(),
                bounds,
                is_minimized: false,
                is_maximized: false,
                parent_id: Some(parent.info.id.clone()),
            },
        };
        let own = out.len();
        out.push(child);
        // A copy of the entry just added serves as the parent of the next level
        let level = Found {
            xid,
            info: out[own].info.clone(),
        };
        add_children(x, &level, out)?;
    }
    Ok(())
}

/// Every listed window, with child windows after their parent when `children` is set.
fn listed(x: &X11, children: bool) -> PlatformResult<Vec<Found>> {
    let mut out = Vec::new();
    // Each window, then what is inside it
    for window in top_level(x)? {
        let mut inside = Vec::new();
        // A minimised window shows no controls
        if children && !window.info.is_minimized {
            add_children(x, &window, &mut inside)?;
        }
        out.push(window);
        out.append(&mut inside);
    }
    Ok(out)
}

/// The window behind an id of the list, `NotFound` when it is not listed now.
pub(super) fn find(x: &X11, id: &str) -> PlatformResult<Found> {
    let missing = || PlatformError::NotFound(format!("window {id}"));
    // Ids are the numbers of X11; other text names no window
    let xid: Window = id.parse().map_err(|_| missing())?;
    // Top-level windows first, because that list is much shorter
    if let Some(found) = listed(x, false)?.into_iter().find(|w| w.xid == xid) {
        return Ok(found);
    }
    listed(x, true)?
        .into_iter()
        .find(|w| w.xid == xid)
        .ok_or_else(missing)
}

/// The window in front, if any.
fn active(x: &X11) -> PlatformResult<Option<Found>> {
    // The manager keeps 0 here while the desktop itself has the focus
    match x.values(x.root, x.atoms._NET_ACTIVE_WINDOW)?.first() {
        Some(&xid) if xid != 0 => describe_window(x, xid),
        _ => Ok(None),
    }
}

impl WindowInspector for LinuxPlatform {
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>> {
        Ok(active(&*X11::shared()?)?.map(|found| found.info))
    }

    fn list_windows(&self, include_children: bool) -> PlatformResult<Vec<WindowInfo>> {
        let found = listed(&*X11::shared()?, include_children)?;
        Ok(found.into_iter().map(|w| w.info).collect())
    }

    fn describe(&self, id: &str) -> PlatformResult<Vec<WindowDetail>> {
        let x = X11::shared()?;
        let window = find(&x, id)?;
        let mut rows = Vec::new();
        // The process, when the program says which one it is
        if let Some(pid) = pid(&x, window.xid)? {
            rows.push(WindowDetail {
                name: "pid".to_owned(),
                value: pid.to_string(),
            });
        }
        // The class: the instance and class names, each ended by a zero byte
        if let Some(class) = x.text(window.xid, AtomEnum::WM_CLASS.into())? {
            rows.push(WindowDetail {
                name: "class".to_owned(),
                value: class.trim_end_matches('\0').replace('\0', ", "),
            });
        }
        Ok(rows)
    }

    fn is_fullscreen_active(&self) -> PlatformResult<bool> {
        let x = X11::shared()?;
        // Nothing in front: no fullscreen app
        let Some(front) = active(&x)? else {
            return Ok(false);
        };
        let state = x.values(front.xid, x.atoms._NET_WM_STATE)?;
        // The program asked for it, or simply covers a whole display
        Ok(state.contains(&x.atoms._NET_WM_STATE_FULLSCREEN)
            || monitors(&x)?.iter().any(|d| d.bounds == front.info.bounds))
    }
}

/// Whether a compositor runs; without one nothing on the screen can be see-through.
fn has_compositor(x: &X11) -> PlatformResult<bool> {
    let name = format!("_NET_WM_CM_S{}", x.screen);
    let selection = x
        .conn
        .intern_atom(false, name.as_bytes())
        .map_err(lost)?
        .reply()
        .map_err(refused)?
        .atom;
    let owner = x
        .conn
        .get_selection_owner(selection)
        .map_err(lost)?
        .reply()
        .map_err(refused)?
        .owner;
    Ok(owner != x11rb::NONE)
}

impl WindowController for LinuxPlatform {
    fn can_set_top_most(&self) -> bool {
        X11::shared()
            .and_then(|x| x.manager_supports(x.atoms._NET_WM_STATE_ABOVE))
            .unwrap_or(false)
    }

    fn can_set_opacity(&self) -> bool {
        X11::shared().and_then(|x| has_compositor(&x)).unwrap_or(false)
    }

    fn set_top_most(&self, id: &str, on: bool) -> PlatformResult<()> {
        let x = X11::shared()?;
        let window = find(&x, id)?;
        // A manager that does not know the state would ignore the message, which would look like success
        if !x.manager_supports(x.atoms._NET_WM_STATE_ABOVE)? {
            return Err(PlatformError::Unsupported("window.top-most"));
        }
        // Action (1 adds, 0 removes), the state, no second state, and 2: the request comes from a tool, not from the window
        let data = [u32::from(on), x.atoms._NET_WM_STATE_ABOVE, 0, 2, 0];
        let message = ClientMessageEvent::new(32, window.xid, x.atoms._NET_WM_STATE, data);
        let to_manager = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        x.conn
            .send_event(false, x.root, to_manager, message)
            .map_err(lost)?;
        x.sync()
    }

    fn set_borderless(&self, id: &str, on: bool) -> PlatformResult<()> {
        let x = X11::shared()?;
        let window = find(&x, id)?;
        let property = x.atoms._MOTIF_WM_HINTS;
        let kept = x.values(window.xid, property)?;
        // Five numbers: which of the others count, functions, decorations, input mode, status
        let mut hints = kept.first_chunk::<5>().copied().unwrap_or_default();
        // Bit 1 of the first number says that the decorations are given
        hints[0] |= 2;
        // 0 is no decoration at all, 1 is all of them
        hints[2] = u32::from(!on);
        x.conn
            .change_property32(PropMode::REPLACE, window.xid, property, property, &hints)
            .map_err(lost)?;
        x.sync()
    }

    fn set_opacity(&self, id: &str, percent: u8) -> PlatformResult<()> {
        // Below 10 percent a window could no longer be found with the mouse
        if !(10..=100).contains(&percent) {
            return Err(PlatformError::Invalid(format!("opacity {percent}%")));
        }
        let x = X11::shared()?;
        let window = find(&x, id)?;
        // Without a compositor the property changes nothing
        if !has_compositor(&x)? {
            return Err(PlatformError::Unsupported("window.opacity"));
        }
        // The whole range of 32 bits stands for 0 to 100 percent
        let value = (u64::from(u32::MAX) * u64::from(percent) / 100) as u32;
        x.conn
            .change_property32(
                PropMode::REPLACE,
                window.xid,
                x.atoms._NET_WM_WINDOW_OPACITY,
                AtomEnum::CARDINAL,
                &[value],
            )
            .map_err(lost)?;
        x.sync()
    }

    fn set_cursor_position(&self, point: Point<Physical>) -> PlatformResult<()> {
        let x = X11::shared()?;
        x.conn
            .warp_pointer(
                x11rb::NONE,
                x.root,
                0,
                0,
                0,
                0,
                point.x.round() as i16,
                point.y.round() as i16,
            )
            .map_err(lost)?;
        x.sync()
    }
}
