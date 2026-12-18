//! R1-11 acceptance: every fake passes its contract suite, `FixtureScreenCapturer` crops pixel-exact on the mixed-DPI
//! layout, and the failure paths (denied, cancelled, unknown, conflict, mismatch) behave as the traits document.

use crate::bundle::Platform;
use crate::capture::{DisplayCaptureRequest, ScreenCapturer};
use crate::contract;
use crate::displays::Displays;
use crate::error::PlatformError;
use crate::fake::FakePaths;
use crate::fake::{
    Exchange, FakeGlobalHotkeys, FakeRedirectReceiver, FakeRemoteServers, FixtureScreenCapturer,
    MemoryFileSystem, MemoryHistoryDb, MemorySecureStore, RecordingClipboard, ReplayHttpClient,
};
use crate::history_db::{HistoryDb, HistoryFilter, HistoryItem};
use crate::input::{GlobalHotkeys, HotkeyStatus};
use crate::net::{
    HttpClient, HttpOptions, HttpRequest, OAuthCallback, OAuthRedirectReceiver, SftpAccount, SftpClient,
};
use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::cancel::{CancelSource, CancelToken};

fn fixture(name: &str) -> FixtureScreenCapturer {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name);
    FixtureScreenCapturer::from_folder(&dir).unwrap()
}

/// The pixel the fixture generator wrote at virtual (vx, vy) of display `index`.
fn expected(vx: i64, vy: i64, index: u8) -> [u8; 3] {
    [((vx * 3) & 255) as u8, ((vy * 5) & 255) as u8, 100 * index + 50]
}

#[test]
fn clipboard_secure_store_history_and_http_fakes_pass_their_contracts() {
    // Shared contract checks run against each in-memory fake.
    contract::clipboard(&RecordingClipboard::new());
    contract::secure_store(&MemorySecureStore::new());
    contract::history_db(&MemoryHistoryDb::new());
    let http = ReplayHttpClient::new(vec![
        Exchange::ok("GET", "https://h/ok", 200, b"ok"),
        Exchange::ok("GET", "https://h/missing", 404, b"no"),
        Exchange::ok("POST", "https://h/echo", 200, b""),
    ]);
    contract::http_client(&http, "https://h/ok", "https://h/missing", "https://h/echo");
    assert!(http.unused().is_empty());
}

#[test]
fn mixed_dpi_capture_is_pixel_exact_per_display() {
    let cap = fixture("two-mixed-dpi");
    let frames = cap
        .capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default())
        .unwrap();
    assert_eq!(frames.len(), 2);
    // Display 2 sits at x=400 with scale 2; its picture is bounds-sized and each pixel follows the formula.
    let f = &frames[1];
    assert_eq!((f.bounds.x, f.bounds.y, f.scale_factor), (400.0, 0.0, 2.0));
    assert_eq!((f.image.width, f.image.height), (600, 400));
    // Sample corners and interior points of display 2.
    for (lx, ly) in [(0u32, 0u32), (17, 3), (599, 399), (300, 200)] {
        let at = ((ly * f.image.width + lx) * 4) as usize;
        let want = expected(400 + i64::from(lx), i64::from(ly), 1);
        assert_eq!(&f.image.data[at..at + 3], &want, "pixel ({lx},{ly}) of display 2");
        assert_eq!(f.image.data[at + 3], 255, "opaque");
    }
    // Display 1 starts at the origin.
    let g = &frames[0];
    let at = ((10 * g.image.width + 20) * 4) as usize;
    assert_eq!(&g.image.data[at..at + 3], &expected(20, 10, 0));
}

#[test]
fn negative_origin_layout_keeps_negative_bounds() {
    // The layout must report at least one display left of the origin.
    let cap = fixture("negative-origin");
    let displays = cap.list().unwrap();
    assert!(
        displays.iter().any(|d| d.bounds.x < 0.0),
        "a display has a negative origin"
    );
    let frames = cap
        .capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default())
        .unwrap();
    assert!(frames.iter().any(|f| f.bounds.x < 0.0));
}

