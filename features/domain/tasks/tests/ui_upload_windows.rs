//! The manual upload windows, the response window, the server trust prompt and the drop window, ported from `$TS
//! packages/ui-dom/test/upload-windows.test.tsx` and `upload-entry-windows.test.tsx`. Every test names the `$TS` case.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_feature_tasks::TASKS_EN;
use sx_feature_tasks::ui::render::Draw;
use sx_feature_tasks::ui::upload_windows::{
    ClipboardAnswer, ClipboardContent, DropEvent, ResponseAnswer, ResponseSource, ResponseUiState,
    ResponseView, TextAnswer, TrustKind, TrustRequest, UrlAnswer, UrlPurpose, clipboard_summary,
    drop_opacity, format_json_text, format_xml_text, grouped, is_sensitive_header, response_view_of,
    show_clipboard_upload, show_drop, show_response, show_text_upload, show_trust_prompt, show_url_upload,
    url_check,
};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The English texts of the features a window reads.
fn i18n() -> I18n {
    let mut i18n = I18n::new();
    // The catalogs the windows draw their texts from
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("tasks", TASKS_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

fn theme() -> Theme {
    Theme::new(Mode::Dark, Accent::default_accent())
}

/// A harness that draws `body` each frame over its own state.
fn rig<S: 'static>(
    state: S,
    body: impl FnMut(&mut egui::Ui, &mut S, &Draw<'_>) + 'static,
) -> Harness<'static, (S, I18n, Theme)> {
    rig_sized(egui::vec2(560.0, 520.0), state, body)
}

/// [`rig`] in a window of `size`.
fn rig_sized<S: 'static>(
    size: egui::Vec2,
    state: S,
    body: impl FnMut(&mut egui::Ui, &mut S, &Draw<'_>) + 'static,
) -> Harness<'static, (S, I18n, Theme)> {
    // Each frame installs icons and fonts, then draws the body over the state
    let mut body = body;
    Harness::builder()
        .with_size(size)
        .with_step_dt(0.01)
        .build_ui_state(
            move |ui, (state, i18n, theme): &mut (S, I18n, Theme)| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                body(ui, state, &Draw { theme, i18n });
            },
            (state, i18n(), theme()),
        )
}

// ---------------------------------------------------------------- clipboard upload

struct Clip {
    content: ClipboardContent,
    offer: bool,
    dont: bool,
    answers: Vec<ClipboardAnswer>,
}

fn clip(content: ClipboardContent, offer: bool) -> Harness<'static, (Clip, I18n, Theme)> {
    rig(
        Clip {
            content,
            offer,
            dont: false,
            answers: Vec::new(),
        },
        |ui, c, draw| {
            let (content, offer) = (c.content.clone(), c.offer);
            let answer = show_clipboard_upload(ui, draw, &content, offer, &mut c.dont);
            c.answers.extend(answer);
        },
    )
}

/// Covers: [F-UP-07][F-UP-11][FS-08-11][S-UPL-01] each kind of content has its summary line
#[test]
fn clipboard_summaries_name_each_kind_of_content() {
    // The summary line names the kind and the size of what the clipboard holds
    let (i, t) = (i18n(), theme());
    let draw = Draw { theme: &t, i18n: &i };
    assert_eq!(
        clipboard_summary(&draw, &ClipboardContent::Text("hello".into())),
        "Clipboard content: Text, Length: 5"
    );
    assert_eq!(
        clipboard_summary(
            &draw,
            &ClipboardContent::Files(vec!["/a.txt".into(), "/b.txt".into()])
        ),
        "Clipboard content: Files, Count: 2"
    );
    assert_eq!(
        clipboard_summary(
            &draw,
            &ClipboardContent::Image {
                width: 20,
                height: 10
            }
        ),
        "Clipboard content: Image, Size: 20 × 10"
    );
    assert_eq!(
        clipboard_summary(&draw, &ClipboardContent::Empty),
        "Clipboard is empty or contains unsupported data."
    );
}

