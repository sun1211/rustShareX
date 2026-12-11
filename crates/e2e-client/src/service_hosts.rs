//! The steps the `destination-*` host suites share (`$TS` `destination-image-hosts`, `-text-hosts`, `-file-hosts`,
//! `-hosted-files`, `-cloud-files` and `-account-files`): a service is picked as the destination, one upload runs through
//! the real engine to the mock host (`mockProviders` sends a service host there as `/__host/<host><path>`), and the case
//! reads what reached the host: the request by its path, an argument in the query or the multipart form, the calls of a
//! multi-call protocol in order, and the link the service answered on the clipboard.
//!
//! Original: none. Ported from: `$TS` `apps/desktop/e2e/destination-*.test.ts` (their `hasArg`, `closePipelineWindows`
//! and sequence loops) and `support/pipeline.ts` (`multipartFileName`).

use crate::client::Client;
use crate::harness::{trigger_job, wait_for};
use crate::mock_http::{MockReply, MockServer, Received};
use crate::pipeline::{close_pipeline_windows, dismiss_questions, read_clipboard};
use crate::session::{FileSession, Session, SessionOptions, run_test};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a case waits for the request it expects at the service host (`$TS` `waitFor(…, 15_000, …)`).
const REQUEST_WAIT: Duration = Duration::from_secs(15);

/// `AfterUploadTasks::CopyURLToClipboard`, the bit `tasks.configure_upload` takes (`$TS` `afterUploadJob: "CopyURLToClipboard"`).
const COPY_URL_TO_CLIPBOARD: u32 = 1 << 3;

/// The options of a destination suite's app launch (`$TS` `useSession({ layout: "single", mockProviders: true })`): the
/// one-display fake screen and provider hosts answering from the mock host. `app` is the path of the built binary, which
/// only the test crate knows (`env!("CARGO_BIN_EXE_sharex-desktop")`).
pub fn options(app: &str) -> Result<SessionOptions, String> {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .map_err(|e| format!("the one-display fixture folder: {e}"))?;
    Ok(SessionOptions {
        app: app.into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        mock_providers: true,
        ..SessionOptions::default()
    })
}

/// Runs one case on the file's app (launched with [`options`] on first use) and then ends what it left open (`$TS`
/// `afterEach(() => closePipelineWindows(app))`): a failed case can leave a question window, and the next case's reset would
/// wait for it.
pub fn run_case(
    slot: &'static FileSession,
    app: &str,
    file: &str,
    case: &str,
    body: impl FnOnce(&mut Session) -> Result<(), String>,
) -> Result<(), String> {
    run_test(slot, &options(app)?, file, case, |s| {
        let outcome = body(s);
        // A question left open ends first, then the tasks that waited at it
        dismiss_questions(&mut s.client);
        let _ = close_pipeline_windows(&mut s.client);
        outcome
    })
}

/// Sets members of the application settings (`$TS` `patchSettings(app, "application", …)`): one `settings.set` per
/// `(path, value)`, the path in the document's own spelling (`DefaultTaskSettings.FileDestination`, `DisableUpload`, …).
pub fn set_application(client: &mut Client, members: &[(&str, Value)]) -> Result<(), String> {
    // Each member is its own edit
    for (path, value) in members {
        trigger_job(
            client,
            "settings.set",
            json!({ "section": "application", "path": path, "value": value }),
        )?;
    }
    Ok(())
}

/// The link of a finished upload is copied (`$TS` `afterUploadJob: "CopyURLToClipboard"`).
pub fn copy_link_after_upload(client: &mut Client) -> Result<(), String> {
    trigger_job(
        client,
        "tasks.configure_upload",
        json!({ "afterUpload": COPY_URL_TO_CLIPBOARD }),
    )
    .map(|_| ())
}

