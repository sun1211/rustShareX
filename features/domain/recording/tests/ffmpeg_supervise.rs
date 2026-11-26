//! FFmpeg process supervision and the update check.
//! Ported from: `$TS packages/core/test/services/video-tools-service.test.ts` (`lastErrorLine`, progress, stop) and
//! the original `FFmpegUpdateChecker` (release feed), plus failure paths.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_recording::ffmpeg::supervise::{SuperviseError, last_error_line, run};
use sx_feature_recording::ffmpeg::update::{is_newer, parse_release};
use sx_platform::error::PlatformResult;
use sx_platform::fake::{FakeProcessRunner, ProcessRule};
use sx_platform::process::{Process, ProcessOutput, ProcessRunner, SpawnRequest};

fn request() -> SpawnRequest {
    SpawnRequest {
        program: "/f/ffmpeg".into(),
        args: vec!["-i".into(), "a.mp4".into()],
        env: Vec::new(),
        cwd: None,
    }
}

fn runner_with(stdout: &str, stderr: &str, code: i32) -> FakeProcessRunner {
    let runner = FakeProcessRunner::new();
    runner.rule(ProcessRule {
        program: Some("ffmpeg".into()),
        arg: None,
        output: ProcessOutput {
            code: Some(code),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        },
        writes_last_arg: None,
    });
    runner
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_supervise_reports_progress_percentages_and_the_exit_code() {
    let out = "out_time_us=2500000\nprogress=continue\nout_time_us=5000000\nprogress=continue\nout_time_us=10000000\nprogress=end\n";
    let runner = runner_with(out, "log", 0);
    let mut seen = Vec::new();
    let done = run(
        &runner,
        request(),
        &CancelToken::default(),
        Some(10_000),
        &mut |p| seen.push(p.round() as u32),
    )
    .unwrap();
    assert_eq!((done.code, done.log.as_str()), (Some(0), "log"));
    assert_eq!(seen, [25, 50, 100]);
    // Edge: an unknown duration gives no percentages
    let mut none = Vec::new();
    run(&runner, request(), &CancelToken::default(), None, &mut |p| {
        none.push(p)
    })
    .unwrap();
    assert!(none.is_empty());
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_supervise_cancelled_before_start_spawns_nothing() {
    // The cancel is already set when the run starts
    let runner = runner_with("", "", 0);
    let token = CancelToken::default();
    token.cancel();
    assert_eq!(
        run(&runner, request(), &token, None, &mut |_| {}).unwrap_err(),
        SuperviseError::Cancelled
    );
    assert!(runner.spawned().is_empty());
}

/// A runner that cancels the token as the process starts, like a stop pressed right after launch.
struct CancelOnSpawn {
    inner: FakeProcessRunner,
    token: CancelToken,
}

impl ProcessRunner for CancelOnSpawn {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        let process = self.inner.spawn(request)?;
        self.token.cancel();
        Ok(process)
    }
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_supervise_cancel_after_start_kills_the_process_tree() {
    // The runner sets the cancel the moment the process starts
    let token = CancelToken::default();
    let inner = runner_with("", "", 0);
    let runner = CancelOnSpawn {
        inner: inner.clone(),
        token: token.clone(),
    };
    assert_eq!(
        run(&runner, request(), &token, None, &mut |_| {}).unwrap_err(),
        SuperviseError::Cancelled
    );
    assert_eq!(inner.killed(), [0]);
    let _: Arc<dyn ProcessRunner> = Arc::new(runner);
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_supervise_missing_binary_is_a_start_failure() {
    let runner = FakeProcessRunner::new();
    assert_eq!(
        run(&runner, request(), &CancelToken::default(), None, &mut |_| {}).unwrap_err(),
        SuperviseError::StartFailed
    );
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_last_error_line_prefers_the_line_that_says_what_went_wrong() {
    assert_eq!(
        last_error_line("a\nsomething failed here\nlast"),
        "something failed here"
    );
    assert_eq!(last_error_line("a\nb"), "b");
    assert_eq!(last_error_line(""), "FFmpeg failed.");
    // CRLF logs and blank lines split cleanly
    assert_eq!(last_error_line("x\r\n\r\nUnable to open\r\n"), "Unable to open");
}

const RELEASE: &str = r#"{"tag_name":"v7.1.1","prerelease":false,"assets":[
 {"name":"ffmpeg-7.1.1-win32.zip","browser_download_url":"https://h/w32.zip"},
 {"name":"ffmpeg-7.1.1-win64.zip","browser_download_url":"https://h/w64.zip"},
 {"name":"ffmpeg-7.1.1-macos64.zip","browser_download_url":"https://h/mac.zip"}]}"#;

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_update_release_feed_picks_the_asset_of_this_system() {
    let win = parse_release(RELEASE, Os::Windows, Arch::X64).unwrap();
    assert_eq!(
        (win.version.as_str(), win.url.as_str(), win.prerelease),
        ("7.1.1", "https://h/w64.zip", false)
    );
    assert_eq!(
        parse_release(RELEASE, Os::Windows, Arch::Ia32).unwrap().url,
        "https://h/w32.zip"
    );
    assert_eq!(
        parse_release(RELEASE, Os::Macos, Arch::Arm64).unwrap().url,
        "https://h/mac.zip"
    );
    // Edge: no asset for Linux, junk JSON, and a release without a tag
    assert!(parse_release(RELEASE, Os::Linux, Arch::X64).is_none());
    assert!(parse_release("not json", Os::Windows, Arch::X64).is_none());
    assert!(parse_release(r#"{"assets":[]}"#, Os::Windows, Arch::X64).is_none());
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_update_newer_compares_release_numbers_and_never_git_builds() {
    assert!(is_newer("6.1.1", "7.0"));
    assert!(is_newer("6.1", "6.1.1"));
    assert!(!is_newer("7.0", "7.0.0"));
    assert!(!is_newer("7.1", "6.9"));
    // A git build has no comparable number, so there is never an update for it
    assert!(!is_newer("N-113456-gabcdef", "7.1"));
    assert!(!is_newer("6.0", "garbage"));
}
