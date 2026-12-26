//! Native contract tests of the Linux implementations (R5-02, R5-03) against a real X server: the shared suites of
//! `contract`, plus what the suites cannot express, checked on a window this test draws itself.
//!
//! They need `DISPLAY`; what needs a window manager says so on stderr when there is none.
//! Run: `cargo test -p sx-platform --features native-tests`.

// A test module of its own cfg: the test-only allowances apply here, and stderr is how a skip is reported
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use super::LinuxPlatform;
use super::x11::X11;
use crate::capture::{CursorSource, DisplayCaptureRequest, ScreenCapturer, WindowCaptureRequest};
use crate::contract;
use crate::displays::Displays;
use crate::error::PlatformError;
use crate::input::{InputHooks, InputSynthesizer, MouseEvent};
use crate::native::desktop::clipboard::NativeClipboard;
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use crate::windows::{WindowController, WindowInfo, WindowInspector};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_geometry::Point;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ConfigureWindowAux, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, PropMode, Rectangle,
    StackMode, Window, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

/// The pointer, the windows and the clipboard are shared by the whole X server, so the tests take turns.
static GLOBAL_STATE: Mutex<()> = Mutex::new(());

fn exclusive() -> MutexGuard<'static, ()> {
    // A panicking test poisons the lock; the state it guards is only the server, so carry on
    GLOBAL_STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tries `check` for up to three seconds: the window manager works on its own time.
