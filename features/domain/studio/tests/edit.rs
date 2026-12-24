//! Edits, undo and inserting a recording, over real files and a real FFmpeg (plan v8 U-14, U-19, U-20). Without an installed FFmpeg
//! the tests say so and stop.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_cursor_telemetry::{from_json, telemetry_path};
use sx_feature_studio::decode::FrameSource;
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::{Studio, StudioState};
use sx_hotkeys_model::{EditorAction, EditorKey};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer, KernelBuilder};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;

/// Holds the settings document.
struct Settings(Value);
impl Feature for Settings {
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
                menu_settings: self.0.clone(),
                ..AppConfigView::default()
            },
        )
    }
}

struct Rig {
    k: TestKernel,
    hub: Arc<StudioHub>,
    ffmpeg: String,
    /// A folder of its own with the fixture recording `take.mkv`.
    folder: PathBuf,
}

/// The feature over real files. `None` without FFmpeg.
fn rig(name: &str, settings: Value) -> Option<Rig> {
    let folder = std::env::temp_dir().join(format!("sx-studio-edit-{}-{name}", std::process::id()));
    rig_in(&folder, settings)
}

/// The same in a folder that may be there already, as after a restart.
fn rig_in(folder: &Path, settings: Value) -> Option<Rig> {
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
    let folder = folder.to_path_buf();
    // A folder with a copy of the recording and its telemetry
    std::fs::create_dir_all(&folder).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio");
    let video = folder.join("take.mkv");
    std::fs::copy(fixtures.join("screen-720p30-10s.mkv"), &video).unwrap();
    std::fs::copy(
        fixtures.join("clicks.cursor.json"),
        telemetry_path(&video.to_string_lossy()),
    )
    .unwrap();
    let hub = StudioHub::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(move |_| Some(ffmpeg.to_owned())),
    );
    let k = TestKernel::with(
        KernelBuilder::new()
            .add(Studio::new(Arc::clone(&hub)).with_personal_folder(&folder))
            .add(Settings(settings)),
    )
    .platform(fake_platform())
    .start()
    .unwrap();
    Some(Rig {
        k,
        hub,
        ffmpeg: ffmpeg.to_owned(),
        folder,
    })
}

impl Rig {
    fn run(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    fn state(&self) -> StudioState {
        self.k.view().get::<StudioState>().unwrap().clone()
    }

    /// The clips as start, end and start in the recording.
    fn clips(&self) -> Vec<(i64, i64, i64)> {
        let project = self.state().project.unwrap();
        let clips = project.editor.clips.iter();
        clips.map(|c| (c.start_ms, c.end_ms, c.source_start())).collect()
    }
}

/// U-14 step 6: a new recording gets the suggested zooms when the setting is on, and only a new one. The fixture has clicks around
/// 1.1, 4 and 8 s and a mark at 6 s. Covers: [F-RL-TL-04]
#[test]
fn a_new_recording_can_open_with_its_zooms() {
    // On, off, and a file that is no new session
    for (on, file, count) in [
        (true, "take.session.json", 4),
        (false, "take.session.json", 0),
        (true, "take.mkv", 0),
    ] {
        // Nothing to test without FFmpeg
        let Some(mut r) = rig(&format!("zoom-{on}-{file}"), json!({ "StudioAutoZoom": on })) else {
            return;
        };
        let session = json!({ "version": 2, "videoFileName": "take.mkv" });
        std::fs::write(r.folder.join("take.session.json"), session.to_string()).unwrap();
        let path = r.folder.join(file);
        r.run("studio.open", json!({ "path": path }));
        let project = r.state().project.unwrap();
        assert_eq!(project.editor.zooms.len(), count, "{on} {file}");
        // They were there from the start: nothing to take back
        assert!(!r.state().can_undo);
        std::fs::remove_dir_all(&r.folder).unwrap();
    }
}

/// U-19 through the commands: an edit, undo, redo, a refused edit; the preview has the new length. Covers: [F-RL-TL-10]
#[test]
fn edits_can_be_taken_back() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("undo", json!({})) else {
        return;
    };
    let path = r.folder.join("take.mkv");
    r.run("studio.open", json!({ "path": path }));
    let full = r.state().duration_ms;
    let new = r.run("studio.edit", json!({ "op": "splitClip", "at": 4000 }));
    let id = new["id"].as_str().unwrap().to_owned();
    r.run("studio.edit", json!({ "op": "deleteClip", "id": id }));
    assert_eq!(r.clips(), [(0, 4000, 0)]);
    assert_eq!(r.state().duration_ms, 4000);
    r.run("studio.seek", json!({ "ms": 9000 }));
    assert_eq!(r.hub.position_ms(), 4000);
    r.run("studio.undo", json!({}));
    assert_eq!((r.clips().len(), r.state().duration_ms), (2, full));
    r.run("studio.undo", json!({}));
    assert_eq!(r.clips().len(), 1);
    assert!(!r.state().can_undo && r.state().can_redo);
    r.run("studio.redo", json!({}));
    r.run("studio.redo", json!({}));
    assert_eq!((r.clips().len(), r.state().can_redo), (1, false));
    // A speed that is not offered: a reason, and no step
    r.run("studio.undo", json!({}));
    let zone = r.run("studio.edit", json!({ "op": "addSpeed", "at": 0 }));
    let refused = json!({ "op": "setSpeed", "id": zone["id"], "speed": 3.0 });
    let answer = r.run("studio.edit", refused);
    assert_eq!(answer["refused"], "studio-edit-bad-value");
    assert_eq!(r.state().notice, Some("studio-edit-bad-value"));
    r.run("studio.undo", json!({}));
    assert!(r.state().project.unwrap().editor.speeds.is_empty());
    // The look is no step of the timeline and keeps what is not named
    let look = json!({ "op": "setLook", "values": { "padding": { "top": 30.0 }, "cursorSize": 5.0 } });
    r.run("studio.edit", look);
    let project = r.state().project.unwrap();
    assert_eq!(
        (
            project.editor.frame.padding.top,
            project.editor.cursor.cursor_size
        ),
        (30.0, 5.0)
    );
    assert_eq!(r.clips().len(), 2);
    std::fs::remove_dir_all(&r.folder).unwrap();
}

