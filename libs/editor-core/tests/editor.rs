//! Ported from `$TS packages/core/test/editor/{effects-browser,session,editor-core}.test.ts` (pure parts only).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    missing_docs,
    clippy::missing_docs_in_private_items
)]

use proptest::prelude::*;
use std::cell::RefCell;
use sx_editor_core::{
    DefaultSavePath, EditorHistory, HistoryHost, HttpGet, HttpReply, HttpRequest, IMAGE_DOWNLOAD_TIMEOUT_MS,
    ImageDownloadResult, MAX_CANVAS_MEMENTOS, MAX_MEMENTOS, MAX_RECENT_EFFECTS, Memento, RecentFiles,
    SavePathSource, add_recent_image_file, can_submit_start_screen_url, download_editor_image,
    editor_default_save_path, is_http_url, push_recent, remove_recent, remove_recent_image_file,
    should_auto_copy, start_screen_url_from_clipboard, task_action_outcome, toggle_favorite,
};

/// A fake HTTP client: records the requests, answers with a reply or an error.
struct FakeHttp {
    reply: Result<HttpReply, String>,
    requests: RefCell<Vec<HttpRequest>>,
}

impl FakeHttp {
    fn answering(status: u16, body: &[u8]) -> Self {
        Self {
            reply: Ok(HttpReply {
                status,
                body: body.to_vec(),
            }),
            requests: RefCell::new(Vec::new()),
        }
    }
}

impl HttpGet for FakeHttp {
    fn get(&self, request: &HttpRequest) -> Result<HttpReply, String> {
        self.requests.borrow_mut().push(request.clone());
        self.reply.clone()
    }
}

/// Covers: [F-ED-02]
/// Ports: R3-16 session#4
#[test]
fn download_uses_the_sharex_user_agent_and_a_30_second_timeout() {
    let http = FakeHttp::answering(200, &[9, 9]);
    let result = download_editor_image(&http, " https://example.com/image.png ");
    assert_eq!(result, ImageDownloadResult::Ok(vec![9, 9]));
    let requests = http.requests.borrow();
    // Exactly one request, with trimmed URL and the ShareX client settings
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url, "https://example.com/image.png");
    assert_eq!(requests[0].user_agent, "ShareX");
    assert_eq!(requests[0].timeout_ms, 30_000);
    assert_eq!(IMAGE_DOWNLOAD_TIMEOUT_MS, 30_000);
    assert!(requests[0].follow_redirects);
}

/// Covers: [F-ED-02]
/// Ports: R3-16 session#5
#[test]
fn download_reports_an_invalid_url_without_any_request() {
    let http = FakeHttp::answering(200, &[1]);
    assert_eq!(
        download_editor_image(&http, "not a url"),
        ImageDownloadResult::InvalidUrl
    );
    assert_eq!(download_editor_image(&http, ""), ImageDownloadResult::InvalidUrl);
    assert!(http.requests.borrow().is_empty());
}

/// Covers: [F-ED-02]
/// Ports: R3-16 session#6
#[test]
fn download_turns_a_bad_status_and_a_network_error_into_a_message() {
    let not_found = FakeHttp::answering(404, &[]);
    assert_eq!(
        download_editor_image(&not_found, "https://a.b/c.png"),
        ImageDownloadResult::Failed("Response status code does not indicate success: 404.".to_string())
    );
    // The boundaries of the success range
    assert!(matches!(
        download_editor_image(&FakeHttp::answering(299, &[]), "https://a.b/c.png"),
        ImageDownloadResult::Ok(_)
    ));
    assert!(matches!(
        download_editor_image(&FakeHttp::answering(300, &[]), "https://a.b/c.png"),
        ImageDownloadResult::Failed(_)
    ));
    assert!(matches!(
        download_editor_image(&FakeHttp::answering(199, &[]), "https://a.b/c.png"),
        ImageDownloadResult::Failed(_)
    ));
    let failing = FakeHttp {
        reply: Err("timeout".to_string()),
        requests: RefCell::new(Vec::new()),
    };
    assert_eq!(
        download_editor_image(&failing, "https://a.b/c.png"),
        ImageDownloadResult::Failed("timeout".to_string())
    );
}

