//! Native contract tests of the Windows backends (R5-02, R5-03, R8-02): the shared suites of `contract` run against the real
//! desktop, plus what the suites cannot express, checked on a window of this process.
//!
//! They need a desktop session. What the machine lacks (sound output, a printer, an OCR language, the right to send input) proves
//! the refusal and says on stderr what was not verified. Nothing waits without a limit.
//! Run: `cargo test -p sx-platform --features native-tests`.

// A test module of its own cfg: the test-only allowances apply here, and stderr is how a skip is reported
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use super::WindowsPlatform;
use super::print::print_to;
use super::support::{MemoryBitmap, PhysicalCoords, wide};
use crate::capture::{
    CaptureSupport, CursorSource, DisplayCaptureRequest, OwnWindowRequest, ScreenCapturer, WallpaperReader,
    WindowCaptureRequest,
};
use crate::contract;
use crate::displays::Displays;
use crate::error::PlatformError;
use crate::input::{InputHooks, InputSynthesizer, MouseEvent};
use crate::media::SystemAudio;
use crate::native::common::png::encode;
use crate::ocr::{OcrEngine, OcrOptions};
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use crate::print::{PrintSettings, Printer};
use crate::windows::{WindowController, WindowInfo, WindowInspector};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use sx_contracts::cancel::CancelToken;
use sx_contracts::cursor::CursorShape;
use sx_contracts::image::{EncodedImage, ImageFormat, RgbaImage};
use sx_geometry::{Physical, Point};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, PAINTSTRUCT, SelectObject,
    TextOutW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetClientRect, GetMessageW,
    GetWindowRect, IDC_IBEAM, LoadCursorW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_SHOWNORMAL,
    SendMessageW, SetForegroundWindow, ShowWindow, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_KEYDOWN, WM_MOUSEWHEEL, WM_PAINT, WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

/// The pointer, the focus and the test windows are shared by the whole desktop, so the tests take turns.
static GLOBAL_STATE: Mutex<()> = Mutex::new(());

/// What the window of the running test was sent, for the test that waits for it.
static EVENTS: Mutex<Option<Sender<Heard>>> = Mutex::new(None);

/// How long the desktop may take for anything.
const LIMIT: Duration = Duration::from_secs(5);

/// The colours of the test window, left half and right half.
const LEFT: [u8; 4] = [200, 30, 40, 255];
const RIGHT: [u8; 4] = [20, 160, 90, 255];

/// The class of the test window.
const CLASS: PCWSTR = w!("SxTestWindow");

fn exclusive() -> MutexGuard<'static, ()> {
    // A panicking test poisons the lock; the state it guards is only the desktop, so carry on
    GLOBAL_STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn skipped(what: &str) {
    eprintln!("NOT VERIFIED here: {what}");
}

/// Tries `check` until it holds or the time is over.
fn holds(mut check: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + LIMIT;
    // The desktop works on its own time
    while !check() {
        // Too late
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

fn eventually(what: &str, check: impl FnMut() -> bool) {
    assert!(holds(check), "never happened: {what}");
}

/// Runs `work` on a thread of its own and fails when it does not answer in `limit`.
fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, answer) = channel();
    std::thread::spawn(move || {
        let _ = send.send(work());
    });
    answer.recv_timeout(limit).expect("an answer in time")
}

/// Input that reached the test window.
#[derive(Debug, PartialEq, Eq)]
enum Heard {
    /// The wheel distance; positive is up.
    Wheel(i16),
    /// A key code with the state of Ctrl and Shift.
    Key(usize, bool, bool),
}

