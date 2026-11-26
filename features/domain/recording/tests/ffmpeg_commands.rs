//! The `ffmpeg.*` commands on the test kernel with the fake platform.
//! Ported from: `$TS packages/core/test/services/ffmpeg-service.test.ts` ("ensuring FFmpeg": ready at once, cached
//! copy, Cancel, Download, failed download then Choose, cancelled dialog, unsupported system), plus cancel,
//! update-check and stale-answer paths.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{ArchiveRunner, Both, ScriptedRunner};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_feature_recording::Recording;
use sx_feature_recording::ffmpeg::locate::{FfmpegStatus, Location};
use sx_feature_recording::ffmpeg::source::{Arch, source_for};
use sx_feature_recording::ffmpeg::state::{FfmpegState, Phase};
use sx_http_codec::hash::{DigestAlgorithm, digest_hex};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{CommandError, KernelBuilder};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{Exchange, MemoryFileSystem, ReplayHttpClient};
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};

const BANNER: &str = "ffmpeg version 6.1.1 Copyright (c) 2000-2023 the FFmpeg developers";
const APP_FFMPEG: &str = "/test/data/ffmpeg/ffmpeg";

struct Rig {
    k: TestKernel,
    fs: MemoryFileSystem,
}

fn start(
    os: Os,
    arch: Arch,
    files: &[&str],
    process: impl FnOnce(&MemoryFileSystem) -> Arc<dyn sx_platform::process::ProcessRunner>,
    http: Arc<dyn HttpClient>,
) -> Rig {
    // Seed the files that exist on the fake disk
    let fs = MemoryFileSystem::new();
    // One file per listed path
    for f in files {
        fs.seed(Path::new(f), b"x");
    }
    // Swap the fakes into the platform
    let mut p: Platform = fake_platform();
    p.fs = Arc::new(fs.clone());
    p.process = process(&fs);
    p.http = http;
    let k = TestKernel::with(KernelBuilder::new().add(Recording::new(&p, os, arch, String::new())))
        .platform(p)
        .start()
        .unwrap();
    Rig { k, fs }
}

fn scripted(
    entries: &[(&str, Option<&'static str>)],
) -> impl FnOnce(&MemoryFileSystem) -> Arc<dyn sx_platform::process::ProcessRunner> {
    let runner = ScriptedRunner::new(entries);
    move |_| runner
}

fn no_http() -> Arc<dyn HttpClient> {
    Arc::new(ReplayHttpClient::new(Vec::new()))
}

impl Rig {
    fn run(&mut self, id: &str, params: serde_json::Value) {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap();
        self.k.settle().unwrap();
    }
    fn state(&self) -> FfmpegState {
        self.k.view().get::<FfmpegState>().unwrap().clone()
    }
}

/// Covers: [F-REC-23][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_ensure_returns_at_once_when_ffmpeg_works_and_never_asks() {
    // The app copy exists and answers with a banner
    let mut r = start(
        Os::Linux,
        Arch::X64,
        &[APP_FFMPEG],
        scripted(&[(APP_FFMPEG, Some(BANNER))]),
        no_http(),
    );
    r.run("ffmpeg.ensure", json!({}));
    let s = r.state();
    assert_eq!(s.phase, Phase::Ready);
    assert_eq!(s.problem, None);
    assert!(matches!(
        s.status,
        Some(FfmpegStatus::Ready {
            location: Location::App,
            ..
        })
    ));
    assert_eq!(s.status_kind, "ready");
}

/// Covers: [F-REC-23][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_ensure_twice_probes_the_program_once() {
    // Keep a handle on the runner to read what it probed
    let runner = ScriptedRunner::new(&[(APP_FFMPEG, Some(BANNER))]);
    let probe = runner.clone();
    let mut r = start(Os::Linux, Arch::X64, &[APP_FFMPEG], move |_| runner, no_http());
    r.run("ffmpeg.ensure", json!({}));
    r.run("ffmpeg.ensure", json!({}));
    assert_eq!(probe.probed(), [APP_FFMPEG]);
    assert_eq!(r.state().phase, Phase::Ready);
}

/// Covers: [F-REC-23][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_missing_prompts_without_a_problem_and_cancel_gives_up() {
    let mut r = start(Os::Linux, Arch::X64, &[], scripted(&[]), no_http());
    r.run("ffmpeg.ensure", json!({}));
    let s = r.state();
    assert_eq!((s.phase, s.problem), (Phase::Prompting, None));
    r.run("ffmpeg.answer", json!({"choice": "cancel"}));
    assert_eq!(r.state().phase, Phase::GaveUp);
    // An answer when nothing is asked is refused
    let again =
        r.k.dispatch_as(Origin::Ui, "ffmpeg.answer", json!({"choice": "cancel"}));
    assert!(matches!(again, Err(CommandError::Disabled(_))));
}