/// IT-U20-1 and U-U20-4: a recording of 1280x720 in one of 1920x1080 gives a file of 1920x1080 as long as both, with the cursor of
/// both; undo takes the clip away and leaves the files. Covers: [F-RL-TL-11]
#[test]
fn another_recording_is_put_into_the_timeline() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("insert", json!({})) else {
        return;
    };
    let base = r.folder.join("base.mkv");
    let made = Command::new(&r.ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=1920x1080:r=30:d=2",
        ])
        .args(["-c:v", "libx264", "-preset", "ultrafast"])
        .arg(&base)
        .status()
        .unwrap();
    assert!(made.success());
    r.run("studio.open", json!({ "path": base }));
    assert_eq!(r.state().duration_ms, 2000);
    let other = r.folder.join("take.mkv");
    r.run("studio.insert", json!({ "path": other, "at": 0 }));
    let state = r.state();
    assert_eq!((state.notice, state.inserting), (None, false));
    let combined = PathBuf::from(&state.project.as_ref().unwrap().video_path);
    assert_eq!(combined, r.folder.join("base.media/combined-1.mkv"));
    let open = |file: &Path| FrameSource::open(Arc::new(NativeProcessRunner), &r.ffmpeg, file).unwrap();
    let (source, take) = (open(&combined), open(&other));
    assert_eq!((source.size(), source.sounds()), ((1920, 1080), take.sounds()));
    let sum = 2000 + take.duration_ms();
    assert!(
        source.duration_ms().abs_diff(sum) <= 40,
        "{} {sum}",
        source.duration_ms()
    );
    // The new clip comes first and shows what lies behind the old footage
    let length = i64::try_from(take.duration_ms()).unwrap();
    assert_eq!(r.clips(), [(0, length, 2000), (length, length + 2000, 0)]);
    // The picture 1 s into it is the one of the other recording at 1 s
    let difference = |a: &[u8], b: &[u8]| {
        let sum: u64 = a.iter().zip(b).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
        sum as f64 / a.len() as f64
    };
    let wanted = take.frame_at(1000, (320, 180)).unwrap();
    let shown = source.frame_at(3000, (320, 180)).unwrap();
    let old = source.frame_at(1000, (320, 180)).unwrap();
    let (right, wrong) = (
        difference(&wanted.rgba, &shown.rgba),
        difference(&wanted.rgba, &old.rgba),
    );
    assert!(right < 4.0 && wrong > 20.0, "{right:.1} {wrong:.1}");
    // The clicks came along, two seconds later
    let read = |file: &Path| {
        let text = std::fs::read_to_string(telemetry_path(&file.to_string_lossy())).unwrap();
        from_json(&text).unwrap()
    };
    let (new, before) = (read(&combined), read(&other));
    assert_eq!(new.len(), before.len());
    assert!((new[0].time_ms - before[0].time_ms - 2000.0).abs() < 1.0);
    let files = |r: &Rig| std::fs::read_dir(r.folder.join("base.media")).unwrap().count();
    assert_eq!(files(&r), 2);
    r.run("studio.undo", json!({}));
    assert_eq!((r.clips(), files(&r)), (vec![(0, 2000, 0)], 2));
    // The preview goes on with the new file
    let deadline = Instant::now() + Duration::from_secs(20);
    // The worker draws in its own time
    while r.hub.preview().is_none() {
        assert!(Instant::now() < deadline, "no picture");
        std::thread::sleep(Duration::from_millis(10));
    }
    // A file that is no recording says so
    r.run(
        "studio.insert",
        json!({ "path": r.folder.join("none.mkv"), "at": 0 }),
    );
    assert_eq!(r.state().notice, Some("studio-insert-failed"));
    assert!(!r.state().inserting);
    std::fs::remove_dir_all(&r.folder).unwrap();
}