#[test]
fn capture_failure_paths() {
    let cap = fixture("single");
    // One display by id.
    let one = DisplayCaptureRequest {
        display_ids: Some(vec!["1".into()]),
        ..DisplayCaptureRequest::default()
    };
    assert_eq!(
        cap.capture_displays(&one, &CancelToken::default()).unwrap().len(),
        1
    );
    // Unknown display.
    let bad = DisplayCaptureRequest {
        display_ids: Some(vec!["nope".into()]),
        ..DisplayCaptureRequest::default()
    };
    assert!(matches!(
        cap.capture_displays(&bad, &CancelToken::default()),
        Err(PlatformError::NotFound(_))
    ));
    // Cancelled.
    let token = CancelToken::default();
    token.cancel();
    assert_eq!(
        cap.capture_displays(&one, &token).unwrap_err(),
        PlatformError::Cancelled
    );
    // Denied permission.
    cap.set_screen_denied(true);
    assert!(matches!(
        cap.capture_displays(&one, &CancelToken::default()),
        Err(PlatformError::Permission(_))
    ));
    // A layout notification reaches the sink.
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h = hits.clone();
    cap.set_change_sink(Box::new(move || {
        h.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }))
    .unwrap();
    cap.notify_layout_changed();
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn missing_fixture_folder_is_an_error() {
    assert!(FixtureScreenCapturer::from_folder(std::path::Path::new("/definitely/not/here")).is_err());
}

#[test]
fn replay_http_reports_mismatch_and_unexpected_requests() {
    let http = ReplayHttpClient::new(vec![Exchange::ok("GET", "https://h/a", 200, b"")]);
    let req = |m: &str, u: &str| HttpRequest {
        method: m.into(),
        url: u.into(),
        ..HttpRequest::default()
    };
    let err = http
        .request(&req("GET", "https://h/b"), &HttpOptions::default())
        .unwrap_err();
    assert!(
        matches!(&err, PlatformError::Invalid(m) if m.contains("request mismatch")),
        "{err:?}"
    );
    // The queue is empty now.
    let err = http
        .request(&req("GET", "https://h/a"), &HttpOptions::default())
        .unwrap_err();
    assert!(
        matches!(&err, PlatformError::Invalid(m) if m.contains("unexpected request")),
        "{err:?}"
    );
    // Relative URLs are rejected.
    assert!(http.request(&req("GET", "/a"), &HttpOptions::default()).is_err());
}

#[test]
fn hotkey_conflict_and_status() {
    let keys = FakeGlobalHotkeys::new();
    keys.occupy("Ctrl+Shift+S");
    // Another application owns it: the registration fails and the status says so.
    assert!(keys.register("shot", "Ctrl+Shift+S").is_err());
    assert_eq!(keys.status("shot"), HotkeyStatus::Conflict);
    keys.register("ok", "Ctrl+Alt+K").unwrap();
    assert_eq!(keys.status("ok"), HotkeyStatus::Registered);
    // A second id on the same combination is AlreadyExists.
    assert!(matches!(
        keys.register("dup", "Ctrl+Alt+K"),
        Err(PlatformError::AlreadyExists(_))
    ));
    keys.unregister("ok").unwrap();
    assert_eq!(keys.status("ok"), HotkeyStatus::Unregistered);
}

/// Covers: [R5-17] the e2e control hooks list the registered accelerators as registered and press one by its text.
#[test]
fn hotkeys_list_their_accelerators_and_press_by_text() {
    let keys = FakeGlobalHotkeys::new();
    let pressed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let seen = std::sync::Arc::clone(&pressed);
    keys.set_sink(Box::new(move |id| seen.lock().unwrap().push(id.to_owned())))
        .unwrap();
    keys.register("workflow:0", "Control+Alt+1").unwrap();
    keys.register("workflow:1", "Shift+Super+M").unwrap();
    // The text comes back as it was registered, in id order
    assert_eq!(keys.accelerators(), ["Control+Alt+1", "Shift+Super+M"]);
    // A press by text (any case) reaches the sink with the id it was registered under
    assert!(keys.press_accelerator("control+alt+1"));
    assert_eq!(*pressed.lock().unwrap(), ["workflow:0"]);
    // An accelerator nobody registered is not pressed
    assert!(!keys.press_accelerator("Control+Alt+9"));
    // An unregistered one disappears from the list
    keys.unregister("workflow:0").unwrap();
    assert_eq!(keys.accelerators(), ["Shift+Super+M"]);
}

#[test]
fn sftp_host_key_is_trusted_on_first_use_then_pinned() {
    let servers = FakeRemoteServers::new();
    servers.add_server("h", "pw", "key-A");
    let account = SftpAccount {
        host: "h".into(),
        port: 22,
        username: "u".into(),
        password: Some("pw".into()),
        private_key_path: None,
        passphrase: None,
    };
    let cancel = CancelToken::default();
    assert!(SftpClient::connect(&servers, &account, &cancel).is_ok());
    // The same key again is fine; a different key is refused.
    assert!(SftpClient::connect(&servers, &account, &cancel).is_ok());
    servers.set_host_key("h", "key-B");
    assert!(matches!(
        SftpClient::connect(&servers, &account, &cancel),
        Err(PlatformError::Permission(_))
    ));
    // A wrong password is refused too.
    servers.set_host_key("h", "key-A");
    let bad = SftpAccount {
        password: Some("x".into()),
        ..account
    };
    assert!(matches!(
        SftpClient::connect(&servers, &bad, &cancel),
        Err(PlatformError::Permission(_))
    ));
}

#[test]
fn oauth_state_mismatch_is_rejected_and_match_is_delivered() {
    let receiver = FakeRedirectReceiver::new();
    let mut listener = receiver.start().unwrap();
    assert!(listener.redirect_uri().starts_with("http://127.0.0.1:"));
    let cb = |state: &str| OAuthCallback {
        code: Some("c".into()),
        state: state.into(),
        ..OAuthCallback::default()
    };
    // A foreign state is the CSRF case.
    assert!(receiver.deliver(cb("evil")));
    assert!(matches!(
        listener.wait_for_callback("good", &CancelToken::default()),
        Err(PlatformError::Permission(_))
    ));
    // The matching state comes through.
    assert!(receiver.deliver(cb("good")));
    assert_eq!(
        listener
            .wait_for_callback("good", &CancelToken::default())
            .unwrap()
            .code
            .as_deref(),
        Some("c")
    );
    // A cancelled wait returns Cancelled instead of blocking.
    let token = CancelToken::default();
    token.cancel();
    assert_eq!(
        listener.wait_for_callback("good", &token).unwrap_err(),
        PlatformError::Cancelled
    );
}

#[test]
fn history_search_in_tags_and_favourites() {
    // A tagged item plus a favourite item sharing the same tag value.
    let db = MemoryHistoryDb::new();
    let mut tagged = HistoryItem {
        file_name: "a.png".into(),
        date_time: "2024-01-01T00:00:00".into(),
        item_type: "Image".into(),
        ..HistoryItem::default()
    };
    tagged.tags.insert("project".into(), Some("Apollo".into()));
    let fav_id = {
        let mut fav = tagged.clone();
        fav.file_name = "fav.png".into();
        fav.tags.insert(crate::history_db::FAVORITE_TAG.into(), None);
        db.add(&fav).unwrap()
    };
    db.add(&tagged).unwrap();
    let search = |in_tags| {
        db.query(&HistoryFilter {
            filename: "apollo".into(),
            search_in_tags: in_tags,
            ..HistoryFilter::default()
        })
        .unwrap()
        .len()
    };
    assert_eq!(search(true), 2, "the tag value matches");
    assert_eq!(search(false), 0, "without the flag only file names are searched");
    // Favourites short-circuit every other filter.
    let favs = db
        .query(&HistoryFilter {
            filter_favorites: true,
            filename: "zzz".into(),
            ..HistoryFilter::default()
        })
        .unwrap();
    assert_eq!(favs.iter().map(|r| r.id).collect::<Vec<_>>(), vec![fav_id]);
}

#[test]
fn unsupported_platform_answers_unsupported_everywhere() {
    // Every service of the unsupported platform must refuse with Unsupported.
    let p = Platform::unsupported(Arc::new(MemoryFileSystem::new()), Arc::new(FakePaths::new("/r")));
    assert!(matches!(
        p.clipboard.read_text(),
        Err(PlatformError::Unsupported(_))
    ));
    assert!(matches!(
        p.secure_store.get("k"),
        Err(PlatformError::Unsupported(_))
    ));
    assert!(matches!(p.displays.list(), Err(PlatformError::Unsupported(_))));
    assert!(p.capturer.supports().is_empty());
    assert_eq!(p.paths.temp(), PathBuf::from("/r/temp"));
}

/// Covers: [F-CAP-06] the R5-02/R5-03 contract suites accept the fakes, so the same suites mean something when they run
/// against the real macOS implementation.
#[test]
fn capture_window_cursor_and_input_suites_accept_the_fakes() {
    use crate::fake::{FakeCursorAndWallpaper, FakeInputSynthesizer, ScriptedWindowInspector};
    use crate::windows::WindowInfo;
    let cap = fixture("two-mixed-dpi");
    let list = contract::displays(&cap);
    contract::screen_capturer(&cap, &list);
    contract::max_pixels_limits_the_frame(&cap, &list);
    // Windows: one top-level window on the first display
    let win = ScriptedWindowInspector::new();
    win.set_windows(
        vec![WindowInfo {
            id: "w1".into(),
            title: "t".into(),
            process_name: "p".into(),
            bounds: sx_geometry::Rect::new(10.0, 10.0, 100.0, 80.0),
            is_minimized: false,
            is_maximized: false,
            parent_id: None,
        }],
        Some("w1"),
    );
    contract::window_inspector(&win);
    contract::window_controller(&win);
    // Cursor and wallpaper: unset gives None, which the suites accept
    let cw = FakeCursorAndWallpaper::new();
    contract::cursor_source(&cw, &list);
    contract::wallpaper_reader(&cw);
    contract::input_synthesizer_rejects_bad_input(
        &FakeInputSynthesizer::new(),
        contract::center_of(&list[0]),
    );
}