/// What the fake name source was asked: extension and picture size.
type AskedName = (String, Option<(u32, u32)>);

/// A fake naming and folder source: records what the editor asked for.
struct FakeSavePaths {
    asked: RefCell<Vec<AskedName>>,
    format: &'static str,
}

impl SavePathSource for FakeSavePaths {
    fn image_format(&self) -> String {
        self.format.to_string()
    }
    fn screenshots_folder(&self) -> String {
        "/home/me/ShareX/Screenshots/2024-03".to_string()
    }
    fn file_name(&self, extension: &str, size: Option<(u32, u32)>) -> (String, i64) {
        self.asked.borrow_mut().push((extension.to_string(), size));
        (format!("n5.{extension}"), 5)
    }
    fn join(&self, folder: &str, file: &str) -> String {
        format!("{folder}/{file}")
    }
}

/// Covers: [FS-14-02]
/// Ports: R3-16 session#11 session#12
#[test]
fn default_save_path_uses_the_folder_the_name_and_the_format_extension() {
    let png = FakeSavePaths {
        asked: RefCell::new(Vec::new()),
        format: "PNG",
    };
    assert_eq!(
        editor_default_save_path(&png, None),
        DefaultSavePath {
            path: "/home/me/ShareX/Screenshots/2024-03/n5.png".to_string(),
            auto_increment_number: 5
        }
    );
    // JPEG is written with the .jpg extension, and the picture size goes to the name pattern
    let jpeg = FakeSavePaths {
        asked: RefCell::new(Vec::new()),
        format: "JPEG",
    };
    assert_eq!(
        editor_default_save_path(&jpeg, Some((320, 200))).path,
        "/home/me/ShareX/Screenshots/2024-03/n5.jpg"
    );
    assert_eq!(jpeg.asked.borrow()[0], ("jpg".to_string(), Some((320, 200))));
    // An unknown format falls back to PNG
    let odd = FakeSavePaths {
        asked: RefCell::new(Vec::new()),
        format: "weird",
    };
    assert!(editor_default_save_path(&odd, None).path.ends_with(".png"));
}

/// Covers: [F-ED-27][FS-14-12]
/// Ports: R3-16 effects-browser#3
#[test]
fn recent_keeps_ten_newest_first_without_duplicates() {
    // Ported: eleven applications of different effects, then one again in another case
    let mut recent: Vec<String> = Vec::new();
    // Push e0..e10
    for i in 0..11 {
        recent = push_recent(&recent, &format!("e{i}"));
    }
    assert_eq!(recent.len(), MAX_RECENT_EFFECTS);
    assert_eq!(recent[0], "e10");
    assert!(!recent.contains(&"e0".to_string()));
    // Re-pushing an id in another case moves it to the front without growing the list
    assert_eq!(push_recent(&recent, "E5").len(), MAX_RECENT_EFFECTS);
    assert_eq!(push_recent(&recent, "E5")[0], "E5");
}

/// Covers: [F-ED-27][FS-14-12]
#[test]
fn remove_recent_and_toggle_favorite_ignore_case() {
    // Removal ignores the case
    let a_b = vec!["a".to_string(), "B".to_string()];
    assert_eq!(remove_recent(&a_b, "b"), vec!["a".to_string()]);
    let a = vec!["a".to_string()];
    assert_eq!(toggle_favorite(&a, "b"), vec!["a".to_string(), "b".to_string()]);
    let ab = vec!["a".to_string(), "b".to_string()];
    assert_eq!(toggle_favorite(&ab, "A"), vec!["b".to_string()]);
}

