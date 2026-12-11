//! What the clipboard text becomes (`text_action`) and where the decision reads its four switches
//! (`ClipboardTextSettings::from_task_settings`), without the queue: only the decision, with a folder check that is a
//! plain closure. Ported from: `$TS upload-tasks-service.ts` `processText` (lines 306-332) and
//! `upload-tasks-service.test.ts` "text: a URL is downloaded, shortened or shared by setting; other text is uploaded".
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sx_feature_tasks::commands::clipboard_text::{ClipboardTextSettings, TextAction, text_action};

/// The settings with exactly these switches on, in the order contents, shorten, share, index folder.
fn on(
    url_contents: bool,
    shorten_url: bool,
    share_url: bool,
    auto_index_folder: bool,
) -> ClipboardTextSettings {
    ClipboardTextSettings {
        url_contents,
        shorten_url,
        share_url,
        auto_index_folder,
    }
}

/// A folder check that finds no folder anywhere.
fn no_folder(_path: &str) -> bool {
    false
}

/// A folder check that finds a folder at every path.
fn any_folder(_path: &str) -> bool {
    true
}

/// Covers: [FS-08-03] [F-UP-13]
#[test]
// Ported: $TS processText lines 312-318: `isValidUrl(url)` then `clipboardUploadURLContents`, `clipboardUploadShortenURL`,
// `clipboardUploadShareURL` in that order; the test "text: a URL is downloaded, shortened or shared by setting".
fn a_url_takes_the_first_of_contents_shorten_and_share_that_is_on() {
    let url = "https://x.test/a.png";
    // All three on: contents wins over shorten and share.
    assert_eq!(
        text_action(url, &on(true, true, true, false), &no_folder),
        TextAction::DownloadUrl
    );
    // Contents and shorten: contents wins.
    assert_eq!(
        text_action(url, &on(true, true, false, false), &no_folder),
        TextAction::DownloadUrl
    );
    // Shorten and share (contents off): shorten wins.
    assert_eq!(
        text_action(url, &on(false, true, true, false), &no_folder),
        TextAction::ShortenUrl
    );
    // Share alone shares.
    assert_eq!(
        text_action(url, &on(false, false, true, false), &no_folder),
        TextAction::ShareUrl
    );
    // Contents alone downloads and shorten alone shortens, so each switch reaches its own action.
    assert_eq!(
        text_action(url, &on(true, false, false, false), &no_folder),
        TextAction::DownloadUrl
    );
    assert_eq!(
        text_action(url, &on(false, true, false, false), &no_folder),
        TextAction::ShortenUrl
    );
    // The URL decision wins over the folder one: with the index switch on and a folder at that path, the URL still goes first.
    assert_eq!(
        text_action(url, &on(false, true, false, true), &any_folder),
        TextAction::ShortenUrl
    );
}

/// Covers: [FS-08-03] [F-UP-13]
#[test]
// Ported: $TS processText lines 312-331: a URL with none of the three on, like any other text, goes to the folder check
// and then to `uploadText`; "not a url" with `clipboardUploadURLContents` on is a text upload.
fn a_url_with_all_switches_off_and_any_other_text_fall_through_to_the_folder_check_and_then_to_text() {
    let url = "https://x.test/a.png";
    // All off, no folder: the URL is uploaded as text.
    assert_eq!(
        text_action(url, &ClipboardTextSettings::default(), &no_folder),
        TextAction::UploadText
    );
    // All off but the index switch, and the text is a folder: the URL text is indexed (the fall-through).
    assert_eq!(
        text_action(url, &on(false, false, false, true), &any_folder),
        TextAction::IndexFolder
    );
    // Index switch on but nothing at that path: text.
    assert_eq!(
        text_action(url, &on(false, false, false, true), &no_folder),
        TextAction::UploadText
    );
    // A folder at the path with the index switch off: text.
    assert_eq!(
        text_action("/some/dir", &ClipboardTextSettings::default(), &any_folder),
        TextAction::UploadText
    );
    // Text that is not a URL ignores contents, shorten and share even when they are on.
    assert_eq!(
        text_action("not a url", &on(true, true, true, false), &no_folder),
        TextAction::UploadText
    );
    // A host without a dot is not a URL ("almost always a typo"), so shorten does not apply.
    assert_eq!(
        text_action("example", &on(false, true, false, false), &no_folder),
        TextAction::UploadText
    );
    // Text that is not a URL and sits at a folder is indexed when the switch is on.
    assert_eq!(
        text_action("/some/dir", &on(false, false, false, true), &any_folder),
        TextAction::IndexFolder
    );
}