fn eventually(what: &str, mut check: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(3);
    // Until it holds or the time is over
    while !check() {
        assert!(Instant::now() < end, "never happened: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Red, green and blue of the test window: left half and right half.
const LEFT: [u8; 4] = [200, 30, 40, 255];
const RIGHT: [u8; 4] = [20, 160, 90, 255];
/// Its size in pixels.
const SIZE: (u16, u16) = (300, 200);

/// A window of this process on a connection of its own, drawn in two colours, gone when dropped.
struct TestWindow {
    x: X11,
    id: Window,
    title: String,
}

impl TestWindow {
    fn open(title: &str) -> Self {
        let x = X11::connect().unwrap();
        let id = x.conn.generate_id().unwrap();
        let events = EventMask::EXPOSURE | EventMask::KEY_PRESS | EventMask::BUTTON_PRESS;
        x.conn
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                id,
                x.root,
                150,
                120,
                SIZE.0,
                SIZE.1,
                0,
                WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(events),
            )
            .unwrap();
        // The title, and the process as every toolkit sets it
        x.conn
            .change_property8(
                PropMode::REPLACE,
                id,
                x.atoms._NET_WM_NAME,
                x.atoms.UTF8_STRING,
                title.as_bytes(),
            )
            .unwrap();
        x.conn
            .change_property32(
                PropMode::REPLACE,
                id,
                x.atoms._NET_WM_PID,
                x11rb::protocol::xproto::AtomEnum::CARDINAL,
                &[std::process::id()],
            )
            .unwrap();
        x.conn.map_window(id).unwrap();
        x.conn
            .configure_window(id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))
            .unwrap();
        x.sync().unwrap();
        let window = Self {
            x,
            id,
            title: title.to_owned(),
        };
        eventually("the test window is listed", || window.listed().is_some());
        // A frame may still be added after the first listing
        std::thread::sleep(Duration::from_millis(300));
        window.paint();
        window
    }

    /// Fills the two halves.
    fn paint(&self) {
        let half = SIZE.0 / 2;
        // Each half with its colour
        for (colour, left) in [(LEFT, 0), (RIGHT, half)] {
            let gc = self.x.conn.generate_id().unwrap();
            let pixel = u32::from_be_bytes([0, colour[0], colour[1], colour[2]]);
            self.x
                .conn
                .create_gc(gc, self.id, &CreateGCAux::new().foreground(pixel))
                .unwrap();
            let area = Rectangle {
                x: left as i16,
                y: 0,
                width: half,
                height: SIZE.1,
            };
            self.x.conn.poly_fill_rectangle(self.id, gc, &[area]).unwrap();
        }
        self.x.sync().unwrap();
    }

    fn listed(&self) -> Option<WindowInfo> {
        let list = LinuxPlatform.list_windows(false).unwrap();
        list.into_iter().find(|w| w.title == self.title)
    }

    /// The next event `pick` accepts, waiting up to three seconds.
    fn wait_for<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> T {
        let mut found = None;
        eventually("the test window gets the event", || {
            // All that is queued
            while let Some(event) = self.x.conn.poll_for_event().unwrap() {
                found = pick(&event);
                // The first match ends the wait
                if found.is_some() {
                    return true;
                }
            }
            false
        });
        found.unwrap()
    }
}

/// Whether a window manager that keeps the EWMH lists runs.
fn managed() -> bool {
    let x = X11::shared().unwrap();
    let found = x.manager_supports(x.atoms._NET_WM_STATE_ABOVE).unwrap();
    // Without one the test cannot show the behaviour
    if !found {
        eprintln!("NOT VERIFIED here: no window manager runs");
    }
    found
}

/// Covers: [F-CAP-06] the display suite on the real server, and a change sink can be set twice.
#[test]
fn displays_pass_the_contract() {
    let _g = exclusive();
    contract::displays(&LinuxPlatform);
    LinuxPlatform.set_change_sink(Box::new(|| {})).unwrap();
    LinuxPlatform.set_change_sink(Box::new(|| {})).unwrap();
}

/// Covers: [F-CAP-06] every display is captured at its pixel size: subset, unknown id, cancelled, cut frames.
#[test]
fn every_display_is_captured_at_its_pixel_size() {
    let _g = exclusive();
    // The suite wants a picture with content
    let _window = TestWindow::open("sx capture content");
    let list = contract::displays(&LinuxPlatform);
    contract::screen_capturer(&LinuxPlatform, &list);
    contract::max_pixels_limits_the_frame(&LinuxPlatform, &list);
}

/// Covers: [F-CAP-06] the pixels of a capture are the ones on the screen, colours in the right order.
#[test]
fn a_capture_holds_the_colours_of_the_window() {
    let _g = exclusive();
    let window = TestWindow::open("sx colours");
    let request = WindowCaptureRequest {
        window_id: window.listed().unwrap().id,
        client_area_only: true,
        ..WindowCaptureRequest::default()
    };
    let cancel = CancelToken::default();
    let frame = LinuxPlatform.capture_window(&request, &cancel).unwrap();
    assert_eq!(
        (frame.image.width, frame.image.height),
        (u32::from(SIZE.0), u32::from(SIZE.1))
    );
    // Every pixel, so a shifted or swapped row cannot hide
    for (i, pixel) in frame.image.data.as_chunks::<4>().0.iter().enumerate() {
        // The window is painted in two halves
        let wanted = if i % usize::from(SIZE.0) < usize::from(SIZE.0 / 2) {
            LEFT
        } else {
            RIGHT
        };
        assert_eq!(*pixel, wanted, "pixel {i}");
    }
    // The same place in a picture of the whole display
    let displays = LinuxPlatform
        .capture_displays(&DisplayCaptureRequest::default(), &cancel)
        .unwrap();
    let at = Point::new(frame.bounds.x + 10.0, frame.bounds.y + 10.0);
    let whole = displays.iter().find(|f| f.bounds.contains(at)).unwrap();
    let (x, y) = ((at.x - whole.bounds.x) as usize, (at.y - whole.bounds.y) as usize);
    let index = y * whole.image.width as usize + x;
    assert_eq!(whole.image.data.as_chunks::<4>().0[index], LEFT);
}

/// Covers: [F-CAP-09] a window capture has the window's rectangle; an unknown id, transparency and cancelling are refused.
#[test]
fn window_capture_is_the_rectangle_of_the_window() {
    // The frame of the window manager moves the window, so its place is asked and not assumed
    let _g = exclusive();
    let window = TestWindow::open("sx rectangle");
    let info = window.listed().unwrap();
    let cancel = CancelToken::default();
    let request = |id: &str| WindowCaptureRequest {
        window_id: id.to_owned(),
        ..WindowCaptureRequest::default()
    };
    let frame = LinuxPlatform.capture_window(&request(&info.id), &cancel).unwrap();
    assert_eq!(frame.bounds, info.bounds);
    assert_eq!(f64::from(frame.image.width), info.bounds.width);
    // Not a number, and a number no window has
    for id in ["no-such-window", "1"] {
        let result = LinuxPlatform.capture_window(&request(id), &cancel);
        assert!(matches!(result, Err(PlatformError::NotFound(_))), "{id}");
    }
    let transparent = WindowCaptureRequest {
        transparent: true,
        ..request(&info.id)
    };
    assert!(matches!(
        LinuxPlatform.capture_window(&transparent, &cancel),
        Err(PlatformError::Unsupported(_))
    ));
    cancel.cancel();
    assert!(matches!(
        LinuxPlatform.capture_window(&request(&info.id), &cancel),
        Err(PlatformError::Cancelled)
    ));
}

/// Covers: [F-CAP-14] the cursor suite; the pointer goes where it is put; drawn into a capture it changes only its own place.
#[test]
fn the_cursor_is_read_moved_and_drawn() {
    let _g = exclusive();
    let window = TestWindow::open("sx cursor");
    let info = window.listed().unwrap();
    let list = contract::displays(&LinuxPlatform);
    // The centre of every display
    for d in &list {
        LinuxPlatform.set_cursor_position(contract::center_of(d)).unwrap();
        contract::cursor_source(&LinuxPlatform, &list);
        let now = LinuxPlatform.snapshot().unwrap().unwrap();
        assert_eq!(now.position, contract::center_of(d));
        assert_eq!(now.scale_factor, d.scale_factor);
    }
    // Over the plain window, so nothing else can change between the two pictures
    let at = Point::new(info.bounds.x + 100.0, info.bounds.y + 100.0);
    LinuxPlatform.set_cursor_position(at).unwrap();
    let take = |include_cursor| {
        let request = WindowCaptureRequest {
            window_id: info.id.clone(),
            include_cursor,
            ..WindowCaptureRequest::default()
        };
        LinuxPlatform
            .capture_window(&request, &CancelToken::default())
            .unwrap()
            .image
    };
    let (plain, drawn) = (take(false), take(true));
    let cursor = LinuxPlatform.snapshot().unwrap().unwrap();
    let changed: Vec<(f64, f64)> = plain
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(drawn.data.as_chunks::<4>().0)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| {
            let width = plain.width as usize;
            (f64::from((i % width) as u32), f64::from((i / width) as u32))
        })
        .collect();
    assert!(!changed.is_empty(), "the cursor changed no pixel");
    let reach = f64::from(cursor.image.width.max(cursor.image.height));
    // All of them within one cursor size of the pointer
    assert!(
        changed
            .iter()
            .all(|(x, y)| (x - 100.0).abs() <= reach && (y - 100.0).abs() <= reach)
    );
}

