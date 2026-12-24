//! The export as a command: the job, its cancel, and the hand-over to the file task (plan v8 K-09), against a real FFmpeg.
//! Without an installed FFmpeg the tests say so and stop.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use sx_contracts::events::capture::FileCaptured;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::jobs::ExportStatus;
use sx_feature_studio::{Studio, StudioState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer, KernelBuilder};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;

/// The captured files the kernel announced: task, path and task settings.
type Captured = Arc<Mutex<Vec<(u64, String, Option<Value>)>>>;

/// Holds the settings document and listens as the tasks feature does.
struct Probe(Captured);
impl Feature for Probe {
    fn id(&self) -> &'static str {
        "probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(
            true,
            AppConfigView {
                menu_settings: json!({ "DefaultTaskSettings": { "AfterCaptureJob": "UploadImageToHost" } }),
                ..AppConfigView::default()
            },
        )?;
        // The tasks feature starts its file task from this event
        let captured = Arc::clone(&self.0);
        ins.subscribe::<FileCaptured>(move |e, _view, _rx| {
            let file = (e.task.0, e.path.clone(), e.task_settings.clone());
            captured.lock().unwrap().push(file);
        });
        Ok(())
    }
}

/// The kernel with the fixture recording open, copied to a folder of its own.
fn open(name: &str) -> Option<(TestKernel, PathBuf, Captured)> {
    let ffmpeg = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    let Some(ffmpeg) = ffmpeg else {
        eprintln!("skipped: no FFmpeg installed");
        return None;
    };
    let folder = std::env::temp_dir().join(format!("sx-studio-job-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio/screen-720p30-10s.mkv");
    let video = folder.join("take.mkv");
    std::fs::copy(fixture, &video).unwrap();
    // Real processes and files, as in the app
    let hub = StudioHub::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(move |_| Some(ffmpeg.to_owned())),
    );
    let captured = Captured::default();
    let mut k = TestKernel::with(
        KernelBuilder::new()
            .add(Studio::new(hub))
            .add(Probe(Arc::clone(&captured))),
    )
    .platform(fake_platform())
    .start()
    .unwrap();
    k.dispatch_as(Origin::Ui, "studio.open", json!({ "path": video }))
        .unwrap();
    k.settle().unwrap();
    Some((k, folder, captured))
}

fn files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn status(k: &TestKernel) -> ExportStatus {
    k.view().get::<StudioState>().unwrap().export
}

/// A finished export stands beside the recording and is announced once as a captured file; a second one does not replace the first.
/// Covers: [F-RL-EX-06]
#[test]
fn a_finished_export_goes_to_the_file_task() {
    // Nothing to test without FFmpeg
    let Some((mut k, folder, captured)) = open("done") else {
        return;
    };
    // The second export finds the file of the first
    for _ in 0..2 {
        k.dispatch_as(Origin::Ui, "studio.export", json!({ "longest": 160, "fps": 5 }))
            .unwrap();
        k.settle().unwrap();
        assert_eq!(status(&k), ExportStatus::Done);
    }
    assert_eq!(files(&folder), ["take (2).mp4", "take.mkv", "take.mp4"]);
    // Two tasks, each with the after-capture tasks of the settings document
    let settings = Some(json!({ "AfterCaptureJob": "UploadImageToHost" }));
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let expected = [
        (1, path("take.mp4"), settings.clone()),
        (2, path("take (2).mp4"), settings),
    ];
    assert_eq!(*captured.lock().unwrap(), expected);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Cancel ends the job, leaves no file and starts no task. Covers: [F-RL-EX-06]
#[test]
fn a_cancelled_export_starts_no_task() {
    // Nothing to test without FFmpeg
    let Some((mut k, folder, captured)) = open("cancel") else {
        return;
    };
    k.dispatch_as(Origin::Ui, "studio.export", json!({ "longest": 640 }))
        .unwrap();
    assert_eq!(status(&k), ExportStatus::Running);
    // A second one is refused while it runs
    assert!(k.dispatch_as(Origin::Ui, "studio.export", json!({})).is_err());
    k.dispatch_as(Origin::Ui, "studio.export_cancel", json!({}))
        .unwrap();
    k.settle().unwrap();
    assert_eq!(status(&k), ExportStatus::Cancelled);
    assert_eq!(files(&folder), ["take.mkv"]);
    assert!(captured.lock().unwrap().is_empty());
    std::fs::remove_dir_all(folder).unwrap();
}
