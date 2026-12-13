//! The harness of the ported CLI tests: the real `sharex-cli` binary in a temporary working folder.
//!
//! Ported from: `$TS` `apps/cli/test/helpers.ts` (`withCli`: a temporary folder as working directory, the personal
//! folder `<dir>/personal`, captured output and exit code, piped input). The mock HTTP host is the shared one of the
//! E2E suites; nothing else is faked.
#![allow(dead_code)]

use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use sx_e2e_client::history_fixture::{FixtureFolder, make_fixture_folder};
use sx_e2e_client::mock_http::{MockReply, MockServer};

/// Exit code of a successful command (`$TS` `EXIT.ok`).
pub const EXIT_OK: i32 = 0;
/// Exit code of a failed command (`$TS` `EXIT.failed`).
pub const EXIT_FAILED: i32 = 1;
/// Exit code of a wrong command line (`$TS` `EXIT.usage`).
pub const EXIT_USAGE: i32 = 2;
/// Exit code of a missing input (`$TS` `EXIT.notFound`).
pub const EXIT_NOT_FOUND: i32 = 3;

/// What one run of the binary produced (`$TS` `Run`), with the command line for the failure messages.
pub struct Run {
    /// The command line, as the test wrote it.
    pub args: String,
    /// The exit code (-1 when the process was killed by a signal).
    pub code: i32,
    /// Standard output as text.
    pub stdout: String,
    /// Standard error as text.
    pub stderr: String,
}

impl Run {
    /// The command line, exit code and both streams: the text of every failed assertion.
    pub fn describe(&self) -> String {
        format!(
            "`sharex {}` exited {}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            self.args, self.code, self.stdout, self.stderr
        )
    }

    /// Asserts the exit code.
    pub fn exits(&self, code: i32) -> &Self {
        assert_eq!(self.code, code, "{}", self.describe());
        self
    }

    /// Asserts a successful run.
    pub fn ok(&self) -> &Self {
        self.exits(EXIT_OK)
    }

    /// Asserts that standard output is exactly `text`.
    pub fn stdout_is(&self, text: &str) -> &Self {
        assert_eq!(self.stdout, text, "{}", self.describe());
        self
    }

    /// Asserts that standard output contains `needle`.
    pub fn stdout_has(&self, needle: &str) -> &Self {
        assert!(
            self.stdout.contains(needle),
            "stdout lacks {needle:?}: {}",
            self.describe()
        );
        self
    }

    /// Asserts that standard error contains `needle`.
    pub fn stderr_has(&self, needle: &str) -> &Self {
        assert!(
            self.stderr.contains(needle),
            "stderr lacks {needle:?}: {}",
            self.describe()
        );
        self
    }

    /// Asserts that standard error is exactly `text`.
    pub fn stderr_is_exactly(&self, text: &str) -> &Self {
        assert_eq!(self.stderr, text, "{}", self.describe());
        self
    }

    /// Asserts that standard error does not contain `needle`.
    pub fn stderr_lacks(&self, needle: &str) -> &Self {
        assert!(
            !self.stderr.contains(needle),
            "stderr has {needle:?}: {}",
            self.describe()
        );
        self
    }

    /// Standard output parsed as one JSON document.
    pub fn json(&self) -> Value {
        // The error carries the run, so a failure names the command and both streams
        serde_json::from_str(&self.stdout)
            .map_err(|e| format!("standard output is not JSON ({e}): {}", self.describe()))
            .expect("standard output is one JSON document")
    }

    /// Asserts that standard output is a JSON document that holds everything of `expected` (`toMatchObject`).
    pub fn json_matches(&self, expected: &Value) -> &Self {
        let actual = self.json();
        assert!(
            subset(&actual, expected),
            "JSON {actual} does not hold {expected}: {}",
            self.describe()
        );
        self
    }

    /// Asserts a usage error of `command`: exit code 2 and the command's own usage on standard error, so an
    /// unknown command (exit code 2 too, with the general help) never passes for one.
    pub fn usage_error(&self, command: &str) -> &Self {
        self.exits(EXIT_USAGE);
        // The unknown-command message is not a usage error of this command
        self.stderr_lacks("Unknown command:");
        // `runCli` prints the message, a blank line and the command's usage, which starts with `sharex <command>`
        self.stderr_has(&format!("sharex {command}"))
    }
}