/// Covers: [FS-08-03] [F-UP-13]
#[test]
// Ported: $TS processText line 321: `text.length <= 260` (a JavaScript length: UTF-16 code units), not characters or bytes.
fn a_folder_path_is_indexed_up_to_260_utf16_units_and_longer_is_text() {
    let index = on(false, false, false, true);
    // Exactly 260 ASCII units: still a folder path.
    let at_limit = "a".repeat(260);
    assert_eq!(
        text_action(&at_limit, &index, &any_folder),
        TextAction::IndexFolder
    );
    // 261 units: text, although the folder check would say yes.
    let over = "a".repeat(261);
    assert_eq!(text_action(&over, &index, &any_folder), TextAction::UploadText);
    // 130 emoji are 260 UTF-16 units (2 each) in 130 characters and 520 bytes: still a folder path.
    let astral_at_limit = "\u{1F600}".repeat(130);
    assert_eq!(
        text_action(&astral_at_limit, &index, &any_folder),
        TextAction::IndexFolder
    );
    // 131 emoji are 262 units but only 131 characters: the units count, so it is text.
    let astral_over = "\u{1F600}".repeat(131);
    assert_eq!(
        text_action(&astral_over, &index, &any_folder),
        TextAction::UploadText
    );
}

/// Covers: [FS-08-03] [F-UP-13]
#[test]
// Ported: $TS processText line 321: the folder check gets the untrimmed `text`, while the URL check gets `text.trim()`.
fn the_url_check_trims_the_text_and_the_folder_check_gets_it_untrimmed() {
    // Spaces around a URL do not hide it.
    assert_eq!(
        text_action("  https://x.test/b  ", &on(false, true, false, false), &no_folder),
        TextAction::ShortenUrl
    );
    // The folder check sees the text as copied, spaces included.
    let seen = std::cell::RefCell::new(String::new());
    let record = |path: &str| {
        seen.borrow_mut().push_str(path);
        true
    };
    assert_eq!(
        text_action(" /some/dir ", &on(false, false, false, true), &record),
        TextAction::IndexFolder
    );
    assert_eq!(seen.borrow().as_str(), " /some/dir ");
}

/// Covers: [FS-08-03] [F-UP-13]
#[test]
// Ported: $TS `isValidUrl` (domain/rules/urls.ts line 12): "example.com" is accepted by adding https:// first, a host
// without a dot (and not localhost) is not.
fn www_example_com_without_a_scheme_counts_as_a_url_and_a_bare_word_does_not() {
    let shorten = on(false, true, false, false);
    // No scheme, a dotted host: a URL.
    assert_eq!(
        text_action("www.example.com", &shorten, &no_folder),
        TextAction::ShortenUrl
    );
    // The same text with the switch off is text.
    assert_eq!(
        text_action("www.example.com", &ClipboardTextSettings::default(), &no_folder),
        TextAction::UploadText
    );
    // A bare word is no URL.
    assert_eq!(
        text_action("example", &shorten, &no_folder),
        TextAction::UploadText
    );
}

/// Covers: [FS-08-03] [F-UP-13]
#[test]
// Ported: $TS processText `upload?.clipboardUploadURLContents === true` (strict `=== true`): a missing member, a missing
// section or a member that is not a boolean is off; original defaults of all four are false.
fn a_missing_or_non_boolean_member_counts_as_off_and_each_member_reaches_its_own_switch() {
    let all_off = ClipboardTextSettings::default();
    // No settings at all and an empty object: all off.
    assert_eq!(ClipboardTextSettings::from_task_settings(&Value::Null), all_off);
    assert_eq!(ClipboardTextSettings::from_task_settings(&json!({})), all_off);
    // An empty section and a section of another shape: all off.
    assert_eq!(
        ClipboardTextSettings::from_task_settings(&json!({ "UploadSettings": {} })),
        all_off
    );
    assert_eq!(
        ClipboardTextSettings::from_task_settings(&json!({ "UploadSettings": "on" })),
        all_off
    );
    // Members that are not booleans (a string, a number, null, an object) are off, not "truthy".
    assert_eq!(
        ClipboardTextSettings::from_task_settings(&json!({ "UploadSettings": {
            "ClipboardUploadURLContents": "true",
            "ClipboardUploadShortenURL": 1,
            "ClipboardUploadShareURL": null,
            "ClipboardUploadAutoIndexFolder": { "x": true },
        } })),
        all_off
    );
    // Another spelling of a member is not read (the document's PascalCase is the key).
    assert_eq!(
        ClipboardTextSettings::from_task_settings(
            &json!({ "UploadSettings": { "clipboardUploadShortenURL": true } })
        ),
        all_off
    );
    // Each member sets only its own field.
    let one =
        |name: &str| ClipboardTextSettings::from_task_settings(&json!({ "UploadSettings": { name: true } }));
    assert_eq!(one("ClipboardUploadURLContents"), on(true, false, false, false));
    assert_eq!(one("ClipboardUploadShortenURL"), on(false, true, false, false));
    assert_eq!(one("ClipboardUploadShareURL"), on(false, false, true, false));
    assert_eq!(
        one("ClipboardUploadAutoIndexFolder"),
        on(false, false, false, true)
    );
    // A member set to false stays off next to one set to true.
    assert_eq!(
        ClipboardTextSettings::from_task_settings(&json!({ "UploadSettings": {
            "ClipboardUploadURLContents": false, "ClipboardUploadShareURL": true,
        } })),
        on(false, false, true, false)
    );
}
