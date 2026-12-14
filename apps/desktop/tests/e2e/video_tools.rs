//! E2E of the video converter window on the real app (plan B-39/B-41, card R8-10; flow FS-15, screen S-TOOL-14).
//!
//! Original: `VideoConverterForm`. Ported from: `$TS` `apps/desktop/e2e/cov-b-video-converter.test.ts`. FFmpeg is the
//! real one on the PATH (lavfi makes the input video); the conversion tests are skipped when it is not installed.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The FFmpeg of the machine, `None` when none runs.
fn ffmpeg() -> Option<PathBuf> {
    let found = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.exists());
    // A candidate that does not run is no FFmpeg
    found.filter(|p| {
        Command::new(p)
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

/// A playable 2-second video made by FFmpeg's test source.
fn make_video(program: &Path, folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    let status = Command::new(program)
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x48:rate=10",
            "-t",
            "2",
        ])
        .args(["-pix_fmt", "yuv420p"])
        .arg(&path)
        .status()
        .expect("ffmpeg starts");
    assert!(status.success(), "ffmpeg made no test video");
    path
}

/// The first file called `name` anywhere below `folder`, `None` when there is none.
fn find_below(folder: &Path, name: &str) -> Option<PathBuf> {
    // A folder that cannot be read has no such file
    let entries = std::fs::read_dir(folder).ok()?;
    // Every child is looked at, folders first by recursion
    for entry in entries.flatten() {
        let path = entry.path();
        // A sub-folder is searched, a file is compared by name
        if path.is_dir() {
            // The first hit below the sub-folder ends the search
            if let Some(found) = find_below(&path, name) {
                return Some(found);
            }
        } else if path.file_name().is_some_and(|n| n == name) {
            // A file with the wanted name is the answer
            return Some(path);
        }
    }
    None
}

/// The nodes of the converter window, `None` until it is drawn.
fn nodes(s: &mut Session) -> Option<Vec<Value>> {
    let tree = s.client.inspect("video-converter").ok()?;
    tree["nodes"].as_array().cloned()
}

/// The text of a node (label or value), `None` when the node is not drawn.
fn text_of(s: &mut Session, id: &str) -> Option<String> {
    let all = nodes(s)?;
    let node = all.iter().find(|n| n["id"].as_str() == Some(id))?;
    Some(
        node["value"]
            .as_str()
            .or_else(|| node["label"].as_str())
            .unwrap_or_default()
            .to_owned(),
    )
}

/// Opens the converter through its job and waits until the window draws.
fn open_converter(s: &mut Session) -> Result<(), String> {
    // The job opens the window; its status line is the first widget drawn
    when_idle(&mut s.client)?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "VideoConverter" }))?;
    wait_for(Duration::from_secs(20), "the converter window", || {
        text_of(s, "vc-status")
    })?;
    Ok(())
}

/// Replaces the text of a box of the window and commits with Tab.
fn type_into(s: &mut Session, id: &str, text: &str) -> Result<(), String> {
    // Focus the box and select what it holds, so the typed text replaces it instead of landing inside it
    s.client.call(
        "ui.text",
        json!({ "id": id, "viewport": "video-converter", "text": "" }),
    )?;
    s.client.call(
        "ui.key",
        json!({ "key": "A", "modifiers": ["command"], "viewport": "video-converter" }),
    )?;
    s.client
        .call("ui.text", json!({ "viewport": "video-converter", "text": text }))?;
    s.client
        .call("ui.key", json!({ "key": "Tab", "viewport": "video-converter" }))?;
    // The typed text reaches the state one frame later; a click right after would still see the old state
    std::thread::sleep(Duration::from_millis(300));
    Ok(())
}