/// Covers: [F-UP-07][F-UP-11][FS-08-11][S-UPL-01] Upload and Cancel answer with the box; the text shows read-only
#[test]
fn clipboard_upload_and_cancel_return_the_box() {
    // Ticking the box and pressing Upload answers with both; Cancel answers upload false
    let mut h = clip(ClipboardContent::Text("hello".into()), true);
    h.run();
    h.get_by_label("Don't show this window again").click();
    h.run();
    h.get_by_label("Upload").click();
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    let answers = &h.state().0.answers;
    assert_eq!(
        answers,
        &[
            ClipboardAnswer {
                upload: true,
                dont_show_again: true
            },
            ClipboardAnswer {
                upload: false,
                dont_show_again: true
            }
        ]
    );
}

/// Covers: [F-UP-07][FS-08-11][S-UPL-01] the main window's box is offered only to that variant
#[test]
fn clipboard_box_is_offered_only_when_asked() {
    let mut h = clip(ClipboardContent::Files(vec!["/a.txt".into()]), false);
    h.run();
    assert!(h.query_by_label("Don't show this window again").is_none());
    // Edge: the file names are listed
    assert!(h.query_by_label("/a.txt").is_some());
}

/// Covers: [F-UP-11][S-UPL-01] an empty clipboard disables Upload
#[test]
fn an_empty_clipboard_disables_upload() {
    use egui_kittest::kittest::NodeT;
    let mut h = clip(ClipboardContent::Empty, false);
    h.run();
    assert!(h.get_by_label("Upload").accesskit_node().is_disabled());
}

// ---------------------------------------------------------------- URL windows

struct Url {
    purpose: UrlPurpose,
    value: String,
    answers: Vec<UrlAnswer>,
}

fn url(purpose: UrlPurpose, value: &str) -> Harness<'static, (Url, I18n, Theme)> {
    rig(
        Url {
            purpose,
            value: value.into(),
            answers: Vec::new(),
        },
        |ui, u, draw| {
            let answer = show_url_upload(ui, draw, u.purpose, &mut u.value);
            u.answers.extend(answer);
        },
    )
}

/// Covers: [F-UP-15][F-UP-17][S-UPL-02][S-UPL-03] http, https and ftp are supported, the rest is not; the URL is trimmed
#[test]
fn urls_are_validated_and_trimmed() {
    assert_eq!(
        url_check("  ftp://example.com/f.zip  "),
        ("ftp://example.com/f.zip".into(), true)
    );
    assert!(url_check("https://example.com/a.png").1);
    // Edge: empty and plain text are not submittable
    assert!(!url_check("").1);
    assert!(!url_check("not a url").1);
}

/// Covers: [F-UP-15][S-UPL-02] a prefilled URL submits trimmed on the button; Cancel answers nothing
#[test]
fn url_upload_submits_the_trimmed_url_and_cancel_answers_nothing() {
    // The typed URL is trimmed on Upload; Cancel answers cancel
    let mut h = url(UrlPurpose::Upload, "  ftp://example.com/f.zip  ");
    h.run();
    h.get_by_label("Upload").click();
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert_eq!(
        h.state().0.answers,
        [
            UrlAnswer::Submit("ftp://example.com/f.zip".into()),
            UrlAnswer::Cancel
        ]
    );
}

/// Covers: [F-UP-15][S-UPL-02] the error shows only for typed unsupported text and Submit stays disabled
#[test]
fn url_error_shows_only_for_typed_unsupported_text() {
    use egui_kittest::kittest::NodeT;
    let mut h = url(UrlPurpose::Upload, "");
    h.run();
    // Empty: no error, no submit
    assert!(
        h.query_by_label("Enter a valid HTTP, HTTPS, or FTP URL.")
            .is_none()
    );
    assert!(h.get_by_label("Upload").accesskit_node().is_disabled());
    h.state_mut().0.value = "not a url".into();
    h.run();
    assert!(
        h.query_by_label("Enter a valid HTTP, HTTPS, or FTP URL.")
            .is_some()
    );
    assert!(h.get_by_label("Upload").accesskit_node().is_disabled());
}

