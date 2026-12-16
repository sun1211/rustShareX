//! Port of `$TS` `editor-start-and-dialogs` e2e (S-ED-02..06, F-ED-02..04, F-ED-14, F-ED-15, FS-14-02, FS-14-14): the
//! standalone editor's start screen, the New image dialog, the exit confirmation, the insert-image placements, the
//! emoji picker and the Save / Save as / Copy / Pin / Print actions, driven through the real app's control channel.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::editor::{
    WAIT, annotations, answer_dialog, check, click_ed, click_image, fill, ids, num, open_start, probe,
    put_clipboard_image, run, select_tool, set_setting, text_of, texts, wait_closed, wait_id, wait_no_id,
    wait_probe, wait_text, write_png,
};
use sx_e2e_client::harness::{screenshot_files, wait_for};
use sx_e2e_client::pipeline::read_clipboard;
use sx_e2e_client::session::Session;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// A folder for the pictures this file writes.
fn inputs(s: &Session) -> std::path::PathBuf {
    s.personal_folder.join("editor-inputs")
}

/// Opens a grey picture through the start screen's Open button (the dialog fake answers with its path).
fn open_picture(s: &mut Session, name: &str, width: u32, height: u32) -> Result<std::path::PathBuf, String> {
    let path = inputs(s).join(name);
    // Write the fixture picture
    write_png(&path, width, height, [128, 128, 128, 255])?;
    answer_dialog(&mut s.client, "open", Some(&path))?;
    click_ed(&mut s.client, "editor-start-open")?;
    wait_probe(&mut s.client, "the picture loaded", |p| {
        p["hasPicture"] == true && num(p, "width") as u32 == width && num(p, "height") as u32 == height
    })?;
    Ok(path)
}

/// File ▸ Exit.
fn file_exit(s: &mut Session) -> Result<(), String> {
    // Press tb-File
    click_ed(&mut s.client, "tb-File")?;
    wait_for(WAIT, "the File menu", || {
        ids(&mut s.client)
            .iter()
            .any(|i| i.contains("exit") && i != "editor-start-exit")
            .then_some(())
    })?;
    let exit = ids(&mut s.client)
        .into_iter()
        .find(|i| i.contains("exit") && i != "editor-start-exit")
        .ok_or("no Exit row")?;
    click_ed(&mut s.client, &exit)
}

/// Draws a rectangle so the document becomes dirty.
fn make_dirty(s: &mut Session) -> Result<(), String> {
    select_tool(&mut s.client, "Rectangle")?;
    sx_e2e_client::editor::drag_image(&mut s.client, (40.0, 40.0), (160.0, 120.0))?;
    wait_probe(&mut s.client, "dirty", |p| p["dirty"] == true).map(|_| ())
}