/// Covers: [F-CAP-19] the window suite, and this process's window with its title, program, place and order.
#[test]
fn windows_are_listed_with_their_program() {
    // Two windows, so that the order can be checked too
    let _g = exclusive();
    let behind = TestWindow::open("sx behind — ünï");
    let front = TestWindow::open("sx front");
    contract::window_inspector(&LinuxPlatform);
    contract::window_controller(&LinuxPlatform);
    let list = LinuxPlatform.list_windows(false).unwrap();
    let place = |title: &str| list.iter().position(|w| w.title == title).unwrap();
    assert!(place(&front.title) < place(&behind.title), "top first");
    let own = std::env::current_exe().unwrap();
    assert_eq!(
        list[place(&front.title)].process_name,
        own.file_name().unwrap().to_string_lossy()
    );
    let rows = LinuxPlatform.describe(&list[place(&front.title)].id).unwrap();
    let pid = std::process::id().to_string();
    assert!(rows.iter().any(|r| r.name == "pid" && r.value == pid), "{rows:?}");
    // The manager gives a new window the focus
    if managed() {
        eventually("the new window is active", || {
            LinuxPlatform
                .active_window()
                .unwrap()
                .is_some_and(|w| w.title == front.title)
        });
        assert!(!LinuxPlatform.is_fullscreen_active().unwrap());
    }
}