/// The scripted-plus-archive runner and replayed downloads of the Linux x64 build.
fn download_rig(
    tar_files: Vec<(&'static str, &'static [u8])>,
    checksum_ok: bool,
    extra: &[(&str, Option<&'static str>)],
) -> Rig {
    // A good or a wrong checksum for the same archive
    let archive = b"fake tar.xz".to_vec();
    let source = source_for(Os::Linux, Arch::X64).unwrap();
    let sum = digest_hex(
        DigestAlgorithm::Md5,
        // A wrong checksum is the digest of other bytes
        if checksum_ok { &archive } else { b"other" },
    );
    let http = ReplayHttpClient::new(vec![
        Exchange::ok("GET", source.url, 200, &archive),
        Exchange::ok("GET", &source.checksum_url.unwrap(), 200, sum.as_bytes()),
    ]);
    let mut scripts = vec![(APP_FFMPEG, Some(BANNER))];
    scripts.extend_from_slice(extra);
    let scripted_runner = ScriptedRunner::new(&scripts);
    start(
        Os::Linux,
        Arch::X64,
        extra.iter().map(|(p, _)| *p).collect::<Vec<_>>().as_slice(),
        move |fs| {
            Arc::new(Both {
                scripted: scripted_runner,
                archive: ArchiveRunner::new(fs, tar_files, 0),
            })
        },
        Arc::new(http),
    )
}

/// Covers: [F-REC-23][F-REC-24][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_download_installs_into_the_app_folder_and_checks_again() {
    // The check finds nothing, so the prompt opens; then the user downloads
    let mut r = download_rig(vec![("x-1/ffmpeg", b"ELF")], true, &[]);
    r.run("ffmpeg.ensure", json!({}));
    assert_eq!(r.state().phase, Phase::Prompting);
    r.run("ffmpeg.answer", json!({"choice": "download"}));
    let s = r.state();
    assert_eq!(s.phase, Phase::Ready);
    assert_eq!(s.problem, None);
    assert!(
        matches!(s.status, Some(FfmpegStatus::Ready { ref path, location: Location::App, .. }) if path == APP_FFMPEG)
    );
    assert_eq!(r.fs.read(Path::new(APP_FFMPEG)).unwrap(), b"ELF");
}

/// Covers: [F-REC-24][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_failed_download_comes_back_in_the_next_prompt_then_choosing_a_working_file_finishes() {
    // A wrong checksum fails the download; /me/ffmpeg works
    let mut r = download_rig(
        vec![("x-1/ffmpeg", b"ELF")],
        false,
        &[("/me/ffmpeg", Some(BANNER))],
    );
    r.run("ffmpeg.ensure", json!({}));
    // The custom file exists but is not a candidate yet (override is off), so the first check found the app copy missing
    r.run("ffmpeg.answer", json!({"choice": "download"}));
    let s = r.state();
    assert_eq!(
        (s.phase, s.problem.as_deref()),
        (Phase::Prompting, Some("ffmpeg.failure.checksum"))
    );
    // A cancelled file dialog asks again
    r.run("ffmpeg.answer", json!({"choice": "choose"}));
    assert_eq!(r.state().phase, Phase::Prompting);
    r.run("ffmpeg.answer", json!({"choice": "choose", "path": "/me/ffmpeg"}));
    let s = r.state();
    assert_eq!(s.phase, Phase::Ready);
    assert!(
        matches!(s.status, Some(FfmpegStatus::Ready { ref path, location: Location::Custom, .. }) if path == "/me/ffmpeg")
    );
}

/// Covers: [F-REC-23][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_choosing_a_file_that_does_not_work_names_it_in_the_next_prompt() {
    let mut r = start(
        Os::Linux,
        Arch::X64,
        &["/me/broken"],
        scripted(&[("/me/broken", None)]),
        no_http(),
    );
    r.run("ffmpeg.ensure", json!({}));
    r.run("ffmpeg.answer", json!({"choice": "choose", "path": "/me/broken"}));
    let s = r.state();
    assert_eq!(
        (s.phase, s.problem.as_deref()),
        (Phase::Prompting, Some("ffmpeg.problem.unusable"))
    );
    assert_eq!(
        s.problem_detail.as_deref(),
        Some("FFmpeg at /me/broken cannot be used: it did not run")
    );
    // Edge: a path that does not exist is a missing FFmpeg
    r.run("ffmpeg.answer", json!({"choice": "choose", "path": "/me/none"}));
    assert_eq!(r.state().problem.as_deref(), Some("ffmpeg.problem.missing"));
    // Edge: junk paths are refused before anything runs
    let nul = r.k.dispatch_as(
        Origin::Ui,
        "ffmpeg.answer",
        json!({"choice": "choose", "path": "a\u{0}b"}),
    );
    assert!(matches!(nul, Err(CommandError::InvalidParams(_))));
}