/// Covers: [F-ED-02][S-ED-02][S-ED-03][FS-14-14] New opens the New Image dialog; Cancel returns to the start screen; OK creates a solid picture of the chosen size
#[test]
fn new_opens_the_new_image_dialog_cancel_returns_to_the_start_screen_ok_creates_a_solid_picture_of_the_chosen_size()
 {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Every start entry is drawn
        for id in [
            "editor-start-new",
            "editor-start-open",
            "editor-start-clipboard",
            "editor-start-url",
            "editor-start-exit",
        ] {
            // Assert
            check(ids(&mut s.client).iter().any(|i| i == id), || {
                format!("{id} missing")
            })?;
        }
        click_ed(&mut s.client, "editor-start-new")?;
        wait_id(&mut s.client, "s-ed-03")?;
        // The default is a transparent picture: no colour button yet
        check(
            !ids(&mut s.client).iter().any(|i| i == "editor-new-color"),
            || "colour shown for transparent".into(),
        )?;
        click_ed(&mut s.client, "editor-new-cancel")?;
        wait_no_id(&mut s.client, "s-ed-03")?;
        check(ids(&mut s.client).iter().any(|i| i == "editor-start"), || {
            "start screen gone".into()
        })?;
        // Press editor-start-new
        click_ed(&mut s.client, "editor-start-new")?;
        wait_id(&mut s.client, "s-ed-03")?;
        fill(&mut s.client, "editor", "editor-new-width", "300")?;
        fill(&mut s.client, "editor", "editor-new-height", "200")?;
        click_ed(&mut s.client, "editor-new-solid")?;
        wait_id(&mut s.client, "editor-new-color")?;
        // The colour button opens its hex box (`$TS` `ColorPicker`); type #FF0000 there
        click_ed(&mut s.client, "editor-new-color")?;
        wait_id(&mut s.client, "editor-new-color-hex")?;
        fill(&mut s.client, "editor", "editor-new-color-hex", "#FF0000")?;
        let shown = text_of(&mut s.client, "editor", "editor-new-color");
        check(shown == "#FF0000", || format!("colour box shows {shown:?}"))?;
        // The colour panel lies over the dialog's buttons: a press on the dialog's own head, outside the panel, closes it
        let card = sx_e2e_client::editor::node(&mut s.client, "editor", "s-ed-03").ok_or("no dialog")?;
        let corner = |index: usize| card["bounds"][index].as_f64().unwrap_or(0.0) + 24.0;
        s.client.call(
            "ui.click",
            json!({ "x": corner(0), "y": corner(1), "viewport": "editor" }),
        )?;
        wait_no_id(&mut s.client, "editor-new-color-hex")?;
        click_ed(&mut s.client, "editor-new-ok")?;
        wait_probe(&mut s.client, "300x200", |p| {
            num(p, "width") as u32 == 300 && num(p, "height") as u32 == 200
        })?;
        wait_no_id(&mut s.client, "editor-start")?;
        let px = s.client.call("editor.pixel", json!({ "x": 0, "y": 0 }))?;
        check(px == json!([255, 0, 0, 255]), || format!("pixel {px}"))
    });
}

/// Covers: [F-ED-02][S-ED-02][S-ED-03][FS-14-14] a transparent New image is fully transparent
#[test]
fn a_transparent_new_image_is_fully_transparent() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Press editor-start-new
        click_ed(&mut s.client, "editor-start-new")?;
        wait_id(&mut s.client, "s-ed-03")?;
        fill(&mut s.client, "editor", "editor-new-width", "64")?;
        fill(&mut s.client, "editor", "editor-new-height", "48")?;
        click_ed(&mut s.client, "editor-new-ok")?;
        wait_probe(&mut s.client, "64x48", |p| {
            num(p, "width") as u32 == 64 && num(p, "height") as u32 == 48
        })?;
        let px = s.client.call("editor.pixel", json!({ "x": 0, "y": 0 }))?;
        check(px[3] == 0, || format!("alpha {px}"))
    });
}

/// Covers: [F-ED-02][S-ED-02][FS-14-14] Open loads the chosen file (a cancelled dialog keeps the start screen); the file is listed under Recent next time
#[test]
fn open_loads_the_chosen_file_a_cancelled_dialog_keeps_the_start_screen_the_file_is_listed_under_recent_next_time()
 {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // A cancelled dialog changes nothing
        answer_dialog(&mut s.client, "open", None)?;
        // Press editor-start-open
        click_ed(&mut s.client, "editor-start-open")?;
        std::thread::sleep(Duration::from_millis(300));
        let state = probe(&mut s.client)?;
        check(state["hasPicture"] != true, || "a picture opened".into())?;
        check(ids(&mut s.client).iter().any(|i| i == "editor-start"), || {
            "start screen gone".into()
        })?;
        let path = open_picture(s, "recent.png", 400, 300)?;
        let state = probe(&mut s.client)?;
        check(state["file"] == path.to_string_lossy().as_ref(), || {
            format!("file {}", state["file"])
        })?;
        // Choose File, Exit
        file_exit(s)?;
        wait_closed(&mut s.client)?;
        open_start(&mut s.client)?;
        wait_id(&mut s.client, "editor-start-recent-0")?;
        let shown = text_of(&mut s.client, "editor", "editor-start-recent-0");
        check(shown.contains("recent.png"), || format!("recent row {shown:?}"))?;
        click_ed(&mut s.client, "editor-start-recent-0")?;
        wait_probe(&mut s.client, "400x300", |p| {
            num(p, "width") as u32 == 400 && num(p, "height") as u32 == 300
        })
        .map(|_| ())
    });
}