/// U-31 step 1: the sound of a clip becomes a file under the silent clip, as fast and as long as the clip played it; one undo takes both
/// back. Covers: [F-RL-LK-14]
#[test]
fn a_clip_is_separated_from_its_sound() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("separate", json!({})) else {
        return;
    };
    let path = r.folder.join("take.mkv");
    r.run("studio.open", json!({ "path": path }));
    r.run("studio.edit", json!({ "op": "splitClip", "at": 4000 }));
    let clip = r.state().project.unwrap().editor.clips[0].id.clone();
    r.run(
        "studio.edit",
        json!({ "op": "setClipSpeed", "id": clip, "speed": 2.0 }),
    );
    r.run("studio.separate_audio", json!({ "id": clip }));
    let state = r.state();
    let editor = state.project.unwrap().editor.clone();
    assert_eq!(state.notice, None);
    assert_eq!((editor.clips[0].muted, editor.clips[1].muted), (true, false));
    let sound = &editor.audio[0];
    assert_eq!((sound.start_ms, sound.end_ms), (0, 2000));
    assert_eq!(
        Path::new(&sound.audio_path),
        r.folder.join("take.media/sound-1.m4a")
    );
    let probe = Command::new(r.ffmpeg.replace("ffmpeg", "ffprobe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(&sound.audio_path)
        .output()
        .unwrap();
    let seconds: f64 = String::from_utf8_lossy(&probe.stdout).trim().parse().unwrap();
    assert!((seconds - 2.0).abs() < 0.05, "{seconds}");
    // The silent clip has nothing left to separate
    r.run("studio.separate_audio", json!({ "id": clip }));
    assert_eq!(r.state().notice, Some("studio-separate-failed"));
    r.run("studio.undo", json!({}));
    let editor = r.state().project.unwrap().editor.clone();
    assert!(editor.audio.is_empty() && !editor.clips[0].muted);
    std::fs::remove_dir_all(&r.folder).unwrap();
}

/// A look saved in one project changes the picture of another one, also after a restart. Covers: [F-RL-LK-12]
#[test]
fn a_style_preset_goes_from_one_project_to_another() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("presets", json!({})) else {
        return;
    };
    let (first, second) = (r.folder.join("take.mkv"), r.folder.join("other.mkv"));
    std::fs::copy(&first, &second).unwrap();
    r.run("studio.open", json!({ "path": first }));
    r.run(
        "studio.edit",
        json!({ "op": "setLook", "values": { "cursorSize": 7.5 } }),
    );
    r.run("studio.preset_save", json!({ "name": "Big cursor" }));
    assert_eq!(r.state().notice, None);
    // The file is what the next start reads
    let file = r.folder.join("StudioStylePresets.json");
    assert!(std::fs::read_to_string(&file).unwrap().contains("Big cursor"));
    let folder = r.folder.clone();
    let mut r = rig_in(&folder, json!({})).unwrap();
    r.run("studio.open", json!({ "path": second }));
    let size = |r: &Rig| r.state().project.unwrap().editor.cursor.cursor_size;
    assert_eq!(size(&r), 3.0);
    r.run("studio.preset_apply", json!({ "name": "Big cursor" }));
    assert_eq!(size(&r), 7.5);
    r.run("studio.preset_delete", json!({ "name": "Big cursor" }));
    r.run("studio.preset_apply", json!({ "name": "Big cursor" }));
    assert_eq!(r.state().notice, Some("studio-preset-missing"));
    assert!(!std::fs::read_to_string(&file).unwrap().contains("Big cursor"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Another key is there after a restart, a taken one is refused; marks end with the recording. Covers: [F-RL-AP-06]
#[test]
fn a_changed_key_survives_a_restart() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("keys", json!({})) else {
        return;
    };
    let path = r.folder.join("take.mkv");
    r.run("studio.open", json!({ "path": path }));
    let split = |r: &Rig| r.state().shortcuts.key(EditorAction::SplitClip);
    r.run(
        "studio.set_key",
        json!({ "action": "splitClip", "key": { "key": "s", "ctrl": true } }),
    );
    assert_eq!((r.state().notice, split(&r)), (None, EditorKey::ctrl("s")));
    // The key of another action is refused
    r.run(
        "studio.set_key",
        json!({ "action": "splitClip", "key": { "key": "z" } }),
    );
    assert_eq!(
        (r.state().notice, split(&r)),
        (Some("studio-key-taken"), EditorKey::ctrl("s"))
    );
    r.run("studio.mark", json!({ "at": 1500 }));
    r.run("studio.mark", json!({ "at": 3000 }));
    r.run("studio.mark", json!({ "at": 1500 }));
    assert_eq!(r.state().marks, [3000]);
    let folder = r.folder.clone();
    let mut r = rig_in(&folder, json!({})).unwrap();
    r.run("studio.open", json!({ "path": path }));
    assert_eq!((split(&r), r.state().marks), (EditorKey::ctrl("s"), vec![]));
    r.run("studio.reset_keys", json!({}));
    assert_eq!(split(&r), EditorKey::ctrl("b"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// U-33 and U-35 through the commands: one step of the history each, a refused merge says why and changes nothing.
/// Covers: [F-RL-TL-10][F-RL-TL-12][F-RL-TL-13]
#[test]
fn the_selected_blocks_are_merged_copied_and_removed() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("selected", json!({})) else {
        return;
    };
    let path = r.folder.join("take.mkv");
    r.run("studio.open", json!({ "path": path }));
    let total = r.clips()[0].1;
    r.run("studio.edit", json!({ "op": "splitClip", "at": 4000 }));
    let ids: Vec<String> = {
        let project = r.state().project.unwrap();
        project.editor.clips.iter().map(|clip| clip.id.clone()).collect()
    };
    r.run("studio.pick", json!({ "kind": "clip", "id": ids[0] }));
    r.run(
        "studio.pick",
        json!({ "kind": "clip", "id": ids[1], "add": true }),
    );
    // Different speeds cannot be one clip
    r.run(
        "studio.edit",
        json!({ "op": "setClipSpeed", "id": ids[1], "speed": 2.0 }),
    );
    let (clips, notices) = (r.clips(), r.state().notices);
    r.run("studio.merge_selected", json!({}));
    assert_eq!(
        (r.state().notice, r.clips()),
        (Some("studio-merge-refused"), clips)
    );
    assert_eq!(r.state().notices, notices + 1);
    r.run("studio.undo", json!({}));
    r.run("studio.pick", json!({ "kind": "clip", "id": ids[0] }));
    r.run(
        "studio.pick",
        json!({ "kind": "clip", "id": ids[1], "add": true }),
    );
    r.run("studio.merge_selected", json!({}));
    assert_eq!((r.state().notice, r.clips()), (None, vec![(0, total, 0)]));
    // A new block is selected; its copy too
    r.run("studio.edit", json!({ "op": "addZoom", "at": 1000 }));
    let first = r.state().selection.zoom.unwrap();
    r.run("studio.copy", json!({}));
    r.run("studio.paste", json!({ "at": 6000 }));
    let zooms = |r: &Rig| {
        let project = r.state().project.unwrap();
        project
            .editor
            .zooms
            .iter()
            .map(|zoom| zoom.start_ms)
            .collect::<Vec<_>>()
    };
    assert_eq!(zooms(&r), [1000, 6000]);
    assert_ne!(r.state().selection.zoom, Some(first));
    r.run("studio.delete_selected", json!({}));
    assert_eq!((zooms(&r), r.state().selection), (vec![1000], Default::default()));
    r.run("studio.undo", json!({}));
    assert_eq!(zooms(&r), [1000, 6000]);
    std::fs::remove_dir_all(&r.folder).unwrap();
}