/// A temporary working folder and the way to run the binary in it (`$TS` `withCli`).
pub struct Cli {
    /// The folder, removed when the value drops; kept to own the lifetime.
    _folder: FixtureFolder,
    /// The real path of the folder: the working directory and the base of every expected path.
    dir: PathBuf,
    /// Extra environment variables of every run (`$TS` `withCli(…, env)`).
    env: Vec<(String, String)>,
}

impl Cli {
    /// A fresh folder with no extra environment.
    pub fn new() -> Self {
        Self::with_env(&[])
    }

    /// A fresh folder; `env` is added to every run (the secrets of the destinations tests).
    pub fn with_env(env: &[(&str, &str)]) -> Self {
        let folder = make_fixture_folder("cli").expect("a temporary folder");
        // The child sees its working directory by its real path (macOS: /var is /private/var)
        let real = if cfg!(windows) {
            folder.folder.clone()
        } else {
            std::fs::canonicalize(&folder.folder).expect("the folder's real path")
        };
        Self {
            _folder: folder,
            dir: real,
            env: env
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    /// The working folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The personal folder every run uses: `<dir>/personal`.
    pub fn personal(&self) -> PathBuf {
        self.dir.join("personal")
    }

    /// A path below the working folder.
    pub fn path(&self, relative: &str) -> PathBuf {
        self.dir.join(relative)
    }

    /// Writes a file below the working folder (parents are made).
    pub fn write(&self, relative: &str, bytes: impl AsRef<[u8]>) {
        let path = self.path(relative);
        // The parent folder of the file must exist
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("the parent folder");
        }
        std::fs::write(&path, bytes).expect("the file is written");
    }

    /// Reads a file below the working folder.
    pub fn read(&self, relative: &str) -> Vec<u8> {
        // A file the command should have written but did not is a failed expectation naming it
        std::fs::read(self.path(relative))
            .map_err(|e| format!("{relative} was not written: {e}"))
            .expect("the expected file exists")
    }

    /// True when a path below the working folder exists.
    pub fn exists(&self, relative: &str) -> bool {
        self.path(relative).exists()
    }

    /// Writes the desktop's settings files into the personal folder (`$TS` `writePersonal`): JSON, original key names.
    pub fn write_personal(&self, files: &[(&str, Value)]) -> PathBuf {
        let personal = self.personal();
        std::fs::create_dir_all(&personal).expect("the personal folder");
        // Each settings file as the desktop writes it
        for (name, value) in files {
            std::fs::write(personal.join(name), value.to_string()).expect("a settings file");
        }
        personal
    }

    /// Runs the binary with no piped input (`$TS` `run(args)`).
    pub fn run(&self, args: &[&str]) -> Run {
        self.spawn(args, None)
    }

    /// Runs the binary with `stdin` piped in (`$TS` `run(args, stdin)`).
    pub fn run_stdin(&self, args: &[&str], stdin: &[u8]) -> Run {
        self.spawn(args, Some(stdin))
    }

    /// Starts the process in the working folder, feeds the input and collects the result.
    fn spawn(&self, args: &[&str], stdin: Option<&[u8]>) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sharex-cli"));
        // No input is a closed, non-terminal standard input; input is a pipe that is written and closed below
        let stdin_mode = if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        };
        command
            .args(args)
            .current_dir(&self.dir)
            // The secrets come only from the test, never from the machine running it
            .env_remove("SHAREX_SECRETS")
            .env_remove("SHAREX_SECRETS_FILE")
            .env("SHAREX_PERSONAL_FOLDER", self.personal())
            .stdin(stdin_mode)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // The extra variables of this folder
        for (key, value) in &self.env {
            command.env(key, value);
        }
        let mut child = command.spawn().expect("the binary starts");
        // Piped input: write it all and close the pipe so `-` inputs see the end
        if let Some(bytes) = stdin
            && let Some(mut pipe) = child.stdin.take()
        {
            // A command that ends before reading its input closes the pipe: that is not a test failure
            let _ = pipe.write_all(bytes);
        }
        let output = child.wait_with_output().expect("the binary ends");
        Run {
            args: args.join(" "),
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }
}