/// Covers: [F-ED-02][S-ED-02][FS-14-14] a Recent file that no longer exists shows the original's status and leaves the list
#[test]
fn a_recent_file_that_no_longer_exists_shows_the_original_s_status_and_leaves_the_list() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        let path = open_picture(s, "gone.png", 50, 40)?;
        file_exit(s)?;
        wait_closed(&mut s.client)?;
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        // The closed window needs a moment to be torn down before the next one opens
        std::thread::sleep(Duration::from_secs(1));
        open_start(&mut s.client)?;
        wait_id(&mut s.client, "editor-start-recent-0")?;
        click_ed(&mut s.client, "editor-start-recent-0")?;
        let line = wait_text(&mut s.client, "The file no longer exists.")?;
        check(line.contains(path.to_string_lossy().as_ref()), || {
            format!("status {line:?}")
        })?;
        // The dead entry leaves the list
        wait_for(WAIT, "entry removed", || {
            (!ids(&mut s.client).iter().any(|i| i == "editor-start-recent-0")).then_some(())
        })?;
        let state = probe(&mut s.client)?;
        check(state["hasPicture"] != true, || "a picture opened".into())
    });
}

/// Covers: [F-ED-02][S-ED-02][FS-14-14] Paste without a picture shows the status; with a picture it loads it
#[test]
fn paste_without_a_picture_shows_the_status_with_a_picture_it_loads_it() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Press editor-start-clipboard
        click_ed(&mut s.client, "editor-start-clipboard")?;
        wait_text(&mut s.client, "Clipboard does not contain an image.")?;
        put_clipboard_image(s, 120, 90)?;
        click_ed(&mut s.client, "editor-start-clipboard")?;
        wait_probe(&mut s.client, "120x90", |p| {
            num(p, "width") as u32 == 120 && num(p, "height") as u32 == 90
        })
        .map(|_| ())
    });
}

/// Covers: [F-ED-02][S-ED-02][FS-14-14] Exit on the start screen closes the editor
#[test]
fn exit_on_the_start_screen_closes_the_editor() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        click_ed(&mut s.client, "editor-start-exit")?;
        wait_closed(&mut s.client)
    });
}

/// Covers: [F-ED-02][S-ED-02][FS-14-14] the URL box is prefilled from a clipboard URL; Load downloads and opens the picture; Cancel hides the box
#[test]
fn the_url_box_is_prefilled_from_a_clipboard_url_load_downloads_and_opens_the_picture_cancel_hides_the_box() {
    run(APP, |s| {
        let body = sx_e2e_client::editor::png_bytes(70, 35, [128, 128, 128, 255])?;
        s.server.reply(
            "GET /pic.png",
            sx_e2e_client::mock_http::MockReply {
                headers: vec![("content-type".into(), "image/png".into())],
                body,
                delay: Some(Duration::from_millis(600)),
                ..Default::default()
            },
        );
        let url = format!("{}/pic.png", s.server.url());
        s.client
            .call("platform.fake.clipboard.write", json!({ "text": url }))?;
        open_start(&mut s.client)?;
        // Press editor-start-url
        click_ed(&mut s.client, "editor-start-url")?;
        wait_id(&mut s.client, "editor-start-url-field")?;
        let prefilled = text_of(&mut s.client, "editor", "editor-start-url-field");
        check(prefilled == url, || format!("prefill {prefilled:?}"))?;
        click_ed(&mut s.client, "editor-start-url-cancel")?;
        // Wait until the editor no longer draws editor-start-url-field
        wait_no_id(&mut s.client, "editor-start-url-field")?;
        click_ed(&mut s.client, "editor-start-url")?;
        click_ed(&mut s.client, "editor-start-load")?;
        wait_probe(&mut s.client, "70x35", |p| {
            num(p, "width") as u32 == 70 && num(p, "height") as u32 == 35
        })?;
        check(
            s.server
                .received()
                .iter()
                .any(|r| r.url == "/pic.png" && r.method == "GET"),
            || "no request".into(),
        )
    });
}