/// Covers: [F-CAP-09] always on top is a state of the window, and a borderless window loses exactly its frame.
#[test]
fn the_window_controller_changes_the_window() {
    // A window the manager decorates, as every program has
    let _g = exclusive();
    let window = TestWindow::open("sx controlled");
    // All of this is done by the manager
    if !managed() {
        return;
    }
    let id = window.listed().unwrap().id;
    let x = X11::shared().unwrap();
    let above = || {
        let state = x.values(window.id, x.atoms._NET_WM_STATE).unwrap();
        state.contains(&x.atoms._NET_WM_STATE_ABOVE)
    };
    assert!(LinuxPlatform.can_set_top_most() && !above());
    LinuxPlatform.set_top_most(&id, true).unwrap();
    eventually("the window is on top", above);
    LinuxPlatform.set_top_most(&id, false).unwrap();
    eventually("the window is no longer on top", || !above());
    let size = || {
        let bounds = window.listed().unwrap().bounds;
        (bounds.width, bounds.height)
    };
    let plain = (f64::from(SIZE.0), f64::from(SIZE.1));
    let framed = size();
    assert!(framed.1 > plain.1, "the manager drew a title bar");
    LinuxPlatform.set_borderless(&id, true).unwrap();
    eventually("the frame is gone", || size() == plain);
    LinuxPlatform.set_borderless(&id, false).unwrap();
    eventually("the frame is back", || size() == framed);
    // Whether it can is a fact of the session; both answers must agree with the call
    let faded = LinuxPlatform.set_opacity(&id, 50);
    // Without a compositor the value would have no effect, so the call must say no
    if LinuxPlatform.can_set_opacity() {
        faded.unwrap();
        let value = x.values(window.id, x.atoms._NET_WM_WINDOW_OPACITY).unwrap();
        assert_eq!(value, [u32::MAX / 2]);
    } else {
        assert!(matches!(faded, Err(PlatformError::Unsupported(_))));
    }
}

/// Covers: [F-SCR-03] the wheel and a key combination arrive in the window under the pointer / with the focus.
#[test]
fn synthetic_input_reaches_the_window() {
    let _g = exclusive();
    let list = LinuxPlatform.list().unwrap();
    contract::input_synthesizer_rejects_bad_input(&LinuxPlatform, contract::center_of(&list[0]));
    let far = Point::new(-90_000.0, 0.0);
    assert!(matches!(
        LinuxPlatform.scroll(far, 1),
        Err(PlatformError::NotFound(_))
    ));
    let window = TestWindow::open("sx input");
    let bounds = window.listed().unwrap().bounds;
    let inside = Point::new(bounds.x + 60.0, bounds.y + 60.0);
    // Two lines down are two clicks of button 5, one line up is one click of button 4
    LinuxPlatform.scroll(inside, 2).unwrap();
    LinuxPlatform.scroll(inside, -1).unwrap();
    let press = |event: &Event| {
        // Only presses count
        let Event::ButtonPress(e) = event else {
            return None;
        };
        Some(e.detail)
    };
    let clicks = [0; 3].map(|_| window.wait_for(press));
    assert_eq!(clicks, [5, 5, 4]);
    // The focus decides who gets keys
    window
        .x
        .conn
        .set_input_focus(
            x11rb::protocol::xproto::InputFocus::PARENT,
            window.id,
            x11rb::CURRENT_TIME,
        )
        .unwrap();
    window.x.sync().unwrap();
    LinuxPlatform.key("Ctrl+Shift+Down").unwrap();
    // The state of the last key: Shift is bit 0, Control is bit 2
    let state = window.wait_for(|event| {
        // Only key presses count
        let Event::KeyPress(e) = event else {
            return None;
        };
        Some(u16::from(e.state)).filter(|state| state & 5 == 5)
    });
    assert_eq!(state & 5, 5);
}