/// True when `actual` holds everything `expected` names, as vitest's `toMatchObject` reads it: objects by key (extra
/// keys are fine), arrays element by element with the same length, numbers by value (`0` equals `0.0`).
pub fn subset(actual: &Value, expected: &Value) -> bool {
    // Objects: every expected key must be there and hold
    if let (Some(a), Some(e)) = (actual.as_object(), expected.as_object()) {
        return e
            .iter()
            .all(|(key, want)| a.get(key).is_some_and(|got| subset(got, want)));
    }
    // Arrays: same length, each element holds
    if let (Some(a), Some(e)) = (actual.as_array(), expected.as_array()) {
        return a.len() == e.len() && a.iter().zip(e).all(|(got, want)| subset(got, want));
    }
    // Numbers compare by value whichever way they were written
    if let (Some(a), Some(e)) = (actual.as_f64(), expected.as_f64()) {
        return a == e;
    }
    actual == expected
}

/// A scripted reply with a JSON body (the default content type of the mock host).
pub fn json_reply(body: &str) -> MockReply {
    MockReply {
        body: body.as_bytes().to_vec(),
        ..MockReply::default()
    }
}

/// A scripted reply with another content type and body.
pub fn typed_reply(content_type: &str, body: &str) -> MockReply {
    MockReply {
        headers: vec![("Content-Type".to_owned(), content_type.to_owned())],
        body: body.as_bytes().to_vec(),
        ..MockReply::default()
    }
}

/// The mock host of one test on a free loopback port.
pub fn mock() -> MockServer {
    MockServer::start().expect("the mock host starts")
}

/// The body of request `index` as text (`$TS` `received[i].body`), lossy for binary uploads.
pub fn body_of(mock: &MockServer, index: usize) -> String {
    let received = mock.received();
    // A missing request is a failed expectation with the list of what did arrive
    let request = received.get(index);
    assert!(
        request.is_some(),
        "request #{index} never arrived; received: {:?}",
        received
            .iter()
            .map(|r| format!("{} {}", r.method, r.url))
            .collect::<Vec<_>>()
    );
    request
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .unwrap_or_default()
}

/// The path of request `index` (`$TS` `received[i].url`).
pub fn url_of(mock: &MockServer, index: usize) -> String {
    mock.received()
        .get(index)
        .map(|r| r.url.clone())
        .unwrap_or_else(|| format!("<request #{index} never arrived>"))
}

/// Every request as `METHOD path`, oldest first.
pub fn calls_of(mock: &MockServer) -> Vec<String> {
    mock.received()
        .iter()
        .map(|r| format!("{} {}", r.method, r.url))
        .collect()
}

/// A solid-colour PNG (`$TS` `solid` / `png` / `picture`).
pub fn png(width: u32, height: u32, r: u8, g: u8, b: u8) -> Vec<u8> {
    sx_e2e_client::history_fixture::solid_png(width, height, [r, g, b, 255]).expect("a PNG")
}

/// The first `count` bytes of a file below the working folder (`$TS` `magic`).
pub fn magic(cli: &Cli, relative: &str, count: usize) -> Vec<u8> {
    cli.read(relative).into_iter().take(count).collect()
}

/// The first three channels of pixel `index` (row-major) of a PNG file below the working folder.
pub fn rgb_at(cli: &Cli, relative: &str, index: usize) -> [u8; 3] {
    let bytes = cli.read(relative);
    let image = sx_e2e_client::png::decode_png(&bytes).expect("the output is a PNG");
    // Four bytes (RGBA) per pixel: the first three are the colour
    let at = index * 4;
    let data = image.data();
    [data[at], data[at + 1], data[at + 2]]
}

/// A number of a JSON document as `f64`, whether the program wrote `0` or `0.0` (`JSON.stringify` writes `0`).
pub fn number(value: &Value) -> Option<f64> {
    value.as_f64()
}