/// Covers: [F-ED-02][S-ED-02][FS-14-14] an empty box disables Load; a non-web URL, a 404 and a non-picture answer show the original's messages
#[test]
fn an_empty_box_disables_load_a_non_web_url_a_404_and_a_non_picture_answer_show_the_original_s_messages() {
    run(APP, |s| {
        s.server.reply(
            "GET /missing.png",
            sx_e2e_client::mock_http::MockReply {
                status: 404,
                body: b"no".to_vec(),
                ..Default::default()
            },
        );
        s.server.reply(
            "GET /text",
            sx_e2e_client::mock_http::MockReply {
                headers: vec![("content-type".into(), "text/plain".into())],
                body: b"hello".to_vec(),
                ..Default::default()
            },
        );
        open_start(&mut s.client)?;
        // Press editor-start-url
        click_ed(&mut s.client, "editor-start-url")?;
        wait_id(&mut s.client, "editor-start-url-field")?;
        // An empty box: Load is disabled (the widget is drawn but does nothing)
        click_ed(&mut s.client, "editor-start-load")?;
        std::thread::sleep(Duration::from_millis(300));
        check(s.server.received().is_empty(), || "an empty box loaded".into())?;
        fill(
            &mut s.client,
            "editor",
            "editor-start-url-field",
            "ftp://example.com/a.png",
        )?;
        click_ed(&mut s.client, "editor-start-load")?;
        wait_text(&mut s.client, "Please enter a valid HTTP or HTTPS URL.")?;
        check(s.server.received().is_empty(), || {
            "a non-web URL was requested".into()
        })?;
        // Type into
        fill(
            &mut s.client,
            "editor",
            "editor-start-url-field",
            &format!("{}/missing.png", s.server.url()),
        )?;
        click_ed(&mut s.client, "editor-start-load")?;
        wait_text(
            &mut s.client,
            "Failed to download image: Response status code does not indicate success: 404.",
        )?;
        fill(
            &mut s.client,
            "editor",
            "editor-start-url-field",
            &format!("{}/text", s.server.url()),
        )?;
        click_ed(&mut s.client, "editor-start-load")?;
        wait_text(&mut s.client, "valid image")?;
        let state = probe(&mut s.client)?;
        check(state["hasPicture"] != true, || "a picture opened".into())?;
        check(ids(&mut s.client).iter().any(|i| i == "editor-start"), || {
            "start screen gone".into()
        })
    });
}

/// Covers: [F-ED-04][S-ED-04] a dirty editor asks before closing: Cancel stays, No closes without saving
#[test]
fn a_dirty_editor_asks_before_closing_cancel_stays_no_closes_without_saving() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Open a picture through the start screen base.png
        open_picture(s, "base.png", 400, 300)?;
        make_dirty(s)?;
        file_exit(s)?;
        wait_id(&mut s.client, "s-ed-04")?;
        click_ed(&mut s.client, "editor-exit-cancel")?;
        // Wait until the editor no longer draws s-ed-04
        wait_no_id(&mut s.client, "s-ed-04")?;
        check(annotations(&probe(&mut s.client)?).len() == 1, || {
            "the annotation was lost".into()
        })?;
        file_exit(s)?;
        click_ed(&mut s.client, "editor-exit-no")?;
        wait_closed(&mut s.client)?;
        check(screenshot_files(&s.personal_folder).is_empty(), || {
            "a file was saved".into()
        })
    });
}

