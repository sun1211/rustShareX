//! FFmpeg locations, download table and probing.
//! Ported from: `$TS packages/core/test/services/ffmpeg-service.test.ts` (locations, sources, problem text, service)
//! and `packages/node/test/ffmpeg.test.ts` (`checksumFrom`, `matchesBinaryPattern`), plus failure paths.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::ScriptedRunner;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::locate::{
    Candidate, FfmpegStatus, Location, Locator, candidates, problem_text,
};
use sx_feature_recording::ffmpeg::source::{
    Arch, ArchiveKind, ChecksumKind, checksum_from, ffmpeg_file_name, matches_binary_pattern, source_for,
};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;

const BANNER: &str = "ffmpeg version 6.1.1 Copyright (c) 2000-2023 the FFmpeg developers";

fn cand(path: &str, location: Location) -> Candidate {
    Candidate {
        path: path.to_owned(),
        location,
    }
}

/// A Linux locator over `files`, with a probe that answers `scripts` by path.
fn rig(
    files: &[&str],
    scripts: &[(&str, Option<&'static str>)],
) -> (Locator, Arc<ScriptedRunner>, MemoryFileSystem) {
    // Seed the files that exist on the fake disk
    let fs = MemoryFileSystem::new();
    // One file per listed path
    for f in files {
        fs.seed(Path::new(f), b"x");
    }
    let runner = ScriptedRunner::new(scripts);
    let locator = Locator::new(
        Arc::new(fs.clone()),
        runner.clone(),
        Os::Linux,
        "/app/ffmpeg".to_owned(),
        "/usr/local/bin:/opt/bin".to_owned(),
    );
    (locator, runner, fs)
}

/// Covers: [F-REC-23][F-REC-24][S-NEW-06]
#[test]
fn ffmpeg_candidates_custom_then_app_then_path_with_os_names() {
    // Scenario: Linux with and without the override; Windows
    let base = |over| {
        candidates(
            Os::Linux,
            over,
            "/me/ffmpeg",
            "/app/ffmpeg/",
            "/usr/bin::/opt/bin",
        )
    };
    assert_eq!(
        base(true),
        vec![
            cand("/me/ffmpeg", Location::Custom),
            cand("/app/ffmpeg/ffmpeg", Location::App),
            cand("/usr/bin/ffmpeg", Location::Path),
            cand("/opt/bin/ffmpeg", Location::Path),
        ]
    );
    assert_eq!(
        base(false).iter().map(|c| c.location).collect::<Vec<_>>(),
        [Location::App, Location::Path, Location::Path]
    );
    let win = candidates(Os::Windows, false, "", "C:\\Sx\\ffmpeg", "C:\\a;C:\\b\\");
    assert_eq!(
        win.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(),
        [
            "C:\\Sx\\ffmpeg\\ffmpeg.exe",
            "C:\\a\\ffmpeg.exe",
            "C:\\b\\ffmpeg.exe"
        ]
    );
    assert_eq!(
        [ffmpeg_file_name(Os::Windows), ffmpeg_file_name(Os::Macos)],
        ["ffmpeg.exe", "ffmpeg"]
    );
    // An override with an empty path is not a candidate
    assert_eq!(candidates(Os::Linux, true, "", "/a", "").len(), 1);
}

/// Covers: [F-REC-23][F-REC-24][S-NEW-06]
#[test]
fn ffmpeg_source_table_per_os_and_cpu() {
    // Windows downloads a zip with a SHA-256 file
    let win = source_for(Os::Windows, Arch::X64).unwrap();
    assert_eq!(
        (win.archive, win.checksum, win.provider),
        (ArchiveKind::Zip, Some(ChecksumKind::Sha256), "gyan.dev")
    );
    assert_eq!(
        source_for(Os::Macos, Arch::Arm64).unwrap().provider,
        "evermeet.cx"
    );
    assert!(source_for(Os::Linux, Arch::X64).unwrap().url.contains("amd64"));
    assert!(source_for(Os::Linux, Arch::Arm64).unwrap().url.contains("arm64"));
    assert!(source_for(Os::Linux, Arch::Ia32).is_none());
    assert!(source_for(Os::Windows, Arch::Arm64).is_none());
}

/// Covers: [F-REC-23][F-REC-24][S-NEW-06]
#[test]
fn ffmpeg_problem_text_names_unusable_and_missing() {
    // A ready status has no problem
    let ready = FfmpegStatus::Ready {
        path: "/f".into(),
        version: "6".into(),
        location: Location::App,
    };
    assert_eq!(problem_text(&ready), "");
    assert_eq!(problem_text(&FfmpegStatus::Missing), "FFmpeg could not be found.");
    let unusable = FfmpegStatus::Unusable {
        path: "/f".into(),
        reason: "it did not run".into(),
    };
    assert_eq!(
        problem_text(&unusable),
        "FFmpeg at /f cannot be used: it did not run"
    );
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_checksum_text_and_archive_pattern_helpers() {
    let hash = "a".repeat(64);
    assert_eq!(
        checksum_from(&format!("{hash}  ffmpeg.zip\n")),
        Some(hash.clone())
    );
    assert_eq!(checksum_from(&hash.to_uppercase()), Some(hash.clone()));
    assert_eq!(checksum_from("no hash here"), None);
    // Edge: too short, too long and a hash glued to a word are not digests
    assert_eq!(checksum_from(&"a".repeat(31)), None);
    assert_eq!(checksum_from(&"a".repeat(65)), None);
    assert_eq!(checksum_from(&format!("x{hash}")), None);
    let cases = [
        ("ffmpeg-7.0/bin/ffmpeg.exe", "*/bin/ffmpeg.exe"),
        ("x/ffmpeg", "*/ffmpeg"),
        ("ffmpeg", "ffmpeg"),
        ("a/b/ffmpeg", "*/ffmpeg"),
        ("ffmpeg", "*/ffmpeg"),
    ];
    let got: Vec<bool> = cases
        .iter()
        .map(|(p, pat)| matches_binary_pattern(p, pat))
        .collect();
    assert_eq!(got, [true, true, true, false, false]);
    // Windows separators match too
    assert!(matches_binary_pattern("x\\bin\\ffmpeg.exe", "*/bin/ffmpeg.exe"));
}

/// Covers: [F-REC-23][F-REC-24][S-NEW-06]
#[test]
fn ffmpeg_check_takes_the_first_existing_candidate_and_probes_only_it() {
    let (loc, runner, _fs) = rig(
        &["/app/ffmpeg/ffmpeg", "/usr/local/bin/ffmpeg"],
        &[
            ("/app/ffmpeg/ffmpeg", Some(BANNER)),
            ("/usr/local/bin/ffmpeg", Some(BANNER)),
        ],
    );
    assert_eq!(
        loc.check(false, ""),
        FfmpegStatus::Ready {
            path: "/app/ffmpeg/ffmpeg".into(),
            version: "6.1.1".into(),
            location: Location::App
        }
    );
    assert_eq!(runner.probed(), ["/app/ffmpeg/ffmpeg"]);
}

/// Covers: [F-REC-23][F-REC-24][S-NEW-06]
#[test]
fn ffmpeg_check_skips_missing_files_and_other_programs() {
    let (loc, _r, _fs) = rig(
        &["/usr/local/bin/ffmpeg", "/opt/bin/ffmpeg"],
        &[
            ("/usr/local/bin/ffmpeg", Some("some other tool")),
            ("/opt/bin/ffmpeg", Some(BANNER)),
        ],
    );
    assert!(matches!(
        loc.check(false, ""),
        FfmpegStatus::Ready { ref path, location: Location::Path, .. } if path == "/opt/bin/ffmpeg"
    ));
    // Nothing works (a program that does not run) and nothing exists both mean missing
    let (broken, _r, _fs) = rig(&["/usr/local/bin/ffmpeg"], &[("/usr/local/bin/ffmpeg", None)]);
    assert_eq!(broken.check(false, ""), FfmpegStatus::Missing);
    assert_eq!(rig(&[], &[]).0.check(false, ""), FfmpegStatus::Missing);
}

/// Covers: [F-REC-23][S-NEW-06]
#[test]
fn ffmpeg_custom_path_that_fails_does_not_hide_a_working_copy() {
    // The first working candidate wins even when the custom one is broken
    let (loc, _r, _fs) = rig(
        &["/me/ffmpeg", "/usr/local/bin/ffmpeg"],
        &[("/me/ffmpeg", None), ("/usr/local/bin/ffmpeg", Some(BANNER))],
    );
    assert!(matches!(
        loc.check(true, "/me/ffmpeg"),
        FfmpegStatus::Ready {
            location: Location::Path,
            ..
        }
    ));
}

/// Covers: [F-REC-23][S-NEW-06]
#[test]
fn ffmpeg_use_custom_path_ready_or_unusable_with_reason() {
    let (loc, _r, _fs) = rig(
        &["/me/ffmpeg", "/me/broken", "/me/other"],
        &[
            ("/me/ffmpeg", Some(BANNER)),
            ("/me/broken", None),
            ("/me/other", Some("hello")),
        ],
    );
    assert!(matches!(
        loc.check(true, "/me/ffmpeg"),
        FfmpegStatus::Ready { ref path, location: Location::Custom, .. } if path == "/me/ffmpeg"
    ));
    // The reason tells a crash from a wrong program
    assert_eq!(
        loc.check(true, "/me/broken"),
        FfmpegStatus::Unusable {
            path: "/me/broken".into(),
            reason: "it did not run".into()
        }
    );
    assert_eq!(
        loc.check(true, "/me/other"),
        FfmpegStatus::Unusable {
            path: "/me/other".into(),
            reason: "it is not FFmpeg".into()
        }
    );
    // A custom path that does not exist is plain missing
    assert_eq!(loc.check(true, "/me/nothing"), FfmpegStatus::Missing);
}

/// Covers: [F-REC-23][S-NEW-06][S-COM-09]
#[test]
fn ffmpeg_ready_copy_is_not_probed_again_until_it_goes_away_or_a_better_one_appears() {
    let (loc, runner, fs) = rig(
        &["/app/ffmpeg/ffmpeg", "/usr/local/bin/ffmpeg", "/me/ffmpeg"],
        &[
            ("/app/ffmpeg/ffmpeg", Some(BANNER)),
            ("/usr/local/bin/ffmpeg", Some(BANNER)),
            ("/me/ffmpeg", Some(BANNER)),
        ],
    );
    let first = loc.check(false, "");
    // Same answer from the fast path, no second probe
    assert_eq!(loc.still_ready(&first, false, ""), first);
    assert_eq!(runner.probed(), ["/app/ffmpeg/ffmpeg"]);
    // The app copy is deleted: the PATH copy needs a real probe
    fs.delete(Path::new("/app/ffmpeg/ffmpeg")).unwrap();
    let second = loc.still_ready(&first, false, "");
    assert!(matches!(second, FfmpegStatus::Ready { ref path, .. } if path == "/usr/local/bin/ffmpeg"));
    assert_eq!(runner.probed(), ["/app/ffmpeg/ffmpeg", "/usr/local/bin/ffmpeg"]);
    // A custom path now comes first, so the cached copy is no longer the answer
    let third = loc.still_ready(&second, true, "/me/ffmpeg");
    assert!(
        matches!(third, FfmpegStatus::Ready { ref path, location: Location::Custom, .. } if path == "/me/ffmpeg")
    );
    // A status that was never ready always probes
    assert_eq!(loc.still_ready(&FfmpegStatus::Missing, true, "/me/ffmpeg"), third);
}