/// Types `text` into the URL field (it takes the focus first, as a click does) and presses Enter.
fn type_url_and_press_enter(h: &mut Harness<'static, (Url, I18n, Theme)>, text: &str) {
    // Focus the field and type, then press Enter and let the window answer
    h.get_by(|n| n.author_id() == Some("s-upl-url-input")).focus();
    h.get_by(|n| n.author_id() == Some("s-upl-url-input"))
        .type_text(text);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

/// Covers: [F-UP-15][S-UPL-02] Enter in the URL field submits a supported URL like Upload does
/// Ports: `$TS` `UrlUploadWindow` (`onEnter={submit}`, `submit` answers only when the URL is valid)
#[test]
fn enter_in_the_url_field_submits_a_supported_url() {
    let mut h = url(UrlPurpose::Upload, "");
    h.run();
    type_url_and_press_enter(&mut h, "https://example.com/a.png");
    assert_eq!(
        h.state().0.answers,
        [UrlAnswer::Submit("https://example.com/a.png".into())]
    );
}

/// Covers: [F-UP-15][S-UPL-02] Enter does nothing for an unsupported URL (`$TS`: "Enter does nothing")
#[test]
fn enter_in_the_url_field_does_nothing_for_an_unsupported_url() {
    let mut h = url(UrlPurpose::Upload, "");
    h.run();
    type_url_and_press_enter(&mut h, "not a url");
    assert_eq!(h.state().0.answers, []);
}

/// Covers: [F-UP-17][S-UPL-03] Shorten URL has its own texts and returns the URL on Shorten
#[test]
fn shorten_url_has_its_own_action() {
    // The shorten purpose has a Shorten button that submits the URL
    let mut h = url(UrlPurpose::Shorten, "https://example.com/very/long");
    h.run();
    h.get_by_label("Shorten").click();
    h.run();
    assert_eq!(
        h.state().0.answers,
        [UrlAnswer::Submit("https://example.com/very/long".into())]
    );
}

// ---------------------------------------------------------------- text upload

struct Text {
    value: String,
    answers: Vec<TextAnswer>,
}

fn text(value: &str) -> Harness<'static, (Text, I18n, Theme)> {
    rig(
        Text {
            value: value.into(),
            answers: Vec::new(),
        },
        |ui, t, draw| {
            let answer = show_text_upload(ui, draw, &mut t.value);
            t.answers.extend(answer);
        },
    )
}

/// Covers: [F-UP-13][S-UPL-04] the counter, the disabled Upload for empty text and the answers
#[test]
fn text_upload_counts_characters_and_answers() {
    // The count follows the text, an empty text disables Upload
    // Upload answers with the text as typed; Cancel answers cancel
    use egui_kittest::kittest::NodeT;
    let mut h = text("abc");
    h.run();
    assert!(h.query_by_label("3 character(s)").is_some());
    h.state_mut().0.value = String::new();
    h.run();
    assert!(h.get_by_label("Upload").accesskit_node().is_disabled());
    h.state_mut().0.value = "line 1\nline 2".into();
    h.run();
    assert!(h.query_by_label("13 character(s)").is_some());
    h.get_by_label("Upload").click();
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert_eq!(
        h.state().0.answers,
        [TextAnswer::Submit("line 1\nline 2".into()), TextAnswer::Cancel]
    );
}

/// Covers: [F-UP-13][S-UPL-04] the counter groups digits by thousands (English)
#[test]
fn the_counter_groups_digits() {
    assert_eq!(grouped(12_345), "12,345");
    // Edge: below a thousand, and an exact group boundary
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(1_000), "1,000");
    assert_eq!(grouped(0), "0");
}

// ---------------------------------------------------------------- response window

fn source() -> ResponseSource {
    ResponseSource {
        url: Some("https://i/a.png".into()),
        deletion_url: Some("https://i/d".into()),
        status: Some(200),
        response_url: Some("https://api/up".into()),
        response_text: Some("{\"a\":1}".into()),
        ..ResponseSource::default()
    }
}