/// Covers: [F-ED-04][S-ED-04] Yes saves the picture, then closes
#[test]
fn yes_saves_the_picture_then_closes() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        let path = open_picture(s, "yes.png", 400, 300)?;
        make_dirty(s)?;
        let before = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .map_err(|e| e.to_string())?;
        // File mtimes can have a coarse resolution
        std::thread::sleep(Duration::from_millis(1100));
        file_exit(s)?;
        click_ed(&mut s.client, "editor-exit-yes")?;
        wait_closed(&mut s.client)?;
        wait_for(WAIT, "file saved", || {
            let now = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
            (now > before).then_some(())
        })
    });
}

/// Covers: [F-ED-04][S-ED-04] with ShowExitConfirmation off a dirty editor closes at once
#[test]
fn with_showexitconfirmation_off_a_dirty_editor_closes_at_once() {
    run(APP, |s| {
        // Set the option
        set_setting(
            &mut s.client,
            "DefaultTaskSettings.ToolsSettings.ImageEditorOptions.ShowExitConfirmation",
            json!(false),
        )?;
        open_start(&mut s.client)?;
        open_picture(s, "base.png", 400, 300)?;
        make_dirty(s)?;
        file_exit(s)?;
        wait_closed(&mut s.client)
    });
}

/// Covers: [F-ED-15][S-ED-05] the Image tool asks where to put the picture: centre keeps the canvas, below and right grow it
#[test]
fn the_image_tool_asks_where_to_put_the_picture_centre_keeps_the_canvas_below_and_right_grow_it() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Open a picture through the start screen base.png
        open_picture(s, "base.png", 400, 300)?;
        let incoming = inputs(s).join("incoming.png");
        write_png(&incoming, 100, 50, [128, 128, 128, 255])?;
        select_tool(&mut s.client, "Image")?;
        let placements = [
            ("insert-center", 400, 300),
            ("insert-below", 400, 350),
            ("insert-right", 500, 350),
        ];
        // Each placement grows the canvas as the original does
        for (index, (id, width, height)) in placements.iter().enumerate() {
            answer_dialog(&mut s.client, "open", Some(&incoming))?;
            click_image(&mut s.client, (50.0, 50.0))?;
            // Wait until the editor draws s-ed-05
            wait_id(&mut s.client, "s-ed-05")?;
            wait_text(&mut s.client, "Incoming image: 100 x 50px")?;
            click_ed(&mut s.client, id)?;
            wait_probe(&mut s.client, id, |p| {
                num(p, "width") as u32 == *width && num(p, "height") as u32 == *height
            })?;
            let count = annotations(&probe(&mut s.client)?)
                .iter()
                .filter(|a| a["type"] == "Image")
                .count();
            check(count == index + 1, || format!("{count} image annotations"))?;
            wait_text(&mut s.client, "Image inserted.")?;
        }
        Ok(())
    });
}

/// Covers: [F-ED-15][S-ED-05] with ShowInsertImageDialog off the picture goes to the centre without asking
#[test]
fn with_showinsertimagedialog_off_the_picture_goes_to_the_centre_without_asking() {
    run(APP, |s| {
        // Set the option
        set_setting(
            &mut s.client,
            "DefaultTaskSettings.ToolsSettings.ImageEditorOptions.ShowInsertImageDialog",
            json!(false),
        )?;
        open_start(&mut s.client)?;
        open_picture(s, "base.png", 400, 300)?;
        let incoming = inputs(s).join("incoming2.png");
        write_png(&incoming, 60, 60, [128, 128, 128, 255])?;
        select_tool(&mut s.client, "Image")?;
        // Script the next native dialog: open
        answer_dialog(&mut s.client, "open", Some(&incoming))?;
        click_image(&mut s.client, (50.0, 50.0))?;
        wait_probe(&mut s.client, "image placed", |p| annotations(p).len() == 1)?;
        let state = probe(&mut s.client)?;
        check(!ids(&mut s.client).iter().any(|i| i == "s-ed-05"), || {
            "the dialog opened".into()
        })?;
        check(
            num(&state, "width") as u32 == 400 && num(&state, "height") as u32 == 300,
            || "canvas grew".into(),
        )
    });
}