/// The next event that is not a movement.
fn click(events: &Receiver<MouseEvent>) -> MouseEvent {
    // Movements arrive before each click
    loop {
        let event = events.recv_timeout(Duration::from_secs(3)).expect("an event");
        // Buttons only
        if !matches!(event, MouseEvent::Move(_)) {
            return event;
        }
    }
}

/// Covers: [F-INPUT-HOOKS-CONTRACT] the hook suite; a real move and click arrive with their place and button number, and
/// nothing arrives after `stop`.
#[test]
fn the_mouse_hook_hears_moves_and_buttons() {
    let _g = exclusive();
    contract::input_hooks(&LinuxPlatform);
    let window = TestWindow::open("sx hook");
    let bounds = window.listed().unwrap().bounds;
    let at = Point::new(bounds.x + 50.0, bounds.y + 80.0);
    LinuxPlatform.set_cursor_position(at).unwrap();
    let (send, events) = channel();
    LinuxPlatform
        .start(Box::new(move |event| {
            let _ = send.send(event);
        }))
        .unwrap();
    let x = X11::shared().unwrap();
    let fake = |kind: u8, detail: u8, dx: i16| {
        use x11rb::protocol::xtest::ConnectionExt as _;
        x.conn
            .xtest_fake_input(kind, detail, 0, x.root, dx, 0, 0)
            .unwrap();
        x.sync().unwrap();
    };
    // Type 6 is a movement; detail 1 means relative
    fake(6, 1, 5);
    let moved = events.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(moved, MouseEvent::Move(Point::new(at.x + 5.0, at.y)));
    let here = Point::new(at.x + 5.0, at.y);
    // Right button of X11 (3) down and up (types 4 and 5), with a wheel click that must not be reported
    fake(4, 5, 0);
    fake(5, 5, 0);
    fake(4, 3, 0);
    fake(5, 3, 0);
    assert_eq!(click(&events), MouseEvent::Down(2, here));
    assert_eq!(click(&events), MouseEvent::Up(2, here));
    LinuxPlatform.stop().unwrap();
    fake(6, 1, 5);
    // The sink is dropped, so the channel is closed
    assert!(events.recv_timeout(Duration::from_millis(300)).is_err());
}

/// Covers: [F-PERMISSIONS-CONTRACT] R5-03: an OS other than macOS reports every permission as granted, asked for or not.
#[test]
fn every_permission_is_granted() {
    // The kinds of the trait
    for kind in [
        PermissionKind::ScreenRecording,
        PermissionKind::Accessibility,
        PermissionKind::InputMonitoring,
        PermissionKind::Microphone,
        PermissionKind::Camera,
    ] {
        assert_eq!(LinuxPlatform.status(kind).unwrap(), PermissionStatus::Granted);
        assert_eq!(LinuxPlatform.request(kind).unwrap(), PermissionStatus::Granted);
    }
}

/// Covers: [F-CAP-14] the wallpaper suite: no picture is a valid answer.
#[test]
fn the_wallpaper_passes_the_contract() {
    contract::wallpaper_reader(&LinuxPlatform);
}