/// Fills the window with its two colours.
fn paint(window: HWND) {
    let mut area = RECT::default();
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: called for WM_PAINT on the window's own thread; both pointers are valid and the brushes are deleted
    unsafe {
        GetClientRect(window, &raw mut area).unwrap();
        let dc = BeginPaint(window, &raw mut paint);
        let middle = area.right / 2;
        // One brush per half
        for (color, left, right) in [(LEFT, 0, middle), (RIGHT, middle, area.right)] {
            let brush = CreateSolidBrush(COLORREF(u32::from_le_bytes([color[0], color[1], color[2], 0])));
            let half = RECT { left, right, ..area };
            FillRect(dc, &raw const half, brush);
            let _ = DeleteObject(brush.into());
        }
        let _ = EndPaint(window, &raw const paint);
    }
}

/// The procedure of the test window.
///
/// # Safety
/// Only registered as the procedure of [`CLASS`].
unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let tell = |heard: Heard| {
        // Only while a window of a test is open
        if let Some(events) = EVENTS.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            let _ = events.send(heard);
        }
    };
    // SAFETY: reads the state of the message being handled
    let held = |key: i32| unsafe { GetKeyState(key) } < 0;
    // Everything not listed is Windows' own business
    match message {
        WM_PAINT => paint(window),
        // The distance is the high word
        WM_MOUSEWHEEL => tell(Heard::Wheel((w.0 >> 16) as u16 as i16)),
        WM_KEYDOWN => tell(Heard::Key(w.0, held(0x11), held(0x10))),
        // SAFETY: ends the loop of this thread
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: the arguments are the ones Windows passed
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

/// Creates the shown test window with one button in it.
fn create(title: &str) -> windows::core::Result<HWND> {
    let title = wide(title);
    // SAFETY: the structures are complete, the texts outlive the calls, and a second registration only fails
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_IBEAM)?,
            lpszClassName: CLASS,
            ..WNDCLASSW::default()
        };
        RegisterClassW(&raw const class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            80,
            60,
            500,
            400,
            None,
            None,
            Some(module.into()),
            None,
        )?;
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("sx button"),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            80,
            24,
            Some(window),
            None,
            Some(module.into()),
            None,
        )?;
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
        Ok(window)
    }
}

/// A window of this process with a thread and a message loop of its own, gone when dropped.
struct TestWindow {
    handle: usize,
    events: Receiver<Heard>,
    thread: Option<JoinHandle<()>>,
}