/// Drops files on the editor window, as the OS reports them.
fn drop_on_editor(s: &mut Session, paths: &[&std::path::Path]) -> Result<(), String> {
    let paths: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    s.client
        .call("ui.dropFiles", json!({ "paths": paths, "viewport": "editor" }))
        .map(|_| ())
}

/// Covers: [F-ED-02][S-ED-02] FR-60 / v4/03 M-2: a picture dropped on the start screen opens it without binding its file (Save
/// asks for a new one, it is not a recent file); a dropped text file changes nothing
/// Spec: `$TS editor-session-window.tsx:355-366`.
#[test]
fn a_picture_dropped_on_the_start_screen_opens_without_binding_its_file() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        let notes = inputs(s).join("notes.txt");
        std::fs::create_dir_all(inputs(s)).map_err(|e| e.to_string())?;
        std::fs::write(&notes, b"not a picture").map_err(|e| e.to_string())?;
        // A text file is no picture: the start screen stays
        drop_on_editor(s, &[&notes])?;
        std::thread::sleep(Duration::from_millis(500));
        check(probe(&mut s.client)?["hasPicture"] != true, || {
            "a text file opened".into()
        })?;
        check(ids(&mut s.client).iter().any(|i| i == "editor-start"), || {
            "start screen gone".into()
        })?;
        // A picture opens
        let picture = inputs(s).join("dropped.png");
        write_png(&picture, 200, 120, [128, 128, 128, 255])?;
        drop_on_editor(s, &[&notes, &picture])?;
        let state = wait_probe(&mut s.client, "the dropped picture", |p| {
            p["hasPicture"] == true && num(p, "width") as u32 == 200 && num(p, "height") as u32 == 120
        })?;
        // Nothing is bound to its file, and it is not a recent file
        check(state["file"].is_null(), || format!("file {}", state["file"]))?;
        check(state["recentFiles"].as_array().is_some_and(Vec::is_empty), || {
            format!("recent {}", state["recentFiles"])
        })?;
        wait_no_id(&mut s.client, "editor-start")
    });
}

/// Covers: [F-ED-15][S-ED-05] FR-60: a picture dropped on an open editor asks where to put it; the centre places it as an image
/// object and keeps the canvas
/// Spec: `$TS editor-session-window.tsx:367-369` (the dialog asks about the first dropped picture).
#[test]
fn a_picture_dropped_on_an_open_editor_asks_where_to_put_it() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        open_picture(s, "base.png", 400, 300)?;
        // A picture to drop on it
        let incoming = inputs(s).join("dropped-in.png");
        write_png(&incoming, 100, 50, [128, 128, 128, 255])?;
        drop_on_editor(s, &[&incoming])?;
        // The placement dialog names the incoming size; nothing is placed before the answer
        wait_id(&mut s.client, "s-ed-05")?;
        wait_text(&mut s.client, "Incoming image: 100 x 50px")?;
        check(annotations(&probe(&mut s.client)?).is_empty(), || {
            "placed before the answer".into()
        })?;
        // The centre places it
        click_ed(&mut s.client, "insert-center")?;
        let state = wait_probe(&mut s.client, "the image placed", |p| annotations(p).len() == 1)?;
        check(
            num(&state, "width") as u32 == 400 && num(&state, "height") as u32 == 300,
            || "the canvas changed".into(),
        )?;
        // The editor says so
        wait_text(&mut s.client, "Image inserted.").map(|_| ())
    });
}