/// Covers: [F-ED-02]
/// Ports: R3-16 session#1
#[test]
fn accepts_only_absolute_http_and_https_urls() {
    assert!(is_http_url("https://example.com/image.png"));
    assert!(is_http_url("  http://example.com/a.jpg "));
    assert!(!is_http_url("ftp://example.com/a.png"));
    assert!(!is_http_url("example.com/a.png"));
    assert!(!is_http_url("file:///Users/a.png"));
    assert!(!is_http_url(""));
    // Edge: a scheme without a host and a host with spaces are refused
    assert!(!is_http_url("https://"));
    assert!(!is_http_url("http:///path"));
    assert!(!is_http_url("http://a b/c"));
}

/// Covers: [F-ED-02]
/// Ports: R3-16 session#2 session#3
#[test]
fn start_screen_url_prefill_and_submit_rule() {
    // Prefill takes only http(s) text
    assert_eq!(
        start_screen_url_from_clipboard(Some(" https://example.com/x.png\n")),
        "https://example.com/x.png"
    );
    assert_eq!(start_screen_url_from_clipboard(Some("hello")), "");
    assert_eq!(start_screen_url_from_clipboard(None), "");
    assert!(can_submit_start_screen_url("https://a.b/c.png", false));
    assert!(!can_submit_start_screen_url("   ", false));
    assert!(!can_submit_start_screen_url("https://a.b/c.png", true));
}

/// Covers: [F-ED-02][FS-14-14]
/// Ports: R3-16 session#7 session#8
#[test]
fn recent_image_files_newest_first_capped_and_removable() {
    let mut files = RecentFiles {
        files: Vec::new(),
        max: 10,
    };
    // Twelve files opened in order: the ten newest stay
    for i in 0..12 {
        files = add_recent_image_file(&files, &format!("/p/{i}.png"));
    }
    assert_eq!(files.files.len(), 10);
    assert_eq!(files.files[0], "/p/11.png");
    // Reopening an older file moves it to the top, once
    files = add_recent_image_file(&files, "/p/5.png");
    assert_eq!(
        &files.files[..2],
        &["/p/5.png".to_string(), "/p/11.png".to_string()]
    );
    assert_eq!(files.files.iter().filter(|p| *p == "/p/5.png").count(), 1);
    // A picture without a path is not remembered
    assert_eq!(add_recent_image_file(&files, "  "), files);
    // Removing an unknown path changes nothing; a known one disappears
    assert_eq!(remove_recent_image_file(&files, "/zzz.png"), files);
    assert!(
        !remove_recent_image_file(&files, "/p/5.png")
            .files
            .contains(&"/p/5.png".to_string())
    );
    // A zero cap keeps nothing
    let none = add_recent_image_file(
        &RecentFiles {
            files: Vec::new(),
            max: 0,
        },
        "/a.png",
    );
    assert!(none.files.is_empty());
}

/// Covers: [F-ED-04][FS-14-01]
/// Ports: R3-16 session#9 session#10
#[test]
fn task_action_notifies_or_closes_and_auto_copy_needs_picture() {
    // Auto-close off: notify only
    let n = task_action_outcome(false, true);
    assert_eq!((n.notify, n.close), (true, false));
    let c = task_action_outcome(true, true);
    assert_eq!((c.notify, c.close), (false, true));
    let cancelled = task_action_outcome(true, false);
    assert_eq!((cancelled.notify, cancelled.close), (false, false));
    assert!(should_auto_copy(true, true));
    assert!(!should_auto_copy(true, false));
    assert!(!should_auto_copy(false, true));
}

/// Test host: the state is a list of numbers; a canvas memento also carries "an image".
struct Host {
    /// Current annotation state
    state: Vec<u32>,
    /// Current image generation
    image: u32,
}

impl HistoryHost<(Vec<u32>, u32)> for Host {
    fn snapshot_annotations(&self, _exclude: Option<&str>) -> Memento<(Vec<u32>, u32)> {
        Memento {
            state: (self.state.clone(), self.image),
            has_image: false,
        }
    }
    fn snapshot_canvas(&self) -> Memento<(Vec<u32>, u32)> {
        Memento {
            state: (self.state.clone(), self.image),
            has_image: true,
        }
    }
    fn restore(&mut self, memento: &Memento<(Vec<u32>, u32)>) {
        self.state = memento.state.0.clone();
        // Only a canvas memento brings the picture back
        if memento.has_image {
            self.image = memento.state.1;
        }
    }
}