impl TestWindow {
    /// Opens it above every other window, so nothing covers it.
    fn open(title: &'static str) -> Self {
        let (heard, events) = channel();
        *EVENTS.lock().unwrap_or_else(PoisonError::into_inner) = Some(heard);
        let (ready, answer) = channel();
        let thread = std::thread::spawn(move || {
            let _coords = PhysicalCoords::enter();
            let window = create(title).unwrap();
            ready.send(window.0 as usize).unwrap();
            let mut message = MSG::default();
            // SAFETY: `message` is valid for the call; WM_QUIT (0) and an error (-1) end the loop
            while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
                // SAFETY: the message was just filled
                unsafe { DispatchMessageW(&raw const message) };
            }
        });
        let window = Self {
            handle: answer.recv_timeout(LIMIT).expect("the test window"),
            events,
            thread: Some(thread),
        };
        WindowsPlatform.set_top_most(&window.id(), true).unwrap();
        window
    }

    fn hwnd(&self) -> HWND {
        HWND(self.handle as *mut _)
    }

    fn id(&self) -> String {
        format!("0x{:08X}", self.handle)
    }

    /// Its entry in the window list.
    fn listed(&self) -> WindowInfo {
        let list = WindowsPlatform.list_windows(false).unwrap();
        list.into_iter()
            .find(|w| w.id == self.id())
            .expect("the window is listed")
    }

    /// One row of its description.
    fn row(&self, name: &str) -> String {
        let rows = WindowsPlatform.describe(&self.id()).unwrap();
        rows.into_iter().find(|r| r.name == name).expect(name).value
    }

    /// A capture of it.
    fn capture(&self, client_area_only: bool, include_cursor: bool) -> crate::capture::CapturedFrame {
        let request = WindowCaptureRequest {
            window_id: self.id(),
            client_area_only,
            include_cursor,
            ..WindowCaptureRequest::default()
        };
        WindowsPlatform
            .capture_window(&request, &CancelToken::default())
            .unwrap()
    }

    /// Whether it has the focus; Windows may keep that from a program in the background.
    fn focused(&self) -> bool {
        holds(|| {
            let active = WindowsPlatform.active_window().unwrap();
            active.is_some_and(|w| w.id == self.id())
        })
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        *EVENTS.lock().unwrap_or_else(PoisonError::into_inner) = None;
        // SAFETY: the window belongs to this process; `DefWindowProc` destroys it on its own thread
        let _ = unsafe { PostMessageW(Some(self.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        // The thread ends with its window
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The pixel at a share of the picture's size.
fn pixel(image: &RgbaImage, x: f64, y: f64) -> [u8; 4] {
    let (x, y) = (
        (f64::from(image.width) * x) as usize,
        (f64::from(image.height) * y) as usize,
    );
    let at = (y * image.width as usize + x) * 4;
    image.data[at..at + 4].try_into().unwrap()
}

/// Whether the picture shows the two halves.
fn shows_halves(image: &RgbaImage) -> bool {
    pixel(image, 0.25, 0.5) == LEFT && pixel(image, 0.75, 0.5) == RIGHT
}

/// Sends one mouse event as another program would.
fn inject(flags: MOUSE_EVENT_FLAGS, dx: i32) -> bool {
    let event = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dwFlags: flags,
                ..MOUSEINPUT::default()
            },
        },
    };
    // SAFETY: one complete event with its size
    unsafe { SendInput(&[event], size_of::<INPUT>() as i32) == 1 }
}

/// Covers: [F-CAP-06] real display enumeration, and a layout change reaches the sink.
#[test]
fn displays_pass_the_contract_and_report_changes() {
    let _g = exclusive();
    let list = contract::displays(&WindowsPlatform);
    // The primary display of Windows starts at the origin
    let primary = list.iter().find(|d| d.is_primary).unwrap();
    assert_eq!((primary.bounds.x, primary.bounds.y), (0.0, 0.0));
    let (send, changes) = channel();
    let send = Mutex::new(send);
    WindowsPlatform
        .set_change_sink(Box::new(move || {
            let _ = send.lock().unwrap().send(());
        }))
        .unwrap();
    // The message Windows broadcasts on a change, sent to the listening window
    // SAFETY: the class name is static text; the window belongs to this process and answers at once
    unsafe {
        let window = FindWindowW(super::displays::CLASS, PCWSTR::null()).unwrap();
        SendMessageW(window, WM_DISPLAYCHANGE, Some(WPARAM(32)), Some(LPARAM(0)));
    }
    changes.recv_timeout(LIMIT).expect("the change");
}

/// Covers: [F-CAP-06] real capture of every display.
#[test]
fn every_display_is_captured_at_its_pixel_size() {
    let _g = exclusive();
    // A runner may show an empty one-colour desktop, so there is something to see
    let _window = TestWindow::open("sx capture");
    let list = contract::displays(&WindowsPlatform);
    // The suite wants content on every display; a window covers only the first
    if list.len() == 1 {
        contract::screen_capturer(&WindowsPlatform, &list);
    } else {
        skipped("the capture suite with more than one display");
    }
    contract::max_pixels_limits_the_frame(&WindowsPlatform, &list);
    assert!(
        !WindowsPlatform
            .supports()
            .contains(&CaptureSupport::TransparentWindow)
    );
}

/// Covers: [F-CAP-09, F-CAP-15] a window capture is the window's visible rectangle; the client area leaves the title bar out and
/// shows exactly what the window draws; a transparent capture is refused.
#[test]
fn window_capture_shows_the_window() {
    let _g = exclusive();
    let window = TestWindow::open("sx window capture");
    eventually("the client area shows the two colours", || {
        shows_halves(&window.capture(true, false).image)
    });
    let client = window.capture(true, false);
    let whole = window.capture(false, false);
    assert_eq!(whole.bounds, window.listed().bounds);
    assert_eq!(
        (f64::from(whole.image.width), f64::from(whole.image.height)),
        (whole.bounds.width, whole.bounds.height)
    );
    assert!(
        client.bounds.height < whole.bounds.height,
        "the title bar is left out"
    );
    // Refusals: an unknown window, a transparent picture
    let cancel = CancelToken::default();
    let mut request = WindowCaptureRequest {
        window_id: "no-such-window".into(),
        transparent: true,
        ..WindowCaptureRequest::default()
    };
    assert!(matches!(
        WindowsPlatform.capture_window(&request, &cancel),
        Err(PlatformError::NotFound(_))
    ));
    request.window_id = window.id();
    assert!(matches!(
        WindowsPlatform.capture_window(&request, &cancel),
        Err(PlatformError::Unsupported(_))
    ));
    // On a display the window's pixels are the same ones
    let displays = WindowsPlatform.list().unwrap();
    let home = displays
        .iter()
        .find(|d| d.bounds.contains(Point::new(client.bounds.x, client.bounds.y)))
        .unwrap();
    let request = DisplayCaptureRequest {
        display_ids: Some(vec![home.id.clone()]),
        ..DisplayCaptureRequest::default()
    };
    let frame = &WindowsPlatform.capture_displays(&request, &cancel).unwrap()[0];
    let (x, y) = (
        client.bounds.x - home.bounds.x + client.bounds.width * 0.25,
        client.bounds.y - home.bounds.y + client.bounds.height * 0.5,
    );
    let share = (x / home.bounds.width, y / home.bounds.height);
    assert_eq!(pixel(&frame.image, share.0, share.1), LEFT);
}

/// Covers: [UI-P-2-07] a window of this process is captured from its own content, found by its place in points.
#[test]
fn an_own_window_is_captured_from_its_content() {
    let _g = exclusive();
    let window = TestWindow::open("sx own window");
    let _coords = PhysicalCoords::enter();
    let mut rect = RECT::default();
    // SAFETY: the pointer is valid for the call and the window is open
    let scale = unsafe {
        GetWindowRect(window.hwnd(), &raw mut rect).unwrap();
        f64::from(GetDpiForWindow(window.hwnd())) / 96.0
    };
    let points = [
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ]
    .map(|v| f64::from(v) / scale);
    let mut request = OwnWindowRequest {
        title: "sx own window".into(),
        outer: points,
    };
    let cancel = CancelToken::default();
    eventually("the window's own picture shows the two colours", || {
        let frame = WindowsPlatform.capture_own_window(&request, &cancel).unwrap();
        shows_halves(&frame.image)
    });
    // Nothing of this process is there
    request.outer[0] += 40.0;
    assert!(matches!(
        WindowsPlatform.capture_own_window(&request, &cancel),
        Err(PlatformError::NotFound(_))
    ));
}

/// Covers: [F-CAP-14] the pointer is read where it was put, has the shape of the window under it, and is drawn into a capture.
#[test]
fn the_cursor_is_read_moved_and_drawn() {
    let _g = exclusive();
    let list = contract::displays(&WindowsPlatform);
    // The centre of every display, read back
    for d in &list {
        WindowsPlatform
            .set_cursor_position(contract::center_of(d))
            .unwrap();
        contract::cursor_source(&WindowsPlatform, &list);
        // A machine without a mouse hides the pointer
        if let Some(now) = WindowsPlatform.snapshot().unwrap() {
            assert_eq!(now.position, contract::center_of(d));
            assert_eq!(now.scale_factor, d.scale_factor);
        }
    }
    assert!(matches!(
        WindowsPlatform.set_cursor_position(Point::new(-90_000.0, 0.0)),
        Err(PlatformError::NotFound(_))
    ));
    let window = TestWindow::open("sx cursor");
    let area = window.capture(true, false).bounds;
    let inside: Point<Physical> = Point::new(
        (area.x + area.width * 0.25).floor(),
        (area.y + area.height * 0.5).floor(),
    );
    WindowsPlatform.set_cursor_position(inside).unwrap();
    // The window's class asks for the text beam once the pointer moves over it
    inject(MOUSEEVENTF_MOVE, 1);
    let shaped = holds(|| WindowsPlatform.shape() == Some(CursorShape::Text));
    // No visible pointer on this machine
    if !shaped && WindowsPlatform.snapshot().unwrap().is_none() {
        skipped("the pointer's shape and picture (this session shows no pointer)");
        return;
    }
    assert!(shaped, "the text beam is recognised");
    eventually("the window is drawn", || {
        shows_halves(&window.capture(true, false).image)
    });
    let (plain, drawn) = (window.capture(true, false), window.capture(true, true));
    assert_ne!(
        plain.image.data, drawn.image.data,
        "the pointer is drawn when asked for"
    );
}

/// Covers: [F-CAP-19] the window list: the suite, this window with its title and program, and its button before it.
#[test]
fn windows_are_listed_with_their_program_and_controls() {
    // The suite first, then this window
    let _g = exclusive();
    let window = TestWindow::open("sx listed");
    contract::window_inspector(&WindowsPlatform);
    let info = window.listed();
    let program = std::env::current_exe().unwrap();
    assert_eq!(info.title, "sx listed");
    assert_eq!(info.process_name, program.file_stem().unwrap().to_string_lossy());
    assert_eq!(
        (info.is_minimized, info.is_maximized, info.parent_id),
        (false, false, None)
    );
    let all = WindowsPlatform.list_windows(true).unwrap();
    let place = |pick: &dyn Fn(&WindowInfo) -> bool| all.iter().position(pick).expect("listed");
    let button = place(&|w| w.title == "sx button");
    assert_eq!(all[button].parent_id, Some(window.id()));
    assert!(
        button < place(&|w| w.id == window.id()),
        "a control is in front of its window"
    );
    // The control under a point
    let at = contract_center(&all[button]);
    let found = WindowsPlatform.control_at(at).unwrap().unwrap();
    assert_eq!(found.window.id, all[button].id);
    assert_eq!(window.row("Class name"), "SxTestWindow");
    assert_eq!(window.row("Process identifier"), std::process::id().to_string());
    assert_eq!(window.row("Process file name"), program.to_string_lossy());
    assert!(window.row("Window styles").contains("WS_CAPTION"));
}

/// The middle of a listed window.
fn contract_center(window: &WindowInfo) -> Point<Physical> {
    let b = &window.bounds;
    Point::new(b.x + b.width / 2.0, b.y + b.height / 2.0)
}

/// Covers: [F-T-25, S-TOOL-22] on top, opacity and borderless change the window, and the border and size come back.
#[test]
fn the_window_controller_changes_the_window() {
    let _g = exclusive();
    contract::window_controller(&WindowsPlatform);
    let window = TestWindow::open("sx controlled");
    let id = window.id();
    let extended = || window.row("Extended window styles");
    assert!(extended().contains("WS_EX_TOPMOST"));
    WindowsPlatform.set_top_most(&id, false).unwrap();
    assert!(!extended().contains("WS_EX_TOPMOST"));
    assert!(WindowsPlatform.can_set_opacity());
    WindowsPlatform.set_opacity(&id, 50).unwrap();
    assert!(extended().contains("WS_EX_LAYERED"));
    WindowsPlatform.set_opacity(&id, 100).unwrap();
    let (before, styles) = (window.listed().bounds, window.row("Window styles"));
    // Off without on changes nothing
    WindowsPlatform.set_borderless(&id, false).unwrap();
    assert_eq!(window.listed().bounds, before);
    // On, twice: the first look is the one that is remembered
    WindowsPlatform.set_borderless(&id, true).unwrap();
    WindowsPlatform.set_borderless(&id, true).unwrap();
    let displays = WindowsPlatform.list().unwrap();
    eventually("the window covers its display", || {
        displays.iter().any(|d| d.bounds == window.listed().bounds)
    });
    assert!(!window.row("Window styles").contains("WS_CAPTION"));
    // The fullscreen question is about the window in front
    if window.focused() {
        assert!(WindowsPlatform.is_fullscreen_active().unwrap());
    } else {
        skipped("the fullscreen answer (the window did not get the focus)");
    }
    WindowsPlatform.set_borderless(&id, false).unwrap();
    eventually("the window is back at its place", || {
        window.listed().bounds == before
    });
    assert_eq!(window.row("Window styles"), styles);
}

/// Covers: [F-SCR-03] bad input is refused; the wheel and a key combination reach the window with the focus.
#[test]
fn synthetic_input_reaches_the_window() {
    let _g = exclusive();
    let list = WindowsPlatform.list().unwrap();
    contract::input_synthesizer_rejects_bad_input(&WindowsPlatform, contract::center_of(&list[0]));
    assert!(matches!(
        WindowsPlatform.scroll(Point::new(-90_000.0, 0.0), 1),
        Err(PlatformError::NotFound(_))
    ));
    let window = TestWindow::open("sx input");
    // Keys go to the focus, whoever has it
    if !window.focused() {
        skipped("synthetic input (the window did not get the focus)");
        return;
    }
    let area = window.capture(true, false).bounds;
    let inside = Point::new(area.x + area.width / 2.0, area.y + area.height / 2.0);
    // A session that blocks input refuses with `Permission`
    match WindowsPlatform.scroll(inside, 2) {
        Err(PlatformError::Permission(_)) => {
            skipped("synthetic input (this session refuses it)");
            // Nothing more to check without input
            return;
        }
        other => other.unwrap(),
    }
    WindowsPlatform.scroll(inside, -1).unwrap();
    // Two units down, then one up
    assert_eq!(window.events.recv_timeout(LIMIT).unwrap(), Heard::Wheel(-240));
    assert_eq!(window.events.recv_timeout(LIMIT).unwrap(), Heard::Wheel(120));
    WindowsPlatform.key("Ctrl+Shift+Down").unwrap();
    // The two modifiers arrive before the key
    let key = loop {
        let heard = window.events.recv_timeout(LIMIT).unwrap();
        // The arrow (0x28) is the one that matters
        if matches!(heard, Heard::Key(0x28, _, _)) {
            break heard;
        }
    };
    assert_eq!(key, Heard::Key(0x28, true, true));
}

/// Covers: [F-INPUT-HOOKS-CONTRACT] the suite; a real move and click arrive, and nothing after `stop`.
#[test]
fn the_mouse_hook_hears_moves_and_buttons() {
    let _g = exclusive();
    contract::input_hooks(&WindowsPlatform);
    let window = TestWindow::open("sx hook");
    let area = window.capture(true, false).bounds;
    let at = Point::new((area.x + 90.0).floor(), (area.y + 90.0).floor());
    WindowsPlatform.set_cursor_position(at).unwrap();
    let (send, events) = channel();
    let send = Mutex::new(send);
    // Both the hook and the system audio have a `start`
    InputHooks::start(
        &WindowsPlatform,
        Box::new(move |event| {
            let _ = send.lock().unwrap().send(event);
        }),
    )
    .unwrap();
    // A session that blocks input has no events either
    if !inject(MOUSEEVENTF_MOVE, 5) {
        WindowsPlatform.stop().unwrap();
        skipped("hook events (this session refuses synthetic input)");
        // Nothing more to check without input
        return;
    }
    let first = events.recv_timeout(LIMIT).expect("a movement");
    assert!(matches!(first, MouseEvent::Move(p) if p.y == at.y), "{first:?}");
    assert!(inject(MOUSEEVENTF_MIDDLEDOWN, 0) && inject(MOUSEEVENTF_MIDDLEUP, 0));
    // The next event that is no movement
    let click = || loop {
        let event = events.recv_timeout(LIMIT).expect("a click");
        // Movements may come in between
        if !matches!(event, MouseEvent::Move(_)) {
            return event;
        }
    };
    assert!(matches!(click(), MouseEvent::Down(3, p) if p.y == at.y));
    assert!(matches!(click(), MouseEvent::Up(3, p) if p.y == at.y));
    WindowsPlatform.stop().unwrap();
    inject(MOUSEEVENTF_MOVE, -5);
    // What came before the stop may still be queued; then the dropped sink closes the channel
    while events.try_recv().is_ok() {}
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
        assert_eq!(WindowsPlatform.status(kind).unwrap(), PermissionStatus::Granted);
        assert_eq!(WindowsPlatform.request(kind).unwrap(), PermissionStatus::Granted);
    }
}