struct Resp {
    view: ResponseView,
    state: ResponseUiState,
    answers: Vec<ResponseAnswer>,
}

fn response() -> Harness<'static, (Resp, I18n, Theme)> {
    // The window over the response of the test upload
    let view = response_view_of(&source());
    let state = ResponseUiState::new(&view);
    rig(
        Resp {
            view,
            state,
            answers: Vec::new(),
        },
        |ui, r, draw| {
            let answers = show_response(ui, draw, &r.view, &mut r.state);
            r.answers.extend(answers);
        },
    )
}

/// Covers: [F-TASK-27][S-DEST-05] only the URLs that exist show, with copy buttons; Open URL asks for the task action
#[test]
fn the_result_panel_lists_only_existing_urls() {
    // Only the URLs that exist have a copy button; Open URL answers its action
    let mut h = response();
    h.run();
    assert!(
        h.query_by_label("Inspect the URLs and response returned by the destination.")
            .is_some()
    );
    assert!(h.query_by_label("Copy deletion URL").is_some());
    assert!(h.query_by_label("Copy shortened URL").is_none());
    assert!(h.query_by_label("Copy thumbnail URL").is_none());
    h.get_by_label("Copy deletion URL").click();
    h.run();
    h.get_by_label("Open URL").click();
    h.run();
    assert_eq!(
        h.state().0.answers,
        [
            ResponseAnswer::Copy("https://i/d".into()),
            ResponseAnswer::OpenUrl
        ]
    );
}

/// Covers: [F-TASK-27][S-DEST-05] the info panel carries the status and opens the response URL; the text panel formats JSON and reports XML failing
#[test]
fn the_info_and_text_panels_work() {
    // The info panel shows the status code and offers the response URL
    // The text panel formats JSON, reports an XML failure and answers Open response URL
    let mut h = response();
    h.run();
    h.get_by_label("Response info").click();
    h.run();
    assert!(h.state().0.view.info_text.contains("Status code: 200"));
    h.get_by_label("Open response URL").click();
    h.run();
    h.get_by_label("Response text").click();
    h.run();
    h.get_by_label("JSON format").click();
    h.run();
    assert_eq!(h.state().0.state.text, "{\n  \"a\": 1\n}");
    h.get_by_label("XML format").click();
    h.run();
    assert_eq!(h.state().0.state.message, "Formatting failed.");
    assert_eq!(h.state().0.answers, [ResponseAnswer::OpenResponseUrl]);
}

/// The response window at the old picture's size (`s-dest-05`, 820 x 600), with the theme applied, drawn without the
/// panel margin a window of the app does not have.
fn old_response() -> Harness<'static, (Resp, I18n, Theme)> {
    let view = response_view_of(&source());
    let state = ResponseUiState::new(&view);
    // The harness window is the size of the old picture
    let mut h = rig_sized(
        egui::vec2(820.0, 600.0),
        Resp {
            view,
            state,
            answers: Vec::new(),
        },
        |ui, r, draw| {
            draw.theme.apply(ui.ctx());
            let room = ui.ctx().content_rect();
            let mut window = ui.new_child(egui::UiBuilder::new().max_rect(room));
            let answers = show_response(&mut window, draw, &r.view, &mut r.state);
            r.answers.extend(answers);
        },
    );
    h.run_steps(6);
    h
}

/// The rectangle of the node `id`, within 2 points of the old picture's.
fn assert_at(h: &Harness<'_, (Resp, I18n, Theme)>, id: &str, want: [f32; 4]) {
    let node = h.query_by(|n| n.author_id() == Some(id));
    let r = node.unwrap_or_else(|| panic!("no node {id}")).rect();
    let got = [r.left(), r.top(), r.right(), r.bottom()];
    // Side by side, so a failure names the whole rectangle
    let near = got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 2.0);
    assert!(near, "{id}: {got:?}, the old picture has {want:?}");
}