/// A small binary file `report.bin` in `<personal>/e2e-input` (`$TS` `beforeEach` of the file suites: a text file would go
/// to the text destination).
pub fn write_input_file(personal_folder: &Path) -> Result<PathBuf, String> {
    // The folder of the inputs, created on first use
    let folder = personal_folder.join("e2e-input");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // The file's name is what the service receives, and its link ends with it
    let file = folder.join("report.bin");
    std::fs::write(&file, "file body").map_err(|e| e.to_string())?;
    Ok(file)
}

/// A scripted answer: HTTP 200 with this body (`$TS` `{ body }`).
pub fn body_reply(body: &str) -> MockReply {
    status_reply(200, body)
}

/// A scripted answer with this status and body (`$TS` `{ status, body }`).
pub fn status_reply(status: u16, body: &str) -> MockReply {
    MockReply {
        status,
        body: body.as_bytes().to_vec(),
        ..MockReply::default()
    }
}

/// A scripted answer with this body and one extra header (`$TS` `{ body, headers }`).
pub fn header_reply(body: &str, name: &str, value: &str) -> MockReply {
    MockReply {
        headers: vec![(name.to_owned(), value.to_owned())],
        ..body_reply(body)
    }
}

/// The first request whose path (with query) starts with `path`, `None` until one arrived.
pub fn request_to(server: &MockServer, path: &str) -> Option<Received> {
    server.received().into_iter().find(|r| r.url.starts_with(path))
}

/// Waits for the first request to `path` (`$TS` `waitFor(() => received.find(startsWith(path)), 15_000, "request to …")`).
pub fn wait_for_request(server: &MockServer, path: &str) -> Result<Received, String> {
    wait_for(REQUEST_WAIT, &format!("request to {path}"), || {
        request_to(server, path)
    })
    .map_err(|e| format!("{e}; the host received {:?}", received_lines(server)))
}

/// `METHOD url` of every request the host received so far (the evidence a failed case prints).
pub fn received_lines(server: &MockServer) -> Vec<String> {
    server
        .received()
        .iter()
        .map(|r| format!("{} {}", r.method, r.url))
        .collect()
}

/// The value of header `name` (lower case) of a request, empty when it has none (`$TS` `String(request.headers[name])`).
pub fn header_of<'a>(request: &'a Received, name: &str) -> &'a str {
    request.headers.get(name).map_or("", String::as_str)
}

/// The file name of the first multipart part of a body: the text inside `filename="…"` (`$TS` `multipartFileName`).
pub fn multipart_file_name(body: &[u8]) -> Option<String> {
    let text = latin1(body);
    let after = text.split_once("filename=\"")?.1;
    // The name ends at the next quote
    Some(after.split_once('"')?.0.to_owned())
}

/// The bytes as text, one character per byte (`$TS` `body.toString("latin1")`).
pub fn latin1(body: &[u8]) -> String {
    body.iter().map(|&b| char::from(b)).collect()
}

/// Whether `part` (`name=value`, or a bare fragment such as a part header) is in the request: `name=value` as a query
/// parameter or as a multipart form field; a fragment without a value or with a quote is looked for in the body as it is
/// (`$TS` `hasArg` of `destination-file-hosts`, which the image suite's `contains` loop is the same as).
pub fn has_arg(url: &str, body: &[u8], part: &str) -> bool {
    let text = String::from_utf8_lossy(body);
    let mut halves = part.split('=');
    let name = halves.next().unwrap_or_default();
    // A fragment without a value (a part header) is looked for as it is
    let Some(value) = halves.next() else {
        return text.contains(part);
    };
    // A fragment with a quote too
    if part.contains('"') {
        return text.contains(part);
    }
    decode_uri_component(url).contains(part) || text.contains(&format!("name=\"{name}\"\r\n\r\n{value}"))
}

/// The request as the text cases search it (`$TS` `decodeURIComponent(`${url}${body}`.replace(/\+/g, " "))`): form bodies are
/// URL-encoded with `+` for a space, so the plus signs turn to spaces first and the percent escapes are decoded after.
pub fn decoded_request(request: &Received) -> String {
    let joined = format!("{}{}", request.url, String::from_utf8_lossy(&request.body));
    decode_uri_component(&joined.replace('+', " "))
}

