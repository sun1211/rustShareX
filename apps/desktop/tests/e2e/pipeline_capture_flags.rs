//! After-capture flags on the real app (flow 06; plan B-15, card R5-19; `$TS` `pipeline-capture-flags.test.ts`).
//!
//! Each case sets the pipeline settings, takes one full-screen capture of the 320 x 200 fixture display and checks where
//! the result lands: the screenshots folder, the clipboard fake, the launcher fake and the generated file name.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use sx_e2e_client::harness::{screenshot_files, trigger_job};
use sx_e2e_client::pipeline::{capture_with, configure_pipeline, read_clipboard, saved_names, shell_log};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// A display-layout fixture folder of the repository.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
        .canonicalize()
        .expect("the fixture folder exists")
}

/// The app with the one-display fixture as its screen.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture("single").to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// The first bytes of a file.
fn head(path: &std::path::Path, n: usize) -> Vec<u8> {
    let bytes = std::fs::read(path).expect("the saved file is readable");
    bytes[..n.min(bytes.len())].to_vec()
}

/// Covers: [F-PIPE-03][F-PIPE-12][FS-06-01] SaveImageToFile writes the capture to the screenshots folder under the name pattern
#[test]
fn writes_the_capture_to_the_screenshots_folder_under_the_name_pattern() {
    run_test(&APP, &options(), "pipeline_capture_flags", "save", |s| {
        // 1. Only the save flag acts
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        // 2. One file under the pattern name
        assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-09][FS-06-01] CopyImageToClipboard puts the captured picture on the clipboard
#[test]
fn puts_the_captured_picture_on_the_clipboard() {
    run_test(&APP, &options(), "pipeline_capture_flags", "copy image", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        capture_with(&mut s.client, "CopyImageToClipboard")?;
        let clip = read_clipboard(&mut s.client)?;
        assert!(clip.has_image);
        // The capture is the 320 x 200 fixture display
        assert_eq!(clip.image_size, Some((320, 200)));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-17][FS-06-01] CopyFilePathToClipboard copies the saved file's full path as text
#[test]
fn copies_the_saved_files_full_path_as_text() {
    run_test(&APP, &options(), "pipeline_capture_flags", "copy path", |s| {
        // Save the file and copy its path, then the clipboard holds that path as text
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        capture_with(&mut s.client, "SaveImageToFile, CopyFilePathToClipboard")?;
        let saved = screenshot_files(&s.personal_folder);
        assert_eq!(
            read_clipboard(&mut s.client)?.text,
            Some(saved[0].to_string_lossy().into_owned())
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-18][FS-06-01] CopyFolderPathToClipboard copies the folder of the saved file as text
#[test]
fn copies_the_folder_of_the_saved_file_as_text() {
    run_test(&APP, &options(), "pipeline_capture_flags", "copy folder", |s| {
        // Save the file and copy its folder, then the clipboard holds the folder as text
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        capture_with(&mut s.client, "SaveImageToFile, CopyFolderPathToClipboard")?;
        let saved = screenshot_files(&s.personal_folder);
        let folder = saved[0].parent().expect("the file has a folder");
        assert_eq!(
            read_clipboard(&mut s.client)?.text,
            Some(folder.to_string_lossy().into_owned())
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-19][FS-06-01] ShowInExplorer reveals the saved file in the file manager
#[test]
fn reveals_the_saved_file_in_the_file_manager() {
    run_test(&APP, &options(), "pipeline_capture_flags", "reveal", |s| {
        // Save the file and ask to reveal it, then the shell fake saw exactly that path
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        capture_with(&mut s.client, "SaveImageToFile, ShowInExplorer")?;
        let reveals: Vec<String> = shell_log(&mut s.client)?
            .into_iter()
            .filter(|e| e.kind == "reveal")
            .map(|e| e.target)
            .collect();
        let saved: Vec<String> = screenshot_files(&s.personal_folder)
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        assert_eq!(reveals, saved);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-14][FS-06-01] SaveThumbnailImageToFile writes a thumbnail next to the picture as a JPEG with the suffix on the name
#[test]
fn writes_a_thumbnail_next_to_the_picture_as_a_jpeg_with_the_suffix_on_the_name() {
    run_test(&APP, &options(), "pipeline_capture_flags", "thumbnail", |s| {
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "thumbnailWidth": 80, "thumbnailHeight": 0, "thumbnailName": "-small" }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile, SaveThumbnailImageToFile")?;
        // The picture and its thumbnail sit side by side
        assert_eq!(saved_names(&s.personal_folder), ["shot-small.jpg", "shot.png"]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-14][FS-06-01] with ThumbnailCheckSize a picture smaller than the thumbnail is not thumbnailed
#[test]
fn with_thumbnail_check_size_a_picture_smaller_than_the_thumbnail_is_not_thumbnailed() {
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "thumbnail check",
        |s| {
            // The 320 x 200 capture is below the 400 px thumbnail width, so only the picture is written
            configure_pipeline(
                &mut s.client,
                &s.personal_folder,
                &json!({ "thumbnailWidth": 400, "thumbnailName": "-small", "thumbnailCheckSize": true }),
            )?;
            capture_with(&mut s.client, "SaveImageToFile, SaveThumbnailImageToFile")?;
            assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [F-PIPE-10][FS-06-01] PinToScreen opens a pin window with the captured picture
#[test]
fn opens_a_pin_window_with_the_captured_picture() {
    run_test(&APP, &options(), "pipeline_capture_flags", "pin", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // The capture is started without waiting: the open pin window keeps the UI from settling
        sx_e2e_client::pipeline::start_capture(&mut s.client, "PinToScreen")?;
        // The pin shows the 320 x 200 capture inside its frame (picture + 2 px border + 10 px shadow each side)
        let state = sx_e2e_client::pin::wait_new_pin(&mut s.client, 0)?;
        let size = sx_e2e_client::pin::size(&state);
        // The pin window is closed before the assert: the app is shared and an open pin keeps the UI busy for later cases
        trigger_job(&mut s.client, "pin.close_all", json!({}))?;
        assert_eq!(size, (344, 224));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-16][FS-06-01] CopyFileToClipboard puts the saved file (not its pixels) on the clipboard as a file reference
#[test]
fn puts_the_saved_file_not_its_pixels_on_the_clipboard_as_a_file_reference() {
    run_test(&APP, &options(), "pipeline_capture_flags", "copy file", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        capture_with(&mut s.client, "SaveImageToFile, CopyFileToClipboard")?;
        let clip = read_clipboard(&mut s.client)?;
        let saved = screenshot_files(&s.personal_folder);
        // The clipboard holds the path, not a picture
        assert_eq!(clip.files, [saved[0].to_string_lossy().into_owned()]);
        assert!(!clip.has_image);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-27][FS-06-03] auto JPEG over the size limit: a PNG above the limit is saved as JPEG, one below it stays PNG
#[test]
fn a_png_above_the_limit_is_saved_as_jpeg_one_below_it_stays_png() {
    run_test(&APP, &options(), "pipeline_capture_flags", "auto jpeg", |s| {
        // 1. Limit 0 KB: every PNG is above it
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "autoUseJpeg": true, "autoUseJpegSize": 0 }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        assert_eq!(saved_names(&s.personal_folder), ["shot.jpg"]);
        // 2. A limit far above the picture: PNG
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "autoUseJpeg": true, "autoUseJpegSize": 100_000 }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        assert!(saved_names(&s.personal_folder).contains(&"shot.png".to_owned()));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-27][FS-06-03] with auto quality the JPEG quality is searched to fit the limit
#[test]
fn with_auto_quality_the_jpeg_quality_is_searched_to_fit_the_limit() {
    run_test(&APP, &options(), "pipeline_capture_flags", "auto quality", |s| {
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "autoUseJpeg": true, "autoUseJpegSize": 0, "autoJpegQuality": true }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        let saved = screenshot_files(&s.personal_folder)
            .into_iter()
            .find(|f| f.extension().is_some_and(|e| e == "jpg"))
            .expect("a jpg was saved");
        // The JPEG signature
        assert_eq!(head(&saved, 3), [0xff, 0xd8, 0xff]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-26][FS-06-11] encoding by image format: JPEG, GIF, BMP and PNG are written with their own signature and extension
#[test]
fn jpeg_gif_bmp_and_png_are_written_with_their_own_signature_and_extension() {
    run_test(&APP, &options(), "pipeline_capture_flags", "encoding", |s| {
        let formats: [(&str, &str, &[u8]); 4] = [
            ("JPEG", "jpg", &[0xff, 0xd8, 0xff]),
            ("GIF", "gif", &[0x47, 0x49, 0x46]),
            ("BMP", "bmp", &[0x42, 0x4d]),
            ("PNG", "png", &[0x89, 0x50, 0x4e, 0x47]),
        ];
        // One capture per format; each file starts with the signature of its format
        for (format, ext, magic) in formats {
            configure_pipeline(
                &mut s.client,
                &s.personal_folder,
                &json!({ "imageFormat": format }),
            )?;
            capture_with(&mut s.client, "SaveImageToFile")?;
            let file = screenshot_files(&s.personal_folder)
                .into_iter()
                .find(|f| f.extension().is_some_and(|e| e == ext))
                .unwrap_or_else(|| panic!("no .{ext} file for {format}"));
            assert_eq!(head(&file, magic.len()), magic, "{format}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-PIPE-26][FS-06-11][F-SET-14] the image format chosen in the task settings (the settings document, not a test
/// command) decides what the next capture is saved as
#[test]
fn the_image_format_set_in_the_settings_document_decides_the_saved_file() -> Result<(), String> {
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "format document",
        |s| {
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            // One capture per format, each chosen the way the Image page chooses it
            for (format, ext, magic) in [
                ("JPEG", "jpg", &[0xff, 0xd8, 0xff][..]),
                ("GIF", "gif", &[0x47, 0x49, 0x46][..]),
            ] {
                set_application(
                    &mut s.client,
                    "DefaultTaskSettings.ImageSettings.ImageFormat",
                    json!(format),
                )?;
                capture_with(&mut s.client, "SaveImageToFile")?;
                // The newest file with the format's extension starts with its signature
                let file = screenshot_files(&s.personal_folder)
                    .into_iter()
                    .find(|f| f.extension().is_some_and(|e| e == ext))
                    .unwrap_or_else(|| panic!("no .{ext} file for {format}"));
                assert_eq!(head(&file, magic.len()), magic, "{format}");
            }
            // Restore the shared session's format
            set_application(
                &mut s.client,
                "DefaultTaskSettings.ImageSettings.ImageFormat",
                json!("PNG"),
            )?;
            Ok(())
        },
    )
}

/// Covers: [F-PIPE-26][FS-06-11][F-HK-01] FR-21 (ADR 0023): a workflow that owns its image settings saves its capture in its own
/// format (`jobs.run` resolves the workflow's sections, the capture carries them to its task) while a run without a workflow of
/// its own saves by the settings document, which is still PNG
#[test]
fn a_workflow_with_its_own_image_format_saves_in_that_format_and_the_default_run_does_not()
-> Result<(), String> {
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "workflow format",
        |s| {
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            // The workflow: its own after-capture job and its own image settings (JPEG)
            trigger_job(
                &mut s.client,
                "jobs.run",
                json!({ "job": "PrintScreen", "taskSettings": {
                    "UseDefaultAfterCaptureJob": false,
                    "AfterCaptureJob": "SaveImageToFile",
                    "UseDefaultImageSettings": false,
                    "ImageSettings": { "ImageFormat": "JPEG" },
                } }),
            )?;
            sx_e2e_client::harness::when_idle(&mut s.client)?;
            // A run with no workflow of its own: the document's PNG
            capture_with(&mut s.client, "SaveImageToFile")?;
            let files = screenshot_files(&s.personal_folder);
            let find = |ext: &str| files.iter().find(|f| f.extension().is_some_and(|e| e == ext));
            // Each file has the signature of its format
            let jpg = find("jpg").ok_or("the workflow saved no .jpg")?;
            assert_eq!(head(jpg, 3), [0xff, 0xd8, 0xff], "the workflow's file");
            let png = find("png").ok_or("the default run saved no .png")?;
            assert_eq!(head(png, 4), [0x89, 0x50, 0x4e, 0x47], "the default run's file");
            Ok(())
        },
    )
}

/// Covers: [F-PIPE-28][FS-06-06] FR-21 (`$ORIG` `TaskHelpers.GetScreenshotsFolder`): a workflow that overrides the screenshots
/// folder saves its capture into that folder (the whole folder, not below the screenshots root), while a run with no workflow
/// of its own keeps saving under the root
#[test]
fn a_workflow_with_its_own_screenshots_folder_saves_there_and_the_default_run_does_not() -> Result<(), String>
{
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "workflow folder",
        |s| {
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            let own = s.personal_folder.join("WorkflowShots");
            // 1. The default run: its file lands under the screenshots root, and the workflow's folder does not exist yet
            capture_with(&mut s.client, "SaveImageToFile")?;
            let under_root = screenshot_files(&s.personal_folder).len();
            assert_eq!(under_root, 1, "the default run's file");
            assert!(
                !own.exists(),
                "the workflow's folder exists before the workflow ran"
            );
            // 2. The workflow names its own folder (a fixed one): the file is there and the root gets no second file
            trigger_job(
                &mut s.client,
                "jobs.run",
                json!({ "job": "PrintScreen", "taskSettings": {
                    "UseDefaultAfterCaptureJob": false,
                    "AfterCaptureJob": "SaveImageToFile",
                    "OverrideScreenshotsFolder": true,
                    "ScreenshotsFolder": own.to_string_lossy(),
                } }),
            )?;
            sx_e2e_client::harness::when_idle(&mut s.client)?;
            // The workflow's folder holds exactly one picture
            let saved: Vec<_> = std::fs::read_dir(&own)
                .map_err(|e| format!("the workflow's folder {own:?}: {e}"))?
                .flatten()
                .map(|entry| entry.path())
                .collect();
            assert_eq!(saved.len(), 1, "{saved:?}");
            assert_eq!(head(&saved[0], 4), [0x89, 0x50, 0x4e, 0x47], "a PNG");
            // The screenshots root has still only the default run's file
            assert_eq!(screenshot_files(&s.personal_folder).len(), under_root);
            Ok(())
        },
    )
}

/// Sets one application setting through the settings command and waits for the host to hand it to the pipeline.
fn set_application(
    client: &mut sx_e2e_client::Client,
    path: &str,
    value: serde_json::Value,
) -> Result<(), String> {
    trigger_job(
        client,
        "settings.set",
        json!({ "section": "application", "path": path, "value": value }),
    )?;
    // The runtime settings host applies the edit on the next frame
    std::thread::sleep(std::time::Duration::from_millis(500));
    Ok(())
}

/// Covers: [F-PIPE-28][FS-06-06] screenshots folder: the sub-folder pattern names the folder under the screenshots root
#[test]
fn the_sub_folder_pattern_names_the_folder_under_the_screenshots_root() -> Result<(), String> {
    run_test(&APP, &options(), "pipeline_capture_flags", "sub folder", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // 1. The application setting names the folder under the root (%y is the four-digit year)
        set_application(&mut s.client, "SaveImageSubFolderPattern", json!("daily-%y"))?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        let saved = screenshot_files(&s.personal_folder);
        assert_eq!(saved.len(), 1, "{saved:?}");
        let folder = saved[0]
            .parent()
            .and_then(|p| p.file_name())
            .unwrap()
            .to_string_lossy()
            .into_owned();
        // 2. daily- followed by four digits, directly under Screenshots
        assert!(
            folder.starts_with("daily-")
                && folder[6..].len() == 4
                && folder[6..].chars().all(|c| c.is_ascii_digit()),
            "{folder}"
        );
        assert_eq!(
            saved[0].parent().unwrap().parent().unwrap(),
            s.personal_folder.join("Screenshots")
        );
        // 3. Restore the shared session's setting
        set_application(&mut s.client, "SaveImageSubFolderPattern", json!("%y-%mo"))?;
        Ok(())
    })
}

/// Covers: [F-PIPE-28][FS-06-06] screenshots folder: a custom path is used; when it is missing the secondary path takes over
#[test]
fn a_custom_path_is_used_when_it_is_missing_the_secondary_path_takes_over() -> Result<(), String> {
    run_test(&APP, &options(), "pipeline_capture_flags", "custom path", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // 1. The primary folder does not exist, the secondary does; no sub-folder
        let secondary = s.personal_folder.join("second");
        std::fs::create_dir_all(&secondary).map_err(|e| e.to_string())?;
        let missing = s.personal_folder.join("missing");
        set_application(&mut s.client, "SaveImageSubFolderPattern", json!(""))?;
        set_application(
            &mut s.client,
            "CustomScreenshotsPath",
            json!(missing.to_string_lossy()),
        )?;
        set_application(
            &mut s.client,
            "CustomScreenshotsPath2",
            json!(secondary.to_string_lossy()),
        )?;
        set_application(&mut s.client, "UseCustomScreenshotsPath", json!(true))?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        // 2. The picture is in the secondary folder
        let in_secondary = std::fs::read_dir(&secondary).map_err(|e| e.to_string())?.count();
        assert_eq!(in_secondary, 1);
        assert!(!missing.exists());
        // 3. Restore the shared session's settings
        set_application(&mut s.client, "UseCustomScreenshotsPath", json!(false))?;
        set_application(&mut s.client, "CustomScreenshotsPath", json!(""))?;
        set_application(&mut s.client, "CustomScreenshotsPath2", json!(""))?;
        set_application(&mut s.client, "SaveImageSubFolderPattern", json!("%y-%mo"))?;
        Ok(())
    })
}

/// Covers: [F-PIPE-28][FS-06-06] `$ORIG` `FileHelpers.GetAbsolutePath`: a workflow screenshots folder written with a `%Variable%`
/// is expanded (`%MyDocuments%` is the Documents folder), so the file lands in the expanded folder and no folder named
/// `%MyDocuments%` is made
#[test]
fn a_workflow_folder_with_a_variable_is_expanded_before_the_capture_is_saved() -> Result<(), String> {
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "workflow variable",
        |s| {
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            // 1. The folder is written with the variable; the session's Documents folder is below the personal folder
            let expanded = s.personal_folder.join("Documents").join("WorkflowVar");
            trigger_job(
                &mut s.client,
                "jobs.run",
                json!({ "job": "PrintScreen", "taskSettings": {
                "UseDefaultAfterCaptureJob": false,
                "AfterCaptureJob": "SaveImageToFile",
                "OverrideScreenshotsFolder": true,
                "ScreenshotsFolder": "%MyDocuments%/WorkflowVar",
            } }),
            )?;
            sx_e2e_client::harness::when_idle(&mut s.client)?;
            // 2. The picture is in the expanded folder
            let saved: Vec<_> = std::fs::read_dir(&expanded)
                .map_err(|e| format!("the expanded folder {expanded:?}: {e}"))?
                .flatten()
                .collect();
            assert_eq!(saved.len(), 1, "{saved:?}");
            // 3. Nothing was written to a folder named after the variable, in the working folder or below the personal folder
            assert!(!std::path::Path::new("%MyDocuments%").exists());
            assert!(!s.personal_folder.join("%MyDocuments%").exists());
            Ok(())
        },
    )
}

/// Covers: [F-PIPE-28][FS-06-06] a custom screenshots path written with a `%Variable%` is expanded when it is tested and used
#[test]
fn a_custom_path_with_a_variable_is_expanded_and_used_when_its_folder_exists() -> Result<(), String> {
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "custom variable",
        |s| {
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            // 1. The expanded folder exists; the path is stored with the variable
            let expanded = s.personal_folder.join("Documents").join("CustomVar");
            std::fs::create_dir_all(&expanded).map_err(|e| e.to_string())?;
            set_application(&mut s.client, "SaveImageSubFolderPattern", json!(""))?;
            set_application(
                &mut s.client,
                "CustomScreenshotsPath",
                json!("%MyDocuments%/CustomVar"),
            )?;
            set_application(&mut s.client, "UseCustomScreenshotsPath", json!(true))?;
            capture_with(&mut s.client, "SaveImageToFile")?;
            // 2. The picture is in the expanded folder, not in the default root
            let in_expanded = std::fs::read_dir(&expanded).map_err(|e| e.to_string())?.count();
            assert_eq!(in_expanded, 1);
            assert_eq!(screenshot_files(&s.personal_folder).len(), 0);
            // 3. Restore the shared session's settings
            set_application(&mut s.client, "UseCustomScreenshotsPath", json!(false))?;
            set_application(&mut s.client, "CustomScreenshotsPath", json!(""))?;
            set_application(&mut s.client, "SaveImageSubFolderPattern", json!("%y-%mo"))?;
            Ok(())
        },
    )
}

/// Covers: [F-PIPE-30][FS-06-01] thumbnails are JPEG 90: the thumbnail is a JPEG file
#[test]
fn the_thumbnail_is_a_jpeg_file() {
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "thumbnail jpeg",
        |s| {
            // Save the picture and its thumbnail, then the thumbnail is a JPEG file
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            capture_with(&mut s.client, "SaveImageToFile, SaveThumbnailImageToFile")?;
            let thumb = screenshot_files(&s.personal_folder)
                .into_iter()
                .find(|f| f.to_string_lossy().ends_with("-thumbnail.jpg"))
                .expect("a thumbnail was saved");
            assert_eq!(head(&thumb, 3), [0xff, 0xd8, 0xff]);
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [FS-06-04] file exists: Overwrite reuses the name, UniqueName appends a number, Cancel skips the save but the task finishes
#[test]
fn overwrite_reuses_the_name_unique_name_appends_a_number_cancel_skips_the_save_but_the_task_finishes() {
    run_test(&APP, &options(), "pipeline_capture_flags", "file exists", |s| {
        // 1. Seed shot.png
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        // 2. Overwrite: still one file
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "fileExistAction": "Overwrite" }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
        // 3. UniqueName: a second file with a number
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "fileExistAction": "UniqueName" }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        assert_eq!(saved_names(&s.personal_folder), ["shot (2).png", "shot.png"]);
        // 4. Cancel: no new file, and the capture's task still ended (capture_with waited for the idle queue)
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "fileExistAction": "Cancel" }),
        )?;
        capture_with(&mut s.client, "SaveImageToFile")?;
        assert_eq!(saved_names(&s.personal_folder), ["shot (2).png", "shot.png"]);
        Ok(())
    })
    .unwrap();
}

/// The app whose application folder is a scratch folder (its own session: the folder is set when the app starts).
static APP_EXE_DIR: FileSession = OnceLock::new();

/// The files directly inside a folder, sorted.
fn files_in(folder: &std::path::Path) -> Vec<PathBuf> {
    // A folder that does not exist holds nothing
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    files
}

/// Runs a screenshot with a workflow's own screenshots folder, written as `folder`, and saves it to a file.
fn save_with_folder(s: &mut sx_e2e_client::session::Session, folder: &str) -> Result<(), String> {
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    trigger_job(
        &mut s.client,
        "jobs.run",
        json!({ "job": "PrintScreen", "taskSettings": {
            "UseDefaultAfterCaptureJob": false,
            "AfterCaptureJob": "SaveImageToFile",
            "OverrideScreenshotsFolder": true,
            "ScreenshotsFolder": folder,
        } }),
    )?;
    sx_e2e_client::harness::when_idle(&mut s.client)
}

/// Covers: [F-PIPE-28][FS-06-06] a screenshots folder written with `%MyDocuments%` is the folder inside the documents folder
#[test]
fn a_screenshots_folder_with_a_variable_is_expanded_to_the_documents_folder() -> Result<(), String> {
    run_test(
        &APP,
        &options(),
        "pipeline_capture_flags",
        "folder variable",
        |s| {
            save_with_folder(s, "%MyDocuments%/VariableShots")?;
            // The documents folder of the test app is `Documents` inside its personal folder
            let saved = files_in(&s.personal_folder.join("Documents").join("VariableShots"));
            assert_eq!(saved.len(), 1, "{saved:?}");
            assert_eq!(head(&saved[0], 4), [0x89, 0x50, 0x4e, 0x47], "a PNG");
            // No literal `%MyDocuments%` folder was made anywhere the app works
            assert!(!s.personal_folder.join("%MyDocuments%").exists());
            Ok(())
        },
    )
}

/// Covers: [F-PIPE-28][FS-06-06] a relative screenshots folder starts at the application's folder
#[test]
fn a_relative_screenshots_folder_starts_at_the_application_folder() -> Result<(), String> {
    // The application folder of this app is a scratch folder, so nothing is written next to the real executable
    let exe_dir = std::env::temp_dir().join(format!("sharex-exe-{}", std::process::id()));
    std::fs::create_dir_all(&exe_dir).map_err(|e| e.to_string())?;
    let mut with_exe_dir = options();
    with_exe_dir.env.push((
        "SHAREX_E2E_EXE_DIR".to_owned(),
        exe_dir.to_string_lossy().into_owned(),
    ));
    let result = run_test(
        &APP_EXE_DIR,
        &with_exe_dir,
        "pipeline_capture_flags",
        "relative folder",
        |s| {
            save_with_folder(s, "RelativeShots")?;
            let saved = files_in(&exe_dir.join("RelativeShots"));
            assert_eq!(saved.len(), 1, "{saved:?}");
            // The folder was not made at the process's working folder
            assert!(!s.personal_folder.join("RelativeShots").exists());
            Ok(())
        },
    );
    let _ = std::fs::remove_dir_all(&exe_dir);
    result
}