/// Covers: [F-REC-23][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_no_download_for_this_system_is_explained() {
    let mut r = start(Os::Linux, Arch::Ia32, &[], scripted(&[]), no_http());
    r.run("ffmpeg.ensure", json!({}));
    r.run("ffmpeg.answer", json!({"choice": "download"}));
    let s = r.state();
    assert_eq!(
        (s.phase, s.problem.as_deref()),
        (Phase::Prompting, Some("ffmpeg.problem.unsupported"))
    );
    // The direct command refuses too
    assert!(matches!(
        r.k.dispatch_as(Origin::Ui, "ffmpeg.download", json!({})),
        Err(CommandError::Disabled(_))
    ));
}

/// Waits inside `request` until the caller cancels, like a download that is still running.
struct Hanging;

impl HttpClient for Hanging {
    fn request(&self, _request: &HttpRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // Spin until the cancel token is set; the test never lets this run unbounded because it cancels at once
        // The loop ends only by the cancel
        loop {
            // Cancel arrives as the platform's cancelled error
            if options.cancel.is_some_and(|c| c.is_cancelled()) {
                return Err(PlatformError::Cancelled);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

/// Covers: [F-REC-24][S-COM-09]
#[test]
fn ffmpeg_cancelling_the_download_job_returns_to_the_prompt_with_cancelled() {
    let mut r = start(Os::Linux, Arch::X64, &[], scripted(&[]), Arc::new(Hanging));
    r.run("ffmpeg.ensure", json!({}));
    r.k.dispatch_as(Origin::Ui, "ffmpeg.answer", json!({"choice": "download"}))
        .unwrap();
    assert_eq!(r.state().phase, Phase::Downloading);
    // The window's Cancel button sends the cancel command; a second press is refused
    r.run("ffmpeg.cancel_download", json!({}));
    let s = r.state();
    assert_eq!(
        (s.phase, s.problem.as_deref()),
        (Phase::Prompting, Some("ffmpeg.failure.cancelled"))
    );
    assert!(matches!(
        r.k.dispatch_as(Origin::Ui, "ffmpeg.cancel_download", json!({})),
        Err(CommandError::Disabled(_))
    ));
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_update_check_reports_a_newer_release_and_a_failed_feed() {
    let feed = r#"{"tag_name":"v7.1.1","prerelease":false,"assets":[{"name":"ffmpeg-7.1.1-win64.zip","browser_download_url":"https://h/w64.zip"}]}"#;
    let url = "https://api.github.com/repos/ShareX/FFmpeg/releases/latest";
    let http = ReplayHttpClient::new(vec![
        Exchange::ok("GET", url, 200, feed.as_bytes()),
        Exchange::ok("GET", url, 500, b""),
    ]);
    let mut r = start(
        Os::Windows,
        Arch::X64,
        &["/me/ffmpeg.exe"],
        scripted(&[("/me/ffmpeg.exe", Some(BANNER))]),
        Arc::new(http),
    );
    r.run(
        "ffmpeg.configure",
        json!({"overridePath": true, "cliPath": "/me/ffmpeg.exe"}),
    );
    r.run("ffmpeg.check", json!({}));
    r.run("ffmpeg.check_update", json!({}));
    let u = r.state().update.unwrap();
    assert_eq!((u.version.as_str(), u.available), ("7.1.1", true));
    // A 500 keeps the old answer and shows an error key
    r.run("ffmpeg.check_update", json!({}));
    assert_eq!(r.state().last_error.as_deref(), Some("ffmpeg.update.failed"));
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_configure_refuses_oversized_and_nul_paths() {
    let mut r = start(Os::Linux, Arch::X64, &[], scripted(&[]), no_http());
    // A too-long path and one with a NUL byte
    let long = "a".repeat(5000);
    // Both must be refused as invalid params
    for bad in [long.as_str(), "a\u{0}b"] {
        let result = r.k.dispatch_as(
            Origin::Ui,
            "ffmpeg.configure",
            json!({"overridePath": true, "cliPath": bad}),
        );
        assert!(matches!(result, Err(CommandError::InvalidParams(_))), "{bad:.10}");
    }
}

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_state_inspect_shows_no_paths() {
    // A custom file in a recognisable folder
    let mut r = start(
        Os::Linux,
        Arch::X64,
        &["/me/secret-dir/ffmpeg"],
        scripted(&[("/me/secret-dir/ffmpeg", Some(BANNER))]),
        no_http(),
    );
    r.run(
        "ffmpeg.configure",
        json!({"overridePath": true, "cliPath": "/me/secret-dir/ffmpeg"}),
    );
    r.run("ffmpeg.check", json!({}));
    assert_eq!(r.state().phase, Phase::Ready);
    let text = r.k.view().inspect().to_string();
    assert!(!text.contains("secret-dir"), "{text}");
}