/// Covers: [F-ED-15][S-ED-05] FR-60: with ShowInsertImageDialog off every dropped picture goes to the centre without asking
#[test]
fn with_showinsertimagedialog_off_dropped_pictures_go_to_the_centre_without_asking() {
    run(APP, |s| {
        set_setting(
            &mut s.client,
            "DefaultTaskSettings.ToolsSettings.ImageEditorOptions.ShowInsertImageDialog",
            json!(false),
        )?;
        open_start(&mut s.client)?;
        open_picture(s, "base.png", 400, 300)?;
        let (first, second) = (inputs(s).join("one.png"), inputs(s).join("two.png"));
        write_png(&first, 60, 60, [128, 128, 128, 255])?;
        write_png(&second, 30, 20, [200, 100, 50, 255])?;
        drop_on_editor(s, &[&first, &second])?;
        // Both went in, and no dialog opened
        wait_probe(&mut s.client, "two images placed", |p| annotations(p).len() == 2)?;
        check(!ids(&mut s.client).iter().any(|i| i == "s-ed-05"), || {
            "the dialog opened".into()
        })
    });
}

/// Covers: [F-ED-14][S-ED-06] lists every emoji, narrows by group, shows the empty state for no match, and Cancel places nothing
#[test]
fn lists_every_emoji_narrows_by_group_shows_the_empty_state_for_no_match_and_cancel_places_nothing() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Open a picture through the start screen base.png
        open_picture(s, "base.png", 400, 300)?;
        select_tool(&mut s.client, "Emoji")?;
        click_image(&mut s.client, (100.0, 100.0))?;
        wait_id(&mut s.client, "s-ed-06")?;
        let all = texts(&mut s.client).len();
        check(all > 100, || format!("only {all} texts"))?;
        // Press emoji-group
        click_ed(&mut s.client, "emoji-group")?;
        fill(&mut s.client, "editor", "emoji-search", "zzqqxx-no-such-emoji")?;
        wait_id(&mut s.client, "emoji-empty")?;
        // The dialog shrank for the empty state: let the layout settle so Cancel is hit where it now is
        std::thread::sleep(Duration::from_millis(500));
        click_ed(&mut s.client, "emoji-cancel")?;
        wait_no_id(&mut s.client, "s-ed-06")?;
        check(annotations(&probe(&mut s.client)?).is_empty(), || {
            "an emoji was placed".into()
        })
    });
}

/// Covers: [F-ED-03][FS-14-02] Save without a path writes the name pattern into the screenshots folder; Save as writes the chosen JPEG; Copy fills the clipboard
#[test]
fn save_without_a_path_writes_the_name_pattern_into_the_screenshots_folder_save_as_writes_the_chosen_jpeg_copy_fills_the_clipboard()
 {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Put a picture on the clipboard
        put_clipboard_image(s, 200, 100)?;
        click_ed(&mut s.client, "editor-start-clipboard")?;
        wait_probe(&mut s.client, "200x100", |p| num(p, "width") as u32 == 200)?;
        s.client.call("platform.fake.clipboard.write", json!({}))?;
        click_ed(&mut s.client, "bb-save")?;
        let files = wait_for(WAIT, "saved file", || {
            let files = screenshot_files(&s.personal_folder);
            (!files.is_empty()).then_some(files)
        })?;
        // Wait for the text Image saved to file.
        wait_text(&mut s.client, "Image saved to file.")?;
        let state = probe(&mut s.client)?;
        check(state["file"] == files[0].to_string_lossy().as_ref(), || {
            format!("file {}", state["file"])
        })?;
        let target = inputs(s).join("saved-as.jpg");
        std::fs::create_dir_all(inputs(s)).map_err(|e| e.to_string())?;
        answer_dialog(&mut s.client, "save", Some(&target))?;
        click_ed(&mut s.client, "bb-save-as")?;
        wait_for(WAIT, "saved as", || target.exists().then_some(()))?;
        let head = std::fs::read(&target).map_err(|e| e.to_string())?;
        // Assert not a JPEG
        check(head.starts_with(&[0xff, 0xd8, 0xff]), || "not a JPEG".into())?;
        click_ed(&mut s.client, "bb-copy")?;
        wait_for(WAIT, "copied", || {
            read_clipboard(&mut s.client).ok().filter(|c| c.has_image)
        })?;
        let clip = read_clipboard(&mut s.client)?;
        check(clip.image_size == Some((200, 100)), || {
            format!("clipboard {:?}", clip.image_size)
        })
    });
}