/// Covers: [S-TOOL-14] [F-T-16] the idle window asks for a video, then a finished conversion reports the output (one
/// session test: the window state carries over between tests)
#[test]
fn the_idle_window_asks_for_a_video_and_a_conversion_reports_its_output() {
    // Without FFmpeg the conversion cannot run
    let Some(program) = ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        // Nothing to drive
        return;
    };
    run_test(&APP, &options(), "video_tools", "convert", |s| {
        let folder = s.personal_folder.clone();
        let input = make_video(&program, &folder, "done.mp4");
        let out = folder.join("done-out");
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        open_converter(s)?;
        // 1. Without a file the status asks for one
        let status = wait_for(Duration::from_secs(10), "the idle status", || {
            text_of(s, "vc-status").filter(|t| t == "Choose a video to get started.")
        })
        .map_err(|e| format!("{e} (status: {:?})", text_of(s, "vc-status")))?;
        assert_eq!(status, "Choose a video to get started.");
        // 2. The default encoder offers the quality slider, not the no-quality hint
        assert!(
            text_of(s, "vc-quality").is_some(),
            "no quality control for the default encoder"
        );
        assert!(
            text_of(s, "vc-no-quality").is_none(),
            "the no-quality hint shows for x264"
        );
        // 3. The input is read-only: Browse answers with the file; then a folder and a name are typed
        s.client.call(
            "platform.fake.dialogs.answer",
            json!({ "kind": "open", "path": input.to_string_lossy() }),
        )?;
        s.client.call(
            "ui.clickId",
            json!({ "id": "vc-browse", "viewport": "video-converter" }),
        )?;
        wait_for(Duration::from_secs(10), "the chosen input", || {
            text_of(s, "vc-status").filter(|t| t != "Choose a video to get started.")
        })?;
        type_into(s, "vc-folder", &out.to_string_lossy())?;
        type_into(s, "vc-name", "finished")?;
        // 4. Start encoding converts for real and the status names the file
        s.client.call(
            "ui.clickId",
            json!({ "id": "vc-start", "viewport": "video-converter" }),
        )?;
        let status = wait_for(Duration::from_secs(60), "the complete status", || {
            text_of(s, "vc-status").filter(|t| t.starts_with("Conversion complete"))
        })
        .map_err(|e| {
            format!(
                "{e} (status: {:?}, output: {:?})\n{}",
                text_of(s, "vc-status"),
                text_of(s, "vc-output-path"),
                s.log_tail(30)
            )
        })?;
        assert!(status.contains("finished.mp4"), "status: {status}");
        assert!(out.join("finished.mp4").exists(), "the converted file is missing");
        Ok(())
    })
    .unwrap();
}

/// The text of a node (label or value) in a window, `None` until it is drawn.
fn text_in(s: &mut Session, viewport: &str, id: &str) -> Option<String> {
    let tree = s.client.inspect(viewport).ok()?;
    let node = tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))?
        .clone();
    Some(
        node["value"]
            .as_str()
            .or_else(|| node["label"].as_str())
            .unwrap_or_default()
            .to_owned(),
    )
}

/// Whether a widget of a window is drawn and enabled.
fn enabled_in(s: &mut Session, viewport: &str, id: &str) -> bool {
    // A window without a tree has no widget
    let Ok(tree) = s.client.inspect(viewport) else {
        // No tree, no widget
        return false;
    };
    tree["nodes"]
        .as_array()
        .and_then(|nodes| nodes.iter().find(|n| n["id"].as_str() == Some(id)))
        .is_some_and(|n| n["enabled"].as_bool() == Some(true))
}

/// Waits until a widget is enabled.
fn wait_enabled(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(30), "the widget is enabled", || {
        enabled_in(s, viewport, id).then_some(())
    })
    .map_err(|e| format!("{e} ({viewport}/{id})"))
}

/// Clicks a widget of a window.
fn click_in(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": viewport }))?;
    Ok(())
}

