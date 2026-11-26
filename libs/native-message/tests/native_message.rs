//! Ported from `$TS` `features/native-host.test.ts` and the native-messaging block of `cli/cli.test.ts`.
use proptest::prelude::*;
use serde_json::{Value, json};
use sx_native_message::{
    MAX_NATIVE_MESSAGE_BYTES, NativeFrame, NativeMessagingAction as A, NativeMessagingBrowser,
    NativeMessagingInput, NativeMessagingIntent as I, decode_native_frame, encode_native_frame,
    native_host_manifest, native_host_name, native_input_arguments, parse_native_message,
    plan_native_message,
};

/// Covers: [F-INT-03] [F-INT-04] [FS-18-05]
#[test]
fn a_frame_is_a_little_endian_length_plus_utf8_and_decodes_back() {
    // Scenario: ASCII and multi-byte text
    let frame = encode_native_frame("{\"a\":\"é\"}");
    assert_eq!(frame.get(..4), Some(&[10u8, 0, 0, 0][..]));
    assert_eq!(
        decode_native_frame(&frame),
        NativeFrame::Message {
            text: "{\"a\":\"é\"}".to_owned(),
            consumed: 14
        }
    );
}

/// Covers: [F-INT-03] [F-INT-04] [FS-18-05]
#[test]
fn partial_frames_wait_zero_or_huge_lengths_are_invalid_and_tails_stay_unconsumed() {
    // Scenario: truncated prefix, truncated body, zero, huge, trailing data
    let frame = encode_native_frame("hello");
    assert_eq!(
        decode_native_frame(frame.get(..2).unwrap_or_default()),
        NativeFrame::Incomplete
    );
    assert_eq!(
        decode_native_frame(frame.get(..6).unwrap_or_default()),
        NativeFrame::Incomplete
    );
    assert_eq!(decode_native_frame(&[0, 0, 0, 0]), NativeFrame::Invalid);
    let huge = u32::try_from(MAX_NATIVE_MESSAGE_BYTES + 1)
        .unwrap_or(u32::MAX)
        .to_le_bytes();
    assert_eq!(decode_native_frame(&huge), NativeFrame::Invalid);
    let mut with_tail = frame.clone();
    with_tail.extend_from_slice(&[9, 9]);
    assert!(matches!(
        decode_native_frame(&with_tail),
        NativeFrame::Message { consumed: 9, .. }
    ));
}

/// Covers: [F-INT-03] [F-INT-04] [FS-18-05]
#[test]
fn the_chrome_manifest_lists_origins_and_the_firefox_one_add_on_ids() {
    // Scenario: both browsers with the original ids
    assert_eq!(
        native_host_manifest(
            NativeMessagingBrowser::Chrome,
            "host.exe",
            &["nlkoigbdolhchiicbonbihbphgamnaoc"]
        ),
        json!({
            "name": "com.getsharex.sharex", "description": "ShareX", "path": "host.exe", "type": "stdio",
            "allowed_origins": ["chrome-extension://nlkoigbdolhchiicbonbihbphgamnaoc/"],
        })
    );
    assert_eq!(
        native_host_manifest(
            NativeMessagingBrowser::Firefox,
            "host.exe",
            &["firefox@getsharex.com"]
        ),
        json!({
            "name": "ShareX", "description": "ShareX", "path": "host.exe", "type": "stdio",
            "allowed_extensions": ["firefox@getsharex.com"],
        })
    );
    assert_eq!(
        [
            native_host_name(NativeMessagingBrowser::Chrome),
            native_host_name(NativeMessagingBrowser::Firefox)
        ],
        ["com.getsharex.sharex", "ShareX"]
    );
    assert_eq!(
        native_input_arguments("/t/m.json"),
        ["-NativeMessagingInput", "/t/m.json"]
    );
}

fn input(action: A, url: Option<&str>, text: Option<&str>) -> NativeMessagingInput {
    NativeMessagingInput {
        action,
        url: url.map(str::to_owned),
        text: text.map(str::to_owned),
    }
}