/// Covers: [F-CLIPBOARD-CONTRACT] text, HTML, a picture and files on the real clipboard, read back through a second handle.
#[test]
fn the_clipboard_passes_the_contract() {
    use crate::clipboard::Clipboard;
    let _g = exclusive();
    let own = NativeClipboard::default();
    contract::clipboard(&own);
    // Another client of the server, like another program
    let other = NativeClipboard::default();
    let png = {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[255, 0, 0, 255, 0, 10, 20, 128])
            .unwrap();
        writer.finish().unwrap();
        bytes
    };
    own.write_image(&png).unwrap();
    let read = other.read_image().unwrap().unwrap();
    let mut reader = png::Decoder::new(&*read.bytes).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut pixels).unwrap();
    assert_eq!(pixels, [255, 0, 0, 255, 0, 10, 20, 128]);
    assert_eq!(other.read_text().unwrap(), None);
    // Names with a space and an umlaut survive the address form
    let folder = std::env::temp_dir().join("sx clipboard ü");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("a b.txt");
    std::fs::write(&file, "x").unwrap();
    own.write_files(std::slice::from_ref(&file)).unwrap();
    assert_eq!(
        other.read_files().unwrap(),
        [std::fs::canonicalize(&file).unwrap()]
    );
    std::fs::remove_dir_all(&folder).unwrap();
    // Refused writes leave the clipboard alone
    own.write_text("kept").unwrap();
    assert!(matches!(own.write_image(b"no"), Err(PlatformError::Invalid(_))));
    assert!(matches!(own.write_files(&[]), Err(PlatformError::Invalid(_))));
    assert!(matches!(
        own.write_files(&["relative.txt".into()]),
        Err(PlatformError::Invalid(_))
    ));
    assert_eq!(other.read_text().unwrap().as_deref(), Some("kept"));
}

/// Covers: [F-CAP-06] a change of the display layout calls the sink (the first display goes dark for a moment).
#[test]
fn a_layout_change_calls_the_sink() {
    // The size is changed through RandR, as a display settings page does
    use x11rb::protocol::randr::ConnectionExt as _;
    let _g = exclusive();
    let (send, changes) = channel();
    LinuxPlatform
        .set_change_sink(Box::new(move || {
            let _ = send.send(());
        }))
        .unwrap();
    let x = X11::shared().unwrap();
    let resources = x
        .conn
        .randr_get_screen_resources_current(x.root)
        .unwrap()
        .reply()
        .unwrap();
    let crtc = resources.crtcs[0];
    let info = x.conn.randr_get_crtc_info(crtc, 0).unwrap().reply().unwrap();
    // Off and on again: the layout ends as it began
    for (mode, outputs) in [(x11rb::NONE, &[][..]), (info.mode, &info.outputs[..])] {
        let (left, top) = (info.x, info.y);
        x.conn
            .randr_set_crtc_config(crtc, 0, 0, left, top, mode, info.rotation, outputs)
            .unwrap()
            .reply()
            .unwrap();
    }
    changes
        .recv_timeout(Duration::from_secs(3))
        .expect("the sink is called");
}