/// Covers: [UI-S-06-03] the window is laid out as the old one: tile and heading, the sections as a list at the left, the
/// buttons and the URL box at its right
#[test]
fn the_response_window_is_laid_out_as_the_old_picture() {
    let h = old_response();
    assert_at(&h, "s-upl-response-tile", [20.0, 18.0, 64.0, 62.0]);
    // The sections: one under the other in a column 176 wide
    assert_at(&h, "s-upl-response-nav-result", [12.0, 80.0, 188.0, 114.0]);
    assert_at(&h, "s-upl-response-nav-info", [12.0, 115.0, 188.0, 149.0]);
    assert_at(&h, "s-upl-response-nav-text", [12.0, 150.0, 188.0, 184.0]);
    // The panel: the small buttons, then the URL in a box of the panel's width
    assert_at(&h, "s-upl-response-copyurl", [224.0, 84.0, 325.0, 112.0]);
    // The node is the edit, which sits 11 points (border and 10 px padding) inside the sides of the old box [224, 148, 804, 182]
    assert_at(&h, "s-upl-response-url", [235.0, 149.0, 793.0, 181.0]);
}

/// Covers: [UI-S-06-03] the box shows the URL and keeps it: typing into it changes nothing
#[test]
fn the_url_box_of_the_response_is_read_only() {
    let mut h = old_response();
    let shown = |h: &Harness<'_, (Resp, I18n, Theme)>| {
        h.get_by(|n| n.author_id() == Some("s-upl-response-url")).value()
    };
    assert_eq!(shown(&h).as_deref(), Some("https://i/a.png"));
    // Type into the box as a user would
    h.get_by(|n| n.author_id() == Some("s-upl-response-url")).focus();
    h.get_by(|n| n.author_id() == Some("s-upl-response-url"))
        .type_text("x");
    h.run_steps(4);
    assert_eq!(shown(&h).as_deref(), Some("https://i/a.png"));
    assert_eq!(h.state().0.view.url, "https://i/a.png");
}

/// Covers: [F-TASK-27][F-UP-38][S-DEST-05] credentials in the headers are redacted; the state follows errors and responses
#[test]
fn headers_with_credentials_are_redacted() {
    let mut s = source();
    s.headers = vec![
        ("Content-Type".into(), "application/json".into()),
        ("Set-Cookie".into(), "sid=1".into()),
        ("X-Api-Key".into(), "k".into()),
        ("X-Request-Id".into(), "r".into()),
    ];
    let view = response_view_of(&s);
    assert!(view.info_text.contains("Content-Type: application/json"));
    assert!(view.info_text.contains("Set-Cookie: <redacted>"));
    assert!(view.info_text.contains("X-Api-Key: <redacted>"));
    assert!(view.info_text.contains("X-Request-Id: r"));
    assert!(!view.info_text.contains("sid=1"));
    // Edge: the names that are not credentials
    assert!(is_sensitive_header("AUTHORIZATION") && !is_sensitive_header("Server"));
    // Edge: an error wins over a response; nothing recorded is "none"
    s.errors = vec!["boom".into()];
    assert_eq!(response_view_of(&s).error, "boom");
    assert_eq!(
        format!("{:?}", response_view_of(&ResponseSource::default()).state),
        "None"
    );
}

/// Covers: [F-TASK-27][S-DEST-05] the formatters indent two spaces and refuse what is not well-formed
#[test]
fn formatters_indent_and_refuse_bad_input() {
    assert_eq!(
        format_json_text("{\"a\":[1,2]}").unwrap(),
        "{\n  \"a\": [\n    1,\n    2\n  ]\n}"
    );
    assert!(format_json_text("<a/>").is_none());
    assert_eq!(
        format_xml_text("<a><b>x</b><c/></a>").unwrap(),
        "<a>\n  <b>\n    x\n  </b>\n  <c/>\n</a>"
    );
    // Edge: a stray closing tag, an unclosed tag and text that is no markup
    assert!(format_xml_text("</a>").is_none());
    assert!(format_xml_text("<a>").is_none());
    assert!(format_xml_text("<a><b></a>").is_none());
    assert!(format_xml_text("{\"a\":1}").is_none());
}

// ---------------------------------------------------------------- trust prompt