/// Queues the answer of the next picker (`open`, `save` or `folder`).
fn answer(s: &mut Session, kind: &str, path: &Path) -> Result<(), String> {
    s.client.call(
        "platform.fake.dialogs.answer",
        json!({ "kind": kind, "path": path.to_string_lossy() }),
    )?;
    Ok(())
}

/// Opens a tool window through its job and waits until `probe` is drawn.
fn open_job(s: &mut Session, job: &str, viewport: &str, probe: &str) -> Result<(), String> {
    // Run the job, then wait for its probe widget
    when_idle(&mut s.client)?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
    wait_for(Duration::from_secs(20), "the window", || {
        text_in(s, viewport, probe)
    })?;
    Ok(())
}

/// A one-frame PNG made by FFmpeg's test source.
fn make_png(program: &Path, folder: &Path, name: &str, rate: u32) -> PathBuf {
    let path = folder.join(name);
    let status = Command::new(program)
        .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i"])
        .arg(format!("testsrc=size=32x32:rate={rate}"))
        .args(["-frames:v", "1"])
        .arg(&path)
        .status()
        .expect("ffmpeg starts");
    assert!(status.success(), "ffmpeg made no picture");
    path
}

/// Covers: [S-TOOL-15] [F-T-17] the thumbnailer makes a contact sheet from a chosen video with the real FFmpeg
#[test]
fn the_thumbnailer_creates_files_from_a_chosen_video() {
    // Without FFmpeg there is nothing to drive
    let Some(program) = ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    // The folder the app runs in: where the sheet went before the default location was the screenshots folder
    let stray = std::env::current_dir()
        .expect("a working folder")
        .join("thumb_Thumbnail.png");
    let _ = std::fs::remove_file(&stray);
    run_test(&APP, &options(), "video_tools", "thumbnailer", |s| {
        let video = make_video(&program, &s.personal_folder.clone(), "thumb.mp4");
        open_job(s, "VideoThumbnailer", "video-thumbnailer", "vth-status")?;
        s.client.call(
            "ui.resize",
            json!({ "width": 800, "height": 1100, "viewport": "video-thumbnailer" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        // 1. Browse picks the video, Create writes the files
        answer(s, "open", &video)?;
        click_in(s, "video-thumbnailer", "vth-browse")?;
        wait_enabled(s, "video-thumbnailer", "vth-create")?;
        click_in(s, "video-thumbnailer", "vth-create")?;
        // 2. The status counts the created files
        let status = wait_for(Duration::from_secs(90), "the created status", || {
            text_in(s, "video-thumbnailer", "vth-status").filter(|t| t.starts_with("Created"))
        })
        .map_err(|e| {
            let tree = s
                .client
                .inspect("video-thumbnailer")
                .unwrap_or_default()
                .to_string();
            let at = tree.find("vth-create").unwrap_or(0);
            format!(
                "{e}: {}\n{}",
                &tree[at.saturating_sub(300)..(at + 200).min(tree.len())],
                s.log_tail(30)
            )
        })?;
        assert!(status.contains("file"), "status: {status}");
        // 3. The default location is the screenshots folder (`$ORIG` `OpenVideoThumbnailer`): the sheet is below it
        let shots = s.personal_folder.join("Screenshots");
        assert!(
            find_below(&shots, "thumb_Thumbnail.png").is_some(),
            "no thumb_Thumbnail.png below {}",
            shots.display()
        );
        // 4. And nothing was written into the folder the app runs in
        assert!(!stray.exists(), "the sheet went to {}", stray.display());
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-TOOL-16] [F-T-18] the trimmer cuts a chosen video into a chosen file with the real FFmpeg
#[test]
fn the_trimmer_saves_a_cut_of_a_chosen_video() {
    // Without FFmpeg there is nothing to drive
    let Some(program) = ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    run_test(&APP, &options(), "video_tools", "trimmer", |s| {
        let folder = s.personal_folder.clone();
        let video = make_video(&program, &folder, "cut.mp4");
        let out = folder.join("cut-out.mp4");
        open_job(s, "VideoTrimmer", "video-trimmer", "vt-open")?;
        // 1. Open the video, then save: the save dialog answers with the target
        answer(s, "open", &video)?;
        click_in(s, "video-trimmer", "vt-open")?;
        wait_enabled(s, "video-trimmer", "vt-save")?;
        answer(s, "save", &out)?;
        click_in(s, "video-trimmer", "vt-save")?;
        // 2. The status names the file and it exists
        let status = wait_for(Duration::from_secs(90), "the saved status", || {
            text_in(s, "video-trimmer", "vt-status").filter(|t| t.starts_with("Saved"))
        })
        .map_err(|e| format!("{e}\n{}", s.log_tail(30)))?;
        assert!(status.contains("cut-out"), "status: {status}");
        assert!(out.exists(), "the trimmed file is missing");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-TOOL-17] [F-T-25] opening a video opens the player, which loads it with the real FFmpeg
#[test]
fn the_player_opens_on_a_video_and_loads_its_length() {
    // Without FFmpeg there is nothing to decode
    let Some(program) = ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    run_test(&APP, &options(), "video_tools", "player", |s| {
        let video = make_video(&program, &s.personal_folder.clone(), "play.mp4");
        when_idle(&mut s.client)?;
        trigger_job(
            &mut s.client,
            "video_player.open",
            json!({ "path": video.to_string_lossy() }),
        )?;
        // 1. The window opens with the play button once the length is known
        wait_for(Duration::from_secs(30), "the player window", || {
            text_in(s, "video-player", "vp-play")
        })?;
        // 2. The loading hint goes once FFmpeg reported the length
        wait_for(Duration::from_secs(30), "the loading hint goes", || {
            text_in(s, "video-player", "vp-loading").is_none().then_some(())
        })
        .map_err(|e| format!("{e}\n{}", s.log_tail(30)))?;
        Ok(())
    })
    .unwrap();
}

/// How many videos the player was asked to open since the app started (the state counts them; it never holds a path).
fn player_opens(s: &mut Session) -> Option<u64> {
    let state = s.client.call("state.inspect", json!({})).ok()?;
    state["slices"]["sx_feature_tools_video::player::PlayerState"]["opens"].as_u64()
}

/// Covers: [S-TOOL-17] [F-T-21] FR-60 / v4/03 M-2: a video file dropped on the player window opens like Open file: the player
/// loads the dropped one (the open count moves once) and the loading hint goes
/// Spec: `$TS video-player-window.tsx:103-108` (`onDrop` opens the first dropped path).
#[test]
fn a_video_dropped_on_the_player_opens_and_loads_it() {
    // Without FFmpeg there is nothing to decode
    let Some(program) = ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    run_test(&APP, &options(), "video_tools", "player_drop", |s| {
        let folder = s.personal_folder.clone();
        let first = make_video(&program, &folder, "first.mp4");
        let second = make_video(&program, &folder, "second.mp4");
        when_idle(&mut s.client)?;
        // 1. The player is open on the first video
        trigger_job(
            &mut s.client,
            "video_player.open",
            json!({ "path": first.to_string_lossy() }),
        )?;
        wait_for(Duration::from_secs(30), "the player window", || {
            text_in(s, "video-player", "vp-play")
        })?;
        wait_for(Duration::from_secs(30), "the first video loaded", || {
            text_in(s, "video-player", "vp-loading").is_none().then_some(())
        })?;
        let before = player_opens(s).ok_or("no player state")?;
        // 2. The second one is dropped on the window: it is opened once
        s.client.call(
            "ui.dropFiles",
            json!({ "paths": [second.to_string_lossy()], "viewport": "video-player" }),
        )?;
        wait_for(Duration::from_secs(20), "the dropped video opened", || {
            (player_opens(s) == Some(before + 1)).then_some(())
        })
        .map_err(|e| format!("{e}\n{}", s.log_tail(30)))?;
        // 3. It loads: the hint goes again
        wait_for(Duration::from_secs(30), "the dropped video loaded", || {
            text_in(s, "video-player", "vp-loading").is_none().then_some(())
        })
        .map_err(|e| format!("{e}\n{}", s.log_tail(30)))?;
        // 4. Nothing more opened on its own
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(
            player_opens(s),
            Some(before + 1),
            "the drop opened more than once"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-TOOL-18] [F-T-19] the GIF maker builds an animated GIF from two chosen pictures
#[test]
fn the_gif_maker_creates_a_gif_from_two_pictures() {
    // Without FFmpeg no test pictures can be made
    let Some(program) = ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    run_test(&APP, &options(), "video_tools", "gif_maker", |s| {
        let folder = s.personal_folder.clone();
        let a = make_png(&program, &folder, "a.png", 5);
        let b = make_png(&program, &folder, "b.png", 9);
        let out = folder.join("made.gif");
        when_idle(&mut s.client)?;
        trigger_job(&mut s.client, "gif_tools.open_maker", json!({}))?;
        wait_for(Duration::from_secs(20), "the maker window", || {
            text_in(s, "gif-maker", "gm-add")
        })?;
        s.client.call(
            "ui.resize",
            json!({ "width": 800, "height": 1100, "viewport": "gif-maker" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        // 1. Two pictures are added
        for picture in [&a, &b] {
            answer(s, "open", picture)?;
            click_in(s, "gif-maker", "gm-add")?;
            wait_for(Duration::from_secs(10), "the picture is listed", || {
                text_in(s, "gif-maker", "gm-count")
            })?;
        }
        // 2. The output is chosen and the GIF made
        answer(s, "save", &out)?;
        click_in(s, "gif-maker", "gm-browse")?;
        wait_for(Duration::from_secs(10), "the output path", || {
            text_in(s, "gif-maker", "gm-output").filter(|t| t.contains("made.gif"))
        })
        .map_err(|e| {
            format!(
                "{e}: {:?} {:?}",
                text_in(s, "gif-maker", "gm-output"),
                s.client.inspect("gif-maker").map(|t| t.to_string().len())
            )
        })?;
        wait_enabled(s, "gif-maker", "gm-create")?;
        click_in(s, "gif-maker", "gm-create")?;
        let status = wait_for(Duration::from_secs(60), "the created status", || {
            text_in(s, "gif-maker", "gm-status").filter(|t| t.starts_with("Animated GIF created"))
        })
        .map_err(|e| {
            format!(
                "{e}: {:?}\n{}",
                text_in(s, "gif-maker", "gm-status"),
                s.log_tail(30)
            )
        })?;
        assert!(status.contains("created"), "status: {status}");
        assert!(out.exists(), "the GIF is missing");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-TOOL-19] [F-T-20] the GIF trimmer cuts a chosen GIF into a chosen file
#[test]
fn the_gif_trimmer_saves_a_cut_of_a_chosen_gif() {
    // Without FFmpeg no test GIF can be made
    let Some(program) = ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    run_test(&APP, &options(), "video_tools", "gif_trimmer", |s| {
        let folder = s.personal_folder.clone();
        let gif = folder.join("src.gif");
        let made = Command::new(&program)
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=32x32:rate=10",
                "-t",
                "2",
            ])
            .arg(&gif)
            .status()
            .map_err(|e| e.to_string())?;
        assert!(made.success(), "ffmpeg made no GIF");
        let out = folder.join("cut.gif");
        open_job(s, "AnimatedGifTrimmer", "gif-trimmer", "gt-open")?;
        // 1. Open the GIF, then save with the save dialog answering
        answer(s, "open", &gif)?;
        click_in(s, "gif-trimmer", "gt-open")?;
        wait_enabled(s, "gif-trimmer", "gt-save")?;
        answer(s, "save", &out)?;
        click_in(s, "gif-trimmer", "gt-save")?;
        // 2. The status names the file and it exists
        wait_for(Duration::from_secs(90), "the saved status", || {
            text_in(s, "gif-trimmer", "gt-status").filter(|t| t.starts_with("Saved"))
        })
        .map_err(|e| format!("{e}\n{}", s.log_tail(30)))?;
        assert!(out.exists(), "the trimmed GIF is missing");
        Ok(())
    })
    .unwrap();
}

/// The options of an app whose personal folder starts with `seed` as `ApplicationConfig.json` (a fresh one when `None`).
fn restart_options(seed: Option<String>) -> SessionOptions {
    SessionOptions {
        seed: seed
            .map(|text| vec![("ApplicationConfig.json".to_owned(), text)])
            .unwrap_or_default(),
        ..options()
    }
}

/// Whether the check box `id` of `viewport` is ticked.
fn is_ticked(s: &mut Session, viewport: &str, id: &str) -> bool {
    let tree = s.client.inspect(viewport).unwrap_or_default();
    // The first node with this id carries the state
    tree["nodes"]
        .as_array()
        .and_then(|nodes| nodes.iter().find(|n| n["id"].as_str() == Some(id)))
        .is_some_and(|n| n["toggled"] == "True")
}

/// Covers: [S-TOOL-15] [F-T-17] [S-SET-01] the thumbnailer's count and random-frame choice are saved with the settings and shown again after a restart
#[test]
fn the_thumbnailers_options_survive_a_restart() {
    // Scenario: first run shows the defaults (9 thumbnails, no random frame), then the user changes both
    let mut first = Session::start(&restart_options(None)).unwrap();
    let saved = (|| -> Result<String, String> {
        open_job(&mut first, "VideoThumbnailer", "video-thumbnailer", "vth-status")?;
        first.client.call(
            "ui.resize",
            json!({ "width": 800, "height": 1100, "viewport": "video-thumbnailer" }),
        )?;
        first.client.settle(Duration::from_secs(5))?;
        assert_eq!(
            text_in(&mut first, "video-thumbnailer", "vth-count").as_deref(),
            Some("9")
        );
        assert!(!is_ticked(&mut first, "video-thumbnailer", "vth-random"));
        sx_e2e_client::editor::fill(&mut first.client, "video-thumbnailer", "vth-count", "5")?;
        first.client.call(
            "ui.key",
            json!({ "key": "Enter", "viewport": "video-thumbnailer" }),
        )?;
        click_in(&mut first, "video-thumbnailer", "vth-random")?;
        // The choices reach the settings file (the settings feature debounces the save)
        let file = first.personal_folder.join("ApplicationConfig.json");
        wait_for(Duration::from_secs(20), "the saved thumbnailer options", || {
            let text = std::fs::read_to_string(&file).ok()?;
            let doc: Value = serde_json::from_str(&text).ok()?;
            let saved = &doc["DefaultTaskSettings"]["ToolsSettings"]["VideoThumbnailOptions"];
            (saved["ThumbnailCount"] == 5 && saved["RandomFrame"] == true).then_some(text)
        })
    })();
    first.close();
    let saved = saved.unwrap();
    // Scenario: second run over the saved file shows them again
    let mut second = Session::start(&restart_options(Some(saved))).unwrap();
    let outcome = (|| -> Result<(), String> {
        open_job(&mut second, "VideoThumbnailer", "video-thumbnailer", "vth-status")?;
        wait_for(Duration::from_secs(10), "the saved count", || {
            (text_in(&mut second, "video-thumbnailer", "vth-count").as_deref() == Some("5")).then_some(())
        })?;
        wait_for(Duration::from_secs(10), "the saved switch", || {
            is_ticked(&mut second, "video-thumbnailer", "vth-random").then_some(())
        })
    })();
    second.close();
    outcome.unwrap();
}