/// Covers: [FS-03-10] a desktop such as GNOME holds its keys through the X input extension, which the plain grab of a hotkey does
/// not collide with: the key is reported as taken, and is free again when the desktop lets go.
#[test]
fn a_key_of_the_desktop_is_a_conflict() {
    use crate::input::{GlobalHotkeys as _, HotkeyStatus};
    use x11rb::protocol::xinput::{ConnectionExt as _, GrabMode22, GrabOwner, GrabType};
    use x11rb::protocol::xproto::GrabMode;
    let _serial = crate::native::desktop::HOTKEY_TESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let desktop = X11::connect().unwrap();
    desktop
        .conn
        .xinput_xi_query_version(2, 2)
        .unwrap()
        .reply()
        .unwrap();
    // F14 with Shift; the keyboard of the test server has it on key 192, and GNOME grabs on the core keyboard (3)
    let grabbed = desktop
        .conn
        .xinput_xi_passive_grab_device(
            x11rb::CURRENT_TIME,
            desktop.root,
            x11rb::NONE,
            192,
            3u16,
            GrabType::KEYCODE,
            GrabMode22::ASYNC,
            GrabMode::ASYNC,
            GrabOwner::NO_OWNER,
            &[4],
            &[1],
        )
        .unwrap()
        .reply()
        .unwrap();
    assert!(grabbed.modifiers.is_empty(), "the test holds the key");
    let hotkeys = crate::native::desktop::hotkeys::NativeHotkeys::new().unwrap();
    let result = hotkeys.register("capture", "Shift+F14");
    assert!(
        matches!(result, Err(PlatformError::AlreadyExists(_))),
        "{result:?}"
    );
    assert_eq!(hotkeys.status("capture"), HotkeyStatus::Conflict);
    // The same key with another modifier is nobody's
    hotkeys.register("other", "Ctrl+F14").unwrap();
    hotkeys.unregister("other").unwrap();
    // The desktop goes
    drop(desktop);
    eventually("the key is free", || {
        hotkeys.register("capture", "Shift+F14").is_ok()
    });
    assert_eq!(hotkeys.status("capture"), HotkeyStatus::Registered);
    hotkeys.unregister("capture").unwrap();
}

/// How often the other threads of this process went to sleep so far (each time is one wake-up before it).
fn sleeps_of_other_threads() -> u64 {
    let own = std::fs::canonicalize("/proc/thread-self").unwrap();
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .flatten()
        // This thread sleeps on purpose
        .filter(|task| own.file_name() != Some(task.file_name().as_os_str()))
        // A thread that ended meanwhile has no file any more
        .filter_map(|task| std::fs::read_to_string(task.path().join("status")).ok())
        .map(|status| {
            let line = status
                .lines()
                .find_map(|l| l.strip_prefix("voluntary_ctxt_switches:"));
            line.unwrap().trim().parse::<u64>().unwrap()
        })
        .sum()
}

/// Covers: [F-HOTKEYS-CONTRACT] a registered hotkey costs nothing while nobody presses it (T2b: at most 1 wake-up per second for the
/// whole app), and a press still arrives, once however long the key is held.
#[test]
fn a_waiting_hotkey_does_not_wake_the_process() {
    use crate::input::GlobalHotkeys as _;
    const CHILD: &str = "SX_HOTKEY_IDLE_CHILD";
    // 1. The threads of the other tests would count too, so the measurement runs in a process of its own
    if std::env::var_os(CHILD).is_none() {
        let _serial = crate::native::desktop::HOTKEY_TESTS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native::linux::tests::a_waiting_hotkey_does_not_wake_the_process",
            ])
            .args(["--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&child.stdout) + String::from_utf8_lossy(&child.stderr);
        assert!(child.status.success(), "{text}");
        // The child did the rest of this test
        return;
    }
    let hotkeys = crate::native::desktop::hotkeys::NativeHotkeys::new().unwrap();
    let (tx, presses) = std::sync::mpsc::channel();
    hotkeys
        .set_sink(Box::new(move |id| tx.send(id.to_owned()).unwrap()))
        .unwrap();
    hotkeys.register("capture", "Ctrl+Alt+Shift+F16").unwrap();
    // 2. Two quiet seconds after the registration has settled
    std::thread::sleep(Duration::from_millis(300));
    let before = sleeps_of_other_threads();
    std::thread::sleep(Duration::from_secs(2));
    let wakes = sleeps_of_other_threads() - before;
    assert!(wakes <= 2, "{wakes} wake-ups in two seconds without a key");
    // 3. Two presses are two events, not more
    for _ in 0..2 {
        LinuxPlatform.key("Ctrl+Alt+Shift+F16").unwrap();
        assert_eq!(presses.recv_timeout(Duration::from_secs(3)).unwrap(), "capture");
    }
    assert!(presses.recv_timeout(Duration::from_millis(300)).is_err());
}