/// `decodeURIComponent`: `%XX` escapes become their bytes (read as UTF-8), everything else stays, a malformed escape too.
pub fn decode_uri_component(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    // One step per input byte; an escape consumes three
    while let Some(&byte) = bytes.get(i) {
        // The two hex digits after a `%`, when they are there
        let escaped = (byte == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        // A valid escape is its byte; anything else stays as it is
        if let Some(decoded) = escaped {
            out.push(decoded);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `Date.prototype.toISOString` of a Unix time: `YYYY-MM-DDTHH:MM:SS.000Z` (Howard Hinnant's civil-from-days).
pub fn iso8601(unix_seconds: u64) -> String {
    let (days, rest) = (unix_seconds / 86_400, unix_seconds % 86_400);
    // Days since 1970-01-01 to a March-based civil date
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    // March-based months: January and February belong to the next civil year
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.000Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The moment an hour from now as `toISOString` writes it: the `ExpireDate` of a token that is valid for an hour (`$TS`
/// `new Date(Date.now() + 3_600_000).toISOString()`).
pub fn in_one_hour() -> String {
    // Seconds since the epoch; a clock before 1970 counts as the epoch
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    iso8601(now + 3600)
}

/// One call a service must receive: `METHOD /path-prefix`, and a header it must carry with a part of its value.
pub struct Call {
    /// `METHOD /path-prefix` of the call at the mock host (`POST /__host/api.box.com/…`).
    pub call: &'static str,
    /// A header (lower case name) and a substring of its value.
    pub header: Option<(&'static str, &'static str)>,
}

/// A call without a credential to check.
pub const fn call(call: &'static str) -> Call {
    Call { call, header: None }
}

/// A call whose request must carry `name` (lower case) with `value` inside (`$TS` `{ call, header: [name, value] }`).
pub const fn call_with(call: &'static str, name: &'static str, value: &'static str) -> Call {
    Call {
        call,
        header: Some((name, value)),
    }
}

/// Checks the protocol of a multi-call service: every call arrived after the one before it, and carries its credential (`$TS`
/// loop `findIndex((r, i) => i >= from && method && startsWith(path))` then `expect(headers[name]).toContain(value)`).
pub fn check_sequence(server: &MockServer, steps: &[Call]) -> Result<(), String> {
    let received = server.received();
    let mut from = 0;
    // Each expected call must come after the previous one
    for step in steps {
        let (method, path) = step
            .call
            .split_once(' ')
            .ok_or_else(|| format!("`{}` is not `METHOD /path`", step.call))?;
        let at = received
            .iter()
            .enumerate()
            .position(|(i, r)| i >= from && r.method == method && r.url.starts_with(path))
            .ok_or_else(|| {
                format!(
                    "no `{}` after request {from}; the host received {:?}",
                    step.call,
                    received_lines(server)
                )
            })?;
        from = at + 1;
        // A credential the service wants in a header
        if let Some((name, value)) = step.header {
            let got = header_of(&received[at], name);
            // The header holds the value the service wants
            if !got.contains(value) {
                return Err(format!(
                    "`{}`: header {name} is `{got}`, expected it to contain `{value}`",
                    step.call
                ));
            }
        }
    }
    Ok(())
}

/// Waits until the clipboard holds exactly `link` (`$TS` `waitFor(readClipboard().text === link, …, "link copied")`); a
/// timeout says what the clipboard held and what the host received.
pub fn wait_for_link(
    client: &mut Client,
    server: &MockServer,
    link: &str,
    seconds: u64,
) -> Result<(), String> {
    wait_for(Duration::from_secs(seconds), "link copied", || {
        read_clipboard(client)
            .ok()
            .filter(|c| c.text.as_deref() == Some(link))
            .map(|_| ())
    })
    .map_err(|e| {
        let held = read_clipboard(client).ok().and_then(|c| c.text);
        format!(
            "{e}: expected {link:?}, the clipboard holds {held:?}; the host received {:?}",
            received_lines(server)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request as the mock host records it.
    fn request(method: &str, url: &str, headers: &[(&str, &str)], body: &[u8]) -> Received {
        Received {
            method: method.to_owned(),
            url: url.to_owned(),
            headers: headers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            body: body.to_vec(),
        }
    }

    /// The file name comes from the first `filename="…"`, `None` without one.
    #[test]
    fn multipart_file_name_reads_the_part_header() {
        let body = b"--b\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"shot.png\"\r\n\r\nPNG";
        assert_eq!(multipart_file_name(body).as_deref(), Some("shot.png"));
        assert_eq!(multipart_file_name(b"no parts here"), None);
    }

    /// An argument is found in the query or as a form field with that exact value, nowhere else.
    #[test]
    fn has_arg_finds_a_query_parameter_or_a_form_field() {
        let body = b"--b\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\nMy shot\r\n--b--";
        // A form field with the value
        assert!(has_arg("/up", body, "title=My shot"));
        // The same name with another value is not it
        assert!(!has_arg("/up", body, "title=Other"));
        // A query parameter, percent-decoded
        assert!(has_arg("/up?key=a%20b", b"", "key=a b"));
        // A bare fragment is looked for in the body as it is
        assert!(has_arg("/up", b"name=\"files[]\"", "name=\"files[]\""));
        assert!(!has_arg("/up", b"", "name=\"files[]\""));
    }

    /// Plus signs are spaces and escapes are decoded in the text the form cases search.
    #[test]
    fn decoded_request_turns_plus_into_space_before_decoding() {
        let r = request("POST", "/x", &[], b"paste%5Bbody%5D=hello+destination%2B");
        assert_eq!(decoded_request(&r), "/xpaste[body]=hello destination+");
    }

    /// Unix times become the instants `toISOString` writes, a leap day and the end of a year included.
    #[test]
    fn iso8601_writes_known_instants() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso8601(1_700_000_000), "2023-11-14T22:13:20.000Z");
        // 2024-02-29 12:00:00 and 2024-12-31 23:59:59
        assert_eq!(iso8601(1_709_208_000), "2024-02-29T12:00:00.000Z");
        assert_eq!(iso8601(1_735_689_599), "2024-12-31T23:59:59.000Z");
    }

    /// A malformed escape stays as typed.
    #[test]
    fn decode_uri_component_keeps_a_malformed_escape() {
        assert_eq!(decode_uri_component("a%2Fb%zz%"), "a/b%zz%");
    }

    /// The sequence needs each call after the one before, with its header.
    #[test]
    fn check_sequence_demands_order_and_headers() {
        let server = MockServer::start().expect("a mock host");
        let send = |method: &str, path: &str, auth: &str| {
            use std::io::{Read, Write};
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).expect("connect");
            write!(
                stream,
                "{method} {path} HTTP/1.1\r\nHost: x\r\nAuthorization: {auth}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .expect("send");
            let mut answer = String::new();
            let _ = stream.read_to_string(&mut answer);
        };
        send("GET", "/a/1", "Bearer one");
        send("POST", "/b/2", "Bearer two");
        // In order, with a header part
        let steps = [call_with("GET /a", "authorization", "one"), call("POST /b")];
        assert_eq!(check_sequence(&server, &steps), Ok(()));
        // The other way round: the GET is not after the POST
        let swapped = [call("POST /b"), call("GET /a")];
        assert!(check_sequence(&server, &swapped).is_err());
        // A header that does not hold the value fails and says which
        let wrong = [call_with("GET /a", "authorization", "two")];
        let error = check_sequence(&server, &wrong).expect_err("the header differs");
        assert!(error.contains("header authorization is `Bearer one`"), "{error}");
    }
}