/// Covers: [FS-18-04]
#[test]
fn validates_the_message() {
    // Scenario: known action in any case, empty text dropped, unknown action, non-objects, wrong types
    assert_eq!(
        parse_native_message(&json!({"Action": "uploadimage", "URL": "https://x/y.png", "Text": ""})),
        Some(input(A::UploadImage, Some("https://x/y.png"), None))
    );
    assert_eq!(
        parse_native_message(&json!({"Action": "Bogus", "Text": "t"})).map(|m| m.action),
        Some(A::None)
    );
    assert_eq!(parse_native_message(&json!("x")), None);
    assert_eq!(parse_native_message(&json!([])), None);
    assert_eq!(parse_native_message(&Value::Null), None);
    assert_eq!(
        parse_native_message(&json!({"URL": 5})),
        Some(input(A::None, None, None))
    );
    assert_eq!(
        parse_native_message(&json!({"Action": "ShortenURL"})).map(|m| m.action),
        Some(A::ShortenUrl)
    );
}

/// Covers: [FS-18-04]
#[test]
fn plans_every_action() {
    // Scenario: the 11 rows of the original table (action, url, text, process-images → intent)
    let url = |s: &str| s.to_owned();
    let rows: Vec<(NativeMessagingInput, bool, I)> = vec![
        (
            input(A::UploadImage, Some("data:image/png;base64,AAA"), None),
            false,
            I::UploadImageDataUrl {
                data_url: url("data:image/png;base64,AAA"),
            },
        ),
        (
            input(A::UploadImage, Some("https://x/i.png"), None),
            true,
            I::UploadImageUrl {
                url: url("https://x/i.png"),
                process_image: true,
            },
        ),
        (
            input(A::UploadImage, Some("https://x/i.png"), None),
            false,
            I::DownloadAndUpload {
                url: url("https://x/i.png"),
            },
        ),
        (
            input(A::UploadVideo, Some("https://x/v.mp4"), None),
            false,
            I::DownloadAndUpload {
                url: url("https://x/v.mp4"),
            },
        ),
        (
            input(A::UploadAudio, Some("https://x/a.mp3"), None),
            false,
            I::DownloadAndUpload {
                url: url("https://x/a.mp3"),
            },
        ),
        (
            input(A::UploadText, None, Some("hi")),
            false,
            I::UploadText { text: url("hi") },
        ),
        (
            input(A::ShortenUrl, Some("https://long"), None),
            false,
            I::ShortenUrl {
                url: url("https://long"),
            },
        ),
        (
            input(A::None, Some("https://x/f"), Some("t")),
            false,
            I::DownloadAndUpload {
                url: url("https://x/f"),
            },
        ),
        (
            input(A::None, None, Some("t")),
            false,
            I::UploadText { text: url("t") },
        ),
        (input(A::None, None, None), false, I::Ignore),
        (input(A::UploadText, None, None), false, I::Ignore),
    ];
    // Every action plans its intent
    for (message, process, expected) in rows {
        assert_eq!(plan_native_message(&message, process), expected);
    }
    // Edge: media and shorten actions without a URL do nothing
    for action in [A::UploadImage, A::UploadVideo, A::UploadAudio, A::ShortenUrl] {
        assert_eq!(
            plan_native_message(&input(action, None, Some("t")), true),
            I::Ignore
        );
    }
}

proptest! {
    /// Covers: [FS-18-05]
    #[test]
    fn decoding_arbitrary_bytes_never_panics_and_never_over_consumes(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        // Scenario: any prefix is incomplete, invalid or a message that fits inside the input
        if let NativeFrame::Message { consumed, .. } = decode_native_frame(&bytes) {
            prop_assert!(consumed <= bytes.len());
        }
    }

    /// Covers: [FS-18-05]
    #[test]
    fn encode_then_decode_round_trips(text in "\\PC{1,40}") {
        // Scenario: any non-empty text survives framing
        prop_assert_eq!(
            decode_native_frame(&encode_native_frame(&text)),
            NativeFrame::Message { consumed: text.len() + 4, text }
        );
    }
}