/// Covers: [F-CAP-14] the wallpaper suite: no picture is a valid answer.
#[test]
fn the_wallpaper_passes_the_contract() {
    contract::wallpaper_reader(&WindowsPlatform);
    eprintln!("wallpaper found: {}", WindowsPlatform.read().unwrap().is_some());
}

/// Covers: [F-REC-17] the DirectShow lists; a machine without devices has empty ones.
#[test]
fn media_devices_pass_the_contract() {
    within(Duration::from_secs(60), || {
        contract::media_devices(&WindowsPlatform)
    });
}

/// Covers: [F-REC-18] system audio runs at the pace of the clock, also in silence, or refuses in a way recording accepts.
#[test]
fn system_audio_follows_the_clock_or_refuses() {
    within(Duration::from_secs(60), || {
        // The machine decides whether there is sound
        let mut stream = match SystemAudio::start(&WindowsPlatform) {
            Ok(stream) => stream,
            // A machine without a sound output
            Err(error) => {
                contract::system_audio(&WindowsPlatform, None);
                skipped(&format!("the sound itself ({error})"));
                // Nothing more to check on a refusal
                return;
            }
        };
        let started = Instant::now();
        let mut buf = [0_u8; 4096];
        let mut bytes = 0;
        // One second of sound or silence
        while started.elapsed() < Duration::from_secs(1) {
            bytes += stream.read(&mut buf).unwrap();
        }
        // 192000 bytes a second: at most 300 ms behind, and never far ahead
        assert!(
            (134_400..=250_000).contains(&bytes),
            "{bytes} bytes in one second"
        );
        stream.stop().unwrap();
        stream.stop().unwrap();
        // The rest of the queue, then the end for good
        while stream.read(&mut buf).unwrap() > 0 {}
        assert_eq!(stream.read(&mut buf).unwrap(), 0);
    });
}