struct Trust {
    request: TrustRequest,
    answers: Vec<bool>,
}

fn trust(request: TrustRequest) -> Harness<'static, (Trust, I18n, Theme)> {
    rig(
        Trust {
            request,
            answers: Vec::new(),
        },
        |ui, t, draw| {
            let answer = show_trust_prompt(ui, draw, &t.request);
            t.answers.extend(answer);
        },
    )
}

fn ftps() -> TrustRequest {
    TrustRequest {
        kind: TrustKind::FtpsCertificate,
        host: "ftp.example.com".into(),
        port: 990,
        fingerprint: "SHA256:BB".into(),
        pinned: Some("SHA256:AA".into()),
        subject: Some("CN=ftp.example.com".into()),
        issuer: Some("CN=CA".into()),
        valid_from: Some("Jan 1 2026".into()),
        valid_to: Some("Jan 1 2027".into()),
    }
}

/// Covers: [F-DST-022][S-NEW-10] a changed certificate shows host, port, both fingerprints and the certificate; Trust answers true
#[test]
fn a_changed_certificate_shows_its_rows_and_trust_answers_true() {
    // The changed-certificate window shows every row, then Trust answers true
    let mut h = trust(ftps());
    h.run();
    // Each expected row is on screen
    for text in [
        "The server's identity changed",
        "ftp.example.com",
        "990",
        "SHA256:BB",
        "SHA256:AA",
        "CN=ftp.example.com",
        "CN=CA",
        "Jan 1 2026 to Jan 1 2027",
    ] {
        assert!(h.query_by_label(text).is_some(), "{text}");
    }
    h.get_by_label("Trust and continue").click();
    h.run();
    assert_eq!(h.state().0.answers, [true]);
}

/// Covers: [F-DST-022][S-NEW-10] an SSH host key has no certificate rows; Cancel and Esc answer false
#[test]
fn an_ssh_host_key_has_no_certificate_rows_and_cancel_answers_false() {
    // An SSH host key shows no certificate rows; Cancel answers false
    let request = TrustRequest {
        kind: TrustKind::SshHostKey,
        host: "sftp.example.com".into(),
        port: 22,
        fingerprint: "SHA256:CC".into(),
        pinned: None,
        subject: None,
        issuer: None,
        valid_from: None,
        valid_to: None,
    };
    let mut h = trust(request);
    h.run();
    assert!(h.query_by_label("Verify the server").is_some());
    assert!(h.query_by_label("Subject").is_none() && h.query_by_label("Previously trusted").is_none());
    h.get_by_label("Cancel upload").click();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().0.answers, [false, false]);
}

// ---------------------------------------------------------------- drop window

struct Drop {
    events: Vec<DropEvent>,
}

/// Covers: [F-UP-19][FS-19-06][S-SHELL-11] the opacity follows the idle and hover settings (51/255 idle, 255/255 hover)
#[test]
fn the_opacity_follows_idle_and_hover() {
    assert!((drop_opacity(false, 51, 255) - 0.2).abs() < 1e-6);
    assert!((drop_opacity(true, 51, 255) - 1.0).abs() < 1e-6);
    // Edge: a fully transparent idle window
    assert!(drop_opacity(false, 0, 255).abs() < 1e-6);
}

/// Covers: [F-UP-19][S-SHELL-11] the window shows "Drop here"; Esc closes it; nothing dropped does nothing
#[test]
fn the_drop_window_shows_its_text_and_esc_closes() {
    // The drop window shows its text and closes on Esc
    let mut h = rig(Drop { events: Vec::new() }, |ui, d, draw| {
        let event = show_drop(ui, draw, 100, 255);
        d.events.extend(event);
    });
    h.run();
    assert!(h.query_by_label("Drop here").is_some());
    assert!(h.state().0.events.is_empty());
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().0.events, [DropEvent::Close]);
}

/// Adds `shape` to `out`, unpacking nested lists.
fn flatten(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
    // A list holds more shapes: unpack it, everything else is kept as it is
    if let egui::Shape::Vec(inner) = shape {
        inner.iter().for_each(|s| flatten(s, out));
    } else {
        out.push(shape.clone());
    }
}

