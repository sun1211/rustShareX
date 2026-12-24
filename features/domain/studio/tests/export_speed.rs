//! How long the export takes (plan v8 N-04). Not part of the usual run: a measurement needs an optimised build,
//! `cargo test --profile e2e -p sx-feature-studio --test export_speed -- --ignored --nocapture`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;
use sx_contracts::cancel::CancelToken;
use sx_cursor_telemetry::from_json;
use sx_feature_studio::export::{ExportJob, FileKind, export};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::process::ProcessRunner;
use sx_studio_model::{Project, suggest_zooms};

/// Ten seconds as FHD at 30 pictures a second, without and with the suggested zooms and their blur. The hash of the pictures shows
/// whether a faster export still writes the same ones. Covers: [F-RL-EX-01]
#[test]
#[ignore = "a measurement"]
fn ten_seconds_as_fhd() {
    let ffmpeg = "/opt/homebrew/bin/ffmpeg";
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio");
    let folder = std::env::temp_dir().join(format!("sx-export-speed-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // The telemetry lies beside the video, so that the cursor is drawn as well
    let video = folder.join("take.mkv");
    std::fs::copy(fixtures.join("screen-720p30-10s.mkv"), &video).unwrap();
    let telemetry = std::fs::read_to_string(fixtures.join("clicks.cursor.json")).unwrap();
    std::fs::write(folder.join("take.mkv.cursor.json"), &telemetry).unwrap();
    let samples = from_json(&telemetry).unwrap();
    // The same video without and with zooms
    for zoomed in [false, true] {
        let mut project = Project {
            video_path: video.to_string_lossy().into_owned(),
            ..Project::default()
        };
        let editor = &mut project.editor;
        // As the button in the editor does
        if zoomed {
            let found = suggest_zooms(
                &samples,
                &editor.clips,
                &editor.zooms,
                &editor.zoom_motion,
                10_000,
            );
            editor.add_suggested_zooms(&found.1);
        }
        let output = folder.join(format!("{zoomed}.mp4"));
        let job = ExportJob {
            ffmpeg: ffmpeg.to_owned(),
            project,
            longest: Some(1920),
            fps: 30,
            output: output.to_string_lossy().into_owned(),
            captions: false,
            kind: FileKind::Mp4(sx_ffmpeg::Packing::Steady),
        };
        let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
        let begun = Instant::now();
        export(
            &runner,
            &NativeFileSystem,
            &job,
            &CancelToken::default(),
            &mut |_| (),
        )
        .unwrap();
        let took = begun.elapsed().as_secs_f64();
        let mut hash = Command::new(ffmpeg);
        hash.args(["-v", "error", "-i"]).arg(&output);
        let hash = hash.args(["-map", "0:v", "-f", "md5", "-"]).output().unwrap();
        let zooms = job.project.editor.zooms.len();
        eprintln!(
            "{zooms} zooms: {took:.1} s, {}",
            String::from_utf8_lossy(&hash.stdout).trim()
        );
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
