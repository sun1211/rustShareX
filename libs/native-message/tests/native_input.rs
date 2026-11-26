//! Ported from `$TS packages/core/test/services/native-messaging-service.test.ts` (4 cases) and
//! `apps/desktop/test/native-messaging-host.test.ts` (2 cases).
use sx_native_message::{
    DecodedImage, HostIo, ImageFormat, NativeMessagingDeps, NativeMessagingOutcome as O,
    decode_image_data_url, encode_native_frame, handle_native_messaging_input, run_host,
};

/// Recording fake of the app's effects; `calls` keeps the order, like the `$TS` `calls` array.
struct Deps {
    json: Option<&'static str>,
    process_images: bool,
    download: Option<Vec<u8>>,
    calls: Vec<String>,
}

fn setup(json: Option<&'static str>) -> Deps {
    Deps {
        json,
        process_images: false,
        download: Some(vec![1, 2]),
        calls: Vec::new(),
    }
}

impl NativeMessagingDeps for Deps {
    fn read_file(&mut self, _path: &str) -> Option<Vec<u8>> {
        self.json.map(|j| j.as_bytes().to_vec())
    }
    fn delete_file(&mut self, path: &str) {
        self.calls.push(format!("delete {path}"));
    }
    fn process_images(&self) -> bool {
        self.process_images
    }
    fn upload_text(&mut self, text: &str) {
        self.calls.push(format!("text {text}"));
    }
    fn download_file(&mut self, url: &str, upload: bool) {
        self.calls.push(format!("download {url} {upload}"));
    }
    fn shorten_url(&mut self, url: &str) {
        self.calls.push(format!("shorten {url}"));
    }
    fn run_image_task(&mut self, image: DecodedImage) {
        self.calls
            .push(format!("image {:?} {}", image.format, image.bytes.len()));
    }
    fn download_bytes(&mut self, _url: &str) -> Option<Vec<u8>> {
        self.download.clone()
    }
    fn play_sound(&mut self) {
        self.calls.push("sound".to_owned());
    }
}

fn run(deps: &mut Deps) -> O {
    handle_native_messaging_input("/tmp/m.json", deps)
}

/// Covers: [F-INT-03] [FS-18-05]
#[test]
fn decodes_image_data_urls_and_rejects_the_rest() {
    // Scenario: png, jpg alias, unknown type, plain text
    assert_eq!(
        decode_image_data_url("data:image/png;base64,AQID"),
        Some(DecodedImage {
            bytes: vec![1, 2, 3],
            format: ImageFormat::Png
        })
    );
    assert_eq!(
        decode_image_data_url("data:image/jpg;base64,AQID").map(|i| i.format),
        Some(ImageFormat::Jpeg)
    );
    assert_eq!(decode_image_data_url("data:image/x-weird;base64,AQID"), None);
    assert_eq!(decode_image_data_url("hello"), None);
}

// Edge cases of the decoder: case, padding, whitespace, invalid base64, non-base64 data URLs
/// Covers: [F-INT-03]
#[test]
fn data_url_decoding_handles_case_padding_and_bad_payloads() {
    // Each row: (data URL, decoded bytes or None)
    let rows: &[(&str, Option<&[u8]>)] = &[
        ("DATA:IMAGE/PNG;BASE64,AQID", Some(&[1, 2, 3])),
        ("data:image/png;base64,AQI=", Some(&[1, 2])),
        ("data:image/png;base64,AQI", Some(&[1, 2])),
        ("data:image/png;base64,AQ", Some(&[1])),
        ("data:image/png;base64,", Some(&[])),
        ("data:image/png;base64,AQ\nID", Some(&[1, 2, 3])),
        ("data:image/png;base64,A", None),
        ("data:image/png;base64,AQ!D", None),
        ("data:image/png;base64,AQ=D", None),
        ("data:image/png,AQID", None),
        ("data:text/plain;base64,AQID", None),
    ];
    // Each URL decodes to its bytes or to nothing
    for (url, expected) in rows {
        assert_eq!(
            decode_image_data_url(url).map(|i| i.bytes),
            expected.map(<[u8]>::to_vec),
            "{url:?}"
        );
    }
}