fn host() -> Host {
    Host {
        state: Vec::new(),
        image: 0,
    }
}

/// Covers: [F-ED-05][FS-14-04]
#[test]
fn undo_and_redo_restore_the_state_before_each_operation() {
    let mut h = host();
    let mut history = EditorHistory::new();
    // Three annotation operations, memento first like the original
    for n in 1..=3 {
        history.create_annotations_memento(&h, None);
        h.state.push(n);
    }
    history.undo(&mut h);
    assert_eq!(h.state, vec![1, 2]);
    history.redo(&mut h);
    assert_eq!(h.state, vec![1, 2, 3]);
    // A new operation forgets the redo stack
    history.undo(&mut h);
    history.create_annotations_memento(&h, None);
    assert!(!history.can_redo());
    // Undo on an empty history is a no-op
    let mut empty = EditorHistory::<(Vec<u32>, u32)>::new();
    let mut h2 = host();
    empty.undo(&mut h2);
    assert!(h2.state.is_empty() && !empty.can_undo());
}

/// Covers: [F-ED-05][FS-14-04]
#[test]
fn history_keeps_fifty_mementos_and_five_canvas_mementos() {
    let mut h = host();
    let mut history = EditorHistory::new();
    // 60 annotation mementos: only the newest 50 stay
    for n in 0..60 {
        history.create_annotations_memento(&h, None);
        h.state.push(n);
    }
    assert_eq!(history.undo_count(), MAX_MEMENTOS);
    // Seven canvas mementos: the run ends at the sixth image memento from the newest
    let mut history = EditorHistory::new();
    // Each canvas memento adds an image state
    for _ in 0..7 {
        history.create_canvas_memento(&h);
    }
    assert_eq!(history.undo_count(), MAX_CANVAS_MEMENTOS);
}

/// Covers: [F-ED-05]
#[test]
fn undoing_a_canvas_memento_restores_the_image_and_redo_returns_it() {
    // Memento first, then the destructive change
    let mut h = host();
    let mut history = EditorHistory::new();
    history.create_canvas_memento(&h);
    h.image = 9;
    history.undo(&mut h);
    assert_eq!(h.image, 0);
    history.redo(&mut h);
    assert_eq!(h.image, 9);
    history.clear();
    assert!(!history.can_undo() && !history.can_redo());
}

proptest! {
    /// Covers: [F-ED-05]
    /// Invariant: after k operations and k undos the state is the initial one; k redos restore the final one.
    #[test]
    fn undo_all_then_redo_all_round_trips(ops in proptest::collection::vec(0u32..100, 0..40)) {
        let mut h = host();
        let mut history = EditorHistory::new();
        // Apply every operation with its memento first
        for op in &ops {
            history.create_annotations_memento(&h, None);
            h.state.push(*op);
        }
        let final_state = h.state.clone();
        // Undo everything
        for _ in &ops {
            history.undo(&mut h);
        }
        prop_assert!(h.state.is_empty());
        prop_assert!(history.undo_count() <= MAX_MEMENTOS);
        // Redo everything
        for _ in &ops {
            history.redo(&mut h);
        }
        prop_assert_eq!(h.state, final_state);
    }

    /// Covers: [F-ED-27]
    /// Invariant: the recent list never exceeds the cap and never holds duplicates (case-insensitive).
    #[test]
    fn push_recent_is_bounded_and_unique(ids in proptest::collection::vec("[a-cA-C]{1,2}", 0..40)) {
        let mut recent: Vec<String> = Vec::new();
        // Push all ids
        for id in &ids {
            recent = push_recent(&recent, id);
        }
        prop_assert!(recent.len() <= MAX_RECENT_EFFECTS);
        let lower: Vec<String> = recent.iter().map(|r| r.to_lowercase()).collect();
        let mut dedup = lower.clone();
        dedup.sort();
        dedup.dedup();
        prop_assert_eq!(dedup.len(), lower.len());
    }
}