/// What the drop window painted in its frame.
struct Painted {
    shapes: Vec<egui::Shape>,
}

/// The rounded rectangles among `shapes`, as (rectangle, corner radius).
fn rounded_rects(shapes: &[egui::Shape]) -> Vec<(egui::Rect, egui::CornerRadius)> {
    shapes
        .iter()
        .filter_map(|s| {
            // Only a rectangle shape carries a corner radius
            if let egui::Shape::Rect(r) = s {
                Some((r.rect, r.corner_radius))
            } else {
                None
            }
        })
        .collect()
}

/// The points of every dash (a line of the given stroke width) among `shapes`.
fn dash_points(shapes: &[egui::Shape], width: f32) -> Vec<Vec<egui::Pos2>> {
    shapes
        .iter()
        .filter_map(|s| {
            // A dash is a segment or a short path with the stroke
            if let egui::Shape::LineSegment { points, stroke } = s
                && stroke.width == width
            {
                Some(points.to_vec())
            } else if let egui::Shape::Path(p) = s
                && p.stroke.width == width
            {
                Some(p.points.clone())
            } else {
                None
            }
        })
        .collect()
}

/// The area the first painted text `text` covers.
fn text_area(shapes: &[egui::Shape], text: &str) -> Option<egui::Rect> {
    shapes.iter().find_map(|s| {
        // A text shape with exactly this text
        if let egui::Shape::Text(t) = s
            && t.galley.text() == text
        {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        } else {
            None
        }
    })
}

/// Covers: [UI-S-03-05][S-SHELL-11] the card of the old picture `s-shell-11` (150 x 150): a 22 px rounded fill over the whole window, a 2 px
/// dashed border along its edge (the dashes run from the middle of the border, 1 px in), and the glyph with "Drop here" centred as one block:
/// the text's middle is 15 px under the window's middle (24 px glyph, 6 px gap, a 16 px line).
#[test]
fn the_drop_window_is_a_rounded_dashed_card_with_the_glyph_and_the_text_centred() {
    let mut h = rig_sized(
        egui::vec2(150.0 + 16.0, 150.0 + 16.0),
        Painted { shapes: Vec::new() },
        |ui, p, draw| {
            drop(show_drop(ui, draw, 255, 255));
            // The shapes are handed over at the end of the pass, so read them before the frame ends
            let layer = ui.layer_id();
            let mut shapes = Vec::new();
            ui.ctx().graphics(|g| {
                // The window's widgets are all in the root layer
                if let Some(list) = g.get(layer) {
                    list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                }
            });
            p.shapes = shapes;
        },
    );
    h.run();
    h.run();
    let shapes = &h.state().0.shapes;
    let card = egui::Rect::from_min_size(egui::pos2(8.0, 8.0), egui::vec2(150.0, 150.0));
    // 1. The fill: one rectangle over the whole window with 22 px corners
    let fill = rounded_rects(shapes).into_iter().find(|(r, _)| *r == card);
    assert_eq!(
        fill.map(|(_, radius)| radius),
        Some(egui::CornerRadius::same(22)),
        "no 22 px rounded fill over {card:?}"
    );
    // 2. The dashes: segments 2 px wide that stay on the middle of the border (1 px inside the edge), at least 40 of them around
    let dashes = dash_points(shapes, 2.0);
    // Every point of every dash lies on or inside the middle line of the border
    for point in dashes.iter().flatten() {
        assert!(
            card.shrink(1.0).expand(0.01).contains(*point),
            "{point:?} is off the border of {card:?}"
        );
    }
    assert!(dashes.len() >= 40, "{} dashes", dashes.len());
    // 3. The text is centred across the card and its middle is 15 px under the card's middle
    let text = text_area(shapes, "Drop here").expect("no text");
    assert!((text.center().x - card.center().x).abs() < 0.6, "{text:?}");
    assert!(
        (text.center().y - (card.center().y + 15.0)).abs() < 0.6,
        "{text:?}"
    );
}