/// Black text on white, drawn by Windows.
fn text_picture(text: &str) -> EncodedImage {
    let mut picture = MemoryBitmap::new(700, 120).unwrap();
    picture.fill(255);
    let letters: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the context is live; the font is selected out before it is deleted
    unsafe {
        let font = CreateFontW(
            56,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            0,
            w!("Arial"),
        );
        let before = SelectObject(picture.dc(), font.into());
        assert!(TextOutW(picture.dc(), 30, 30, &letters).as_bool());
        SelectObject(picture.dc(), before);
        let _ = DeleteObject(font.into());
    }
    let image = picture.opaque().unwrap();
    EncodedImage {
        bytes: encode(image.width, image.height, &image.data).unwrap().into(),
        format: ImageFormat::Png,
    }
}

/// Covers: [F-OCR-CONTRACT, F-T-01] the suite with a picture Windows drew, its text, and bytes that are no picture.
#[test]
fn ocr_reads_drawn_text() {
    // A picture of our own, so the text is known
    within(Duration::from_secs(120), || {
        let languages = WindowsPlatform.languages().unwrap();
        // The recognizers are optional parts of Windows
        let Some(english) = languages.iter().find(|l| l.code.starts_with("en")) else {
            skipped("OCR (no English recognizer is installed)");
            return;
        };
        let picture = text_picture("Hello 12345");
        contract::ocr_engine(&WindowsPlatform, &picture, &english.code);
        let options = OcrOptions {
            language: english.code.clone(),
            ..OcrOptions::default()
        };
        let cancel = CancelToken::default();
        let result = WindowsPlatform.recognize(&picture, &options, &cancel).unwrap();
        assert_eq!(result.text.trim(), "Hello 12345");
        assert_eq!(result.confidence, None);
        let broken = EncodedImage {
            bytes: vec![1, 2, 3].into(),
            format: ImageFormat::Png,
        };
        assert!(matches!(
            WindowsPlatform.recognize(&broken, &options, &cancel),
            Err(PlatformError::Invalid(_))
        ));
    });
}