/// Covers: [F-INT-03] [FS-18-04]
#[test]
fn every_action_runs_its_upload_and_the_temp_file_is_deleted_first() {
    // Scenario: one message per action
    let mut text = setup(Some(r#"{"Action":"UploadText","Text":"hi"}"#));
    assert_eq!(run(&mut text), O::Handled);
    assert_eq!(text.calls, ["delete /tmp/m.json", "sound", "text hi"]);
    let mut shorten = setup(Some(r#"{"Action":"ShortenURL","URL":"https://a.b"}"#));
    run(&mut shorten);
    assert_eq!(
        shorten.calls.last().map(String::as_str),
        Some("shorten https://a.b")
    );
    let mut video = setup(Some(r#"{"Action":"UploadVideo","URL":"https://a.b/v.mp4"}"#));
    run(&mut video);
    assert_eq!(
        video.calls.last().map(String::as_str),
        Some("download https://a.b/v.mp4 true")
    );
    let mut data_url = setup(Some(
        r#"{"Action":"UploadImage","URL":"data:image/png;base64,AQID"}"#,
    ));
    run(&mut data_url);
    assert_eq!(data_url.calls.last().map(String::as_str), Some("image Png 3"));
}

/// Covers: [F-INT-03] [FS-18-04]
#[test]
fn an_image_url_is_processed_or_downloaded_by_the_option_and_failures_are_ignored() {
    // Scenario: option on and off, failing download, bad data URL
    let msg = Some(r#"{"Action":"UploadImage","URL":"https://a.b/i.png"}"#);
    let mut processed = setup(msg);
    processed.process_images = true;
    assert_eq!(run(&mut processed), O::Handled);
    assert_eq!(processed.calls.last().map(String::as_str), Some("image Png 2"));
    let mut plain = setup(msg);
    run(&mut plain);
    assert_eq!(
        plain.calls.last().map(String::as_str),
        Some("download https://a.b/i.png true")
    );
    let mut failed = setup(msg);
    failed.process_images = true;
    failed.download = None;
    assert_eq!(run(&mut failed), O::Ignored);
    let mut bad = setup(Some(
        r#"{"Action":"UploadImage","URL":"data:image/zzz;base64,AA"}"#,
    ));
    assert_eq!(run(&mut bad), O::Ignored);
}

/// Covers: [F-INT-03] [FS-18-04]
#[test]
fn a_missing_file_broken_json_or_a_non_object_is_unreadable_and_an_empty_message_is_ignored() {
    // Scenario: bad inputs
    let mut missing = setup(None);
    assert_eq!(run(&mut missing), O::Unreadable);
    assert_eq!(missing.calls, ["delete /tmp/m.json"]);
    assert_eq!(run(&mut setup(Some("{nope"))), O::Unreadable);
    assert_eq!(run(&mut setup(Some("[1]"))), O::Unreadable);
    assert_eq!(run(&mut setup(Some(r#"{"Action":"UploadText"}"#))), O::Ignored);
    // Edge: an empty file is not JSON
    assert_eq!(run(&mut setup(Some(""))), O::Unreadable);
}

/// Recording fake of the host's stdout, temp file and launcher.
#[derive(Default)]
struct Host {
    written: Vec<Vec<u8>>,
    files: Vec<String>,
    launched: Vec<Vec<String>>,
}

impl HostIo for Host {
    fn write(&mut self, bytes: &[u8]) {
        self.written.push(bytes.to_vec());
    }
    fn write_temp_file(&mut self, text: &str) -> String {
        self.files.push(text.to_owned());
        "/tmp/m.json".to_owned()
    }
    fn launch(&mut self, args: &[String]) {
        self.launched.push(args.to_vec());
    }
}

/// Covers: [F-INT-03] [FS-18-05]
#[test]
fn the_host_echoes_the_message_writes_the_temp_file_and_starts_the_app() {
    // Scenario: one message split over two reads
    let frame = encode_native_frame(r#"{"Action":"UploadText","Text":"hi"}"#);
    let (head, tail) = frame.split_at(3);
    let mut host = Host::default();
    assert!(run_host([head, tail], &mut host));
    assert_eq!(host.written, [frame]);
    assert_eq!(host.files, [r#"{"Action":"UploadText","Text":"hi"}"#]);
    assert_eq!(host.launched, [["-NativeMessagingInput", "/tmp/m.json"]]);
}

/// Covers: [F-INT-03] [FS-18-05]
#[test]
fn a_zero_length_a_closed_stdin_or_an_incomplete_frame_launches_nothing() {
    // Scenario: bad inputs
    let cut = encode_native_frame("hello");
    let inputs: [Vec<Vec<u8>>; 3] = [
        vec![vec![0, 0, 0, 0]],
        vec![],
        vec![cut.get(..6).unwrap_or_default().to_vec()],
    ];
    // Each broken input must launch nothing
    for chunks in inputs {
        let mut host = Host::default();
        assert!(!run_host(chunks.clone(), &mut host), "{chunks:?}");
        assert!(host.launched.is_empty() && host.written.is_empty() && host.files.is_empty());
    }
}

/// Covers: [F-INT-03]
#[test]
fn bytes_after_the_first_frame_are_not_read() {
    // Edge: the host handles exactly one message even when a second one is already buffered
    let mut both = encode_native_frame("one");
    both.extend(encode_native_frame("two"));
    let mut host = Host::default();
    assert!(run_host([both], &mut host));
    assert_eq!(host.files, ["one"]);
}