/// Today's date in UTC as (year, month, day), from the system clock (`$TS` `new Date().getUTC…`).
pub fn utc_today() -> (i64, u32, u32) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Days since 1970-01-01, then the civil calendar (days-from-civil inverse, Howard Hinnant)
    let days = i64::try_from(seconds / 86_400).unwrap_or(0) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_shifted = (5 * day_of_year + 2) / 153;
    let year = year_of_era + era * 400;
    let day = u32::try_from(day_of_year - (153 * month_shifted + 2) / 5 + 1).unwrap_or(1);
    // Months count from March in this formula: January and February belong to the next civil year
    let month = u32::try_from(if month_shifted < 10 {
        month_shifted + 3
    } else {
        month_shifted - 9
    })
    .unwrap_or(1);
    // The civil year: the shifted months 10 and 11 (January, February) are already in the next one
    (if month_shifted >= 10 { year + 1 } else { year }, month, day)
}

/// The current year in UTC, from the system clock (`$TS` `new Date().getFullYear()`).
pub fn current_year() -> i64 {
    utc_today().0
}

/// A stored (uncompressed) zip archive of `entries`, the container of a `.sxie` package (`$TS` `writeSxie`).
pub fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    // Each entry: a local header with its data, and a central directory record that points back at it
    for (name, data) in entries {
        let offset = u32::try_from(out.len()).expect("a small archive");
        let size = u32::try_from(data.len()).expect("a small entry");
        let crc = crc32(data);
        let name_len = u16::try_from(name.len()).expect("a short name");
        // Local file header: version 20, no flags, method 0 (stored), 1980-01-01 00:00
        out.extend_from_slice(&0x0403_4b50_u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]);
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        // Central directory record of the same entry
        central.extend_from_slice(&0x0201_4b50_u32.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]);
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        // No extra field, no comment, disk 0, no attributes
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = u32::try_from(out.len()).expect("a small archive");
    let central_size = u32::try_from(central.len()).expect("a small directory");
    let count = u16::try_from(entries.len()).expect("few entries");
    out.extend_from_slice(&central);
    // End of central directory: one disk, every entry in it, the directory's size and offset, no comment
    out.extend_from_slice(&0x0605_4b50_u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out
}

/// CRC-32 (IEEE) of `data`, as zip stores it.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    // Bit by bit: fold in each byte, then shift eight times
    for byte in data {
        crc ^= u32::from(*byte);
        // Eight shifts per byte; the reflected polynomial 0xEDB88320 is xored in when the low bit was set
        // (0 - low bit is all ones for 1 and all zeros for 0, so it masks the polynomial)
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// A `.sxie` package of a preset (`$TS` `writeSxie`): `Config.json` first, then the picture assets.
pub fn sxie(config: &Value, assets: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let config_text = config.to_string();
    let mut entries: Vec<(&str, &[u8])> = vec![("Config.json", config_text.as_bytes())];
    // The assets follow under their forward-slash names
    for (name, data) in assets {
        entries.push((name, data));
    }
    stored_zip(&entries)
}

/// A PNG of `width` x `height` whose pixel (x, y) is `colour(x, y)` as RGBA: a picture with known pixels for the tools.
pub fn picture(width: u32, height: u32, colour: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    // Rows top to bottom, four bytes per pixel
    let data: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| colour(x, y))
        .collect();
    let image = sx_e2e_client::png::Rgba::new(width, height, data).expect("a buffer of the right size");
    sx_e2e_client::png::encode_png(&image).expect("a PNG")
}

/// The decoded pixels of a PNG file below the working folder.
pub fn decode(cli: &Cli, relative: &str) -> sx_e2e_client::png::Rgba {
    sx_e2e_client::png::decode_png(&cli.read(relative)).expect("the output is a PNG")
}

/// The RGBA of pixel (x, y) of a decoded picture.
pub fn pixel(image: &sx_e2e_client::png::Rgba, x: u32, y: u32) -> [u8; 4] {
    sx_e2e_client::png::pixel_at(image, x, y).expect("the pixel is inside the picture")
}

/// The smallest rectangle `(left, top, right, bottom)`, edges included, that holds every pixel `lit` accepts.
pub fn bounds_of(
    image: &sx_e2e_client::png::Rgba,
    lit: impl Fn([u8; 4]) -> bool,
) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    // Visit every pixel and grow the rectangle over the accepted ones
    for y in 0..image.height() {
        for x in 0..image.width() {
            // Only accepted pixels count
            if lit(pixel(image, x, y)) {
                // The first accepted pixel starts the rectangle; the next ones stretch it
                found = Some(match found {
                    None => (x, y, x, y),
                    Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
                });
            }
        }
    }
    found
}