/// A fresh file name in the temp folder.
fn temp_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("sx-{}-{name}", std::process::id()))
}

/// The number of items in the Recycle Bins.
fn recycled_items() -> i64 {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..SHQUERYRBINFO::default()
    };
    // SAFETY: no path means every drive; the size of the output is set
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &raw mut info) }.unwrap();
    info.i64NumItems
}

/// Covers: [F-FS-TRASH] a file goes to the Recycle Bin, where it can be restored; a missing one is no error.
#[test]
fn a_file_goes_to_the_recycle_bin() {
    // A name with an accent, as users have
    let _g = exclusive();
    let file = temp_file("trash é.txt");
    std::fs::write(&file, b"keep me").unwrap();
    let before = recycled_items();
    let moved = file.clone();
    within(Duration::from_secs(60), move || super::move_to_trash(&moved)).unwrap();
    assert!(!file.exists(), "the file left its folder");
    assert_eq!(recycled_items(), before + 1, "it is in the Recycle Bin");
    within(Duration::from_secs(60), move || super::move_to_trash(&file)).unwrap();
}

/// Covers: [S-COM-07] bad requests and unknown printers are refused, and the PDF printer writes a document.
#[test]
fn printing_writes_a_document() {
    let image = RgbaImage {
        width: 4,
        height: 2,
        data: vec![128; 32].into(),
    };
    let settings = PrintSettings {
        printer: Some("no such printer".into()),
        copies: 1,
        landscape: true,
        fit_to_page: true,
    };
    let printer = super::GdiPrinter;
    assert!(matches!(
        printer.print(&image, &settings),
        Err(PlatformError::NotFound(_))
    ));
    let none = PrintSettings {
        copies: 0,
        ..settings.clone()
    };
    assert!(matches!(
        printer.print(&image, &none),
        Err(PlatformError::Invalid(_))
    ));
    // The PDF printer writes to a file without asking when it is told which one
    let file = temp_file("print.pdf");
    let output = wide(&file.to_string_lossy());
    let printed = within(Duration::from_secs(60), move || {
        print_to(&wide("Microsoft Print to PDF"), Some(&output), &image, &settings)
    });
    // It is an optional part of Windows
    if matches!(printed, Err(PlatformError::NotFound(_))) {
        skipped("printing (the PDF printer is not installed)");
        return;
    }
    printed.unwrap();
    eventually("the document is written", || {
        std::fs::read(&file).is_ok_and(|bytes| bytes.starts_with(b"%PDF"))
    });
    let _ = std::fs::remove_file(&file);
}

/// Covers: [S1-3] the offset is the one .NET gives.
#[test]
fn the_offset_is_what_dotnet_says() {
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "[int][TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalMinutes",
        ])
        .output()
        .unwrap();
    let minutes: i64 = String::from_utf8_lossy(&output.stdout).trim().parse().unwrap();
    assert_eq!(super::local_utc_offset_minutes(), minutes);
}
