//! The start screen (S-ED-02) and the New image dialog (S-ED-03) logic. Ported from `$TS packages/ui-dom/test/
//! editor-start-screen.test.tsx` cases that are not drawing (the screens are in `start_ui.rs`).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sx_feature_editor::host::DownloadError;
use sx_feature_editor::start::{
    NewImageDraft, StartError, StartScreen, error_for_download, error_for_file, valid_http_url,
};

/// Covers: [F-ED-02][S-ED-03]
#[test]
fn the_new_image_dialog_defaults_to_a_transparent_1920_by_1080_picture() {
    let blank = NewImageDraft::default().blank().unwrap();
    assert_eq!(
        (blank.width, blank.height, blank.background.as_str()),
        (1920.0, 1080.0, "Transparent")
    );
}

/// Covers: [F-ED-02][S-ED-03]
#[test]
fn ok_is_refused_for_a_size_outside_1_to_10000_or_a_solid_colour_that_is_not_a_colour() {
    let mut draft = NewImageDraft::default();
    // The bounds are valid, one outside is not
    for (width, ok) in [
        ("1", true),
        ("10000", true),
        ("0", false),
        ("10001", false),
        ("abc", false),
        ("", false),
        ("12.5", false),
    ] {
        draft.width = width.to_owned();
        assert_eq!(draft.blank().is_some(), ok, "width {width:?}");
    }
    draft.width = "50".to_owned();
    draft.height = "0".to_owned();
    assert!(draft.blank().is_none());
    draft.height = "20".to_owned();
    // A transparent picture ignores the colour text; a solid one needs a colour
    draft.color = "not a colour".to_owned();
    assert!(draft.blank().is_some());
    draft.solid = true;
    assert!(draft.blank().is_none());
    draft.color = "#FF336699".to_owned();
    assert_eq!(draft.blank().unwrap().background, "#FF336699");
}

/// Covers: [F-ED-02][S-ED-02]
#[test]
fn only_absolute_http_and_https_urls_are_loaded() {
    for (url, ok) in [
        ("https://example.com/image.png", true),
        ("  http://example.com/a.jpg  ", true),
        ("ftp://example.com/a.png", false),
        ("example.com/a.png", false),
        ("https://", false),
        ("https://exa mple.com", false),
        ("", false),
    ] {
        assert_eq!(valid_http_url(url), ok, "{url:?}");
    }
}

/// Covers: [F-ED-02][S-ED-02]
#[test]
fn the_url_box_prefills_from_clipboard_text_that_is_a_url_and_cancel_closes_it() {
    let mut screen = StartScreen::default();
    assert!(screen.url.is_none());
    screen.open_url_box(Some("https://example.com/a.png"));
    assert_eq!(screen.url.as_ref().unwrap().text, "https://example.com/a.png");
    // Text that is not a URL does not prefill
    screen.close_url_box();
    screen.open_url_box(Some("just some words"));
    assert_eq!(screen.url.as_ref().unwrap().text, "");
    screen.close_url_box();
    assert!(screen.url.is_none());
}

/// Covers: [F-ED-02][S-ED-02]
#[test]
fn a_bad_url_shows_its_error_without_a_request_and_failures_map_to_their_messages() {
    let mut screen = StartScreen::default();
    screen.open_url_box(None);
    screen.url.as_mut().unwrap().text = "nope".to_owned();
    assert_eq!(screen.begin_download(), None);
    assert_eq!(screen.error, Some(StartError::InvalidUrl));
    // A good URL starts a download and shows progress
    screen.url.as_mut().unwrap().text = " https://example.com/a.png ".to_owned();
    assert_eq!(
        screen.begin_download().as_deref(),
        Some("https://example.com/a.png")
    );
    assert!(screen.url.as_ref().unwrap().busy);
    // Errors of each kind
    assert_eq!(
        error_for_download(&DownloadError::InvalidUrl),
        StartError::InvalidUrl
    );
    assert_eq!(
        error_for_download(&DownloadError::NotAnImage),
        StartError::UrlNotImage
    );
    assert_eq!(
        error_for_download(&DownloadError::Failed("HTTP 404".to_owned())),
        StartError::DownloadFailed("HTTP 404".to_owned())
    );
    assert_eq!(
        error_for_file("/a.png", false),
        StartError::FileMissing("/a.png".to_owned())
    );
    assert_eq!(
        error_for_file("/a.png", true),
        StartError::FileLoadFailed("/a.png".to_owned())
    );
}

/// Covers: [F-ED-02][S-ED-02]
#[test]
fn an_error_shows_until_the_next_action_and_every_error_has_a_message_key() {
    // Set up, act, then check the result
    let mut screen = StartScreen::default();
    screen.fail(StartError::ClipboardEmpty);
    assert_eq!(screen.error, Some(StartError::ClipboardEmpty));
    screen.clear_error();
    assert!(screen.error.is_none());
    // Every error kind
    for error in [
        StartError::ClipboardFailed,
        StartError::ClipboardEmpty,
        StartError::UrlNotImage,
        StartError::InvalidUrl,
        StartError::DownloadFailed("x".to_owned()),
        StartError::FileMissing("x".to_owned()),
        StartError::FileLoadFailed("x".to_owned()),
    ] {
        assert!(error.key().starts_with("editor-start-error-"), "{error:?}");
    }
}