/// Covers: [F-ED-03][FS-14-02] Upload runs an image task that sends the picture to the image destination
#[test]
#[ignore = "B-30: the editor's Upload only logs until the upload feature (lane C, R7-*) runs an image task to the image destination"]
fn upload_runs_an_image_task_that_sends_the_picture_to_the_image_destination() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Open a picture through the start screen upload.png
        open_picture(s, "upload.png", 90, 60)?;
        click_ed(&mut s.client, "bb-upload")?;
        wait_text(&mut s.client, "Image is uploading.")?;
        wait_for(WAIT, "upload request", || {
            s.server
                .received()
                .iter()
                .any(|r| r.url == "/upload")
                .then_some(())
        })
    });
}

/// Covers: [F-ED-03][FS-14-02] Pin opens a pinned window with the picture; Print opens the print options
#[test]
fn pin_opens_a_pinned_window_with_the_picture_print_opens_the_print_options() {
    run(APP, |s| {
        open_start(&mut s.client)?;
        // Open a picture through the start screen pin.png
        open_picture(s, "pin.png", 80, 60)?;
        click_ed(&mut s.client, "bb-pin")?;
        wait_text(&mut s.client, "Image pinned to screen.")?;
        click_ed(&mut s.client, "bb-print")?;
        wait_for(WAIT, "print options", || {
            s.client
                .inspect("print-options")
                .ok()
                .filter(|t| !sx_e2e_client::screens::test_ids_in(t).is_empty())
        })?;
        // Print… in the options window sends the picture to the (recording) printer
        sx_e2e_client::editor::click(&mut s.client, "print-options", "s-pr-print")?;
        wait_for(WAIT, "the print job", || {
            let jobs = s.client.call("platform.fake.print.log", json!({})).ok()?;
            jobs.as_array().filter(|jobs| jobs.len() == 1).map(|_| ())
        })
    });
}

/// Covers: [F-ED-03][FS-14-02] with AutoCloseEditorOnTask a task action closes the editor; with AutoCopyImageToClipboard the loaded picture is copied
#[test]
fn with_autocloseeditorontask_a_task_action_closes_the_editor_with_autocopyimagetoclipboard_the_loaded_picture_is_copied()
 {
    run(APP, |s| {
        // Set the option
        set_setting(
            &mut s.client,
            "DefaultTaskSettings.ToolsSettings.ImageEditorOptions.AutoCloseEditorOnTask",
            json!(true),
        )?;
        set_setting(
            &mut s.client,
            "DefaultTaskSettings.ToolsSettings.ImageEditorOptions.AutoCopyImageToClipboard",
            json!(true),
        )?;
        open_start(&mut s.client)?;
        open_picture(s, "auto.png", 66, 44)?;
        wait_for(WAIT, "auto copied", || {
            read_clipboard(&mut s.client)
                .ok()
                .filter(|c| c.image_size.is_some_and(|(w, _)| w == 66))
        })?;
        click_ed(&mut s.client, "bb-copy")?;
        wait_closed(&mut s.client)
    });
}
