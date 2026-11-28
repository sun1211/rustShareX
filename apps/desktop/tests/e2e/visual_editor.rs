//! Port of `$TS` `visual-editor.test.ts` (D20, S-ED-01..08, S-FX-01..03, S-PIN-01..03, S-VIEW-01): baselines of the
//! editor, effects, pin and viewer windows under `apps/desktop/tests/e2e/visual/<os>/` (`UPDATE_BASELINES=1` writes a
//! missing one). The shell draws a fixed dark theme today, so only the dark picture exists. Secondary windows are shot
//! from the real screen (`ui.screenshot` crops a capture of the window's rectangle: eframe cannot read back an
//! immediate viewport). The windows hold fixed grey pictures and fixed texts, so a baseline does not depend on the
//! desktop; the pin options show no folder path.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use sx_e2e_client::editor::{
    answer_dialog, blank, click_ed, click_image, click_scrolled, drag_image, expect_baseline, fill, ids,
    open_start, put_clipboard_image, resize, run, select_tool, wait_id, wait_text, write_png,
};
use sx_e2e_client::harness::trigger_job;
use sx_e2e_client::session::Session;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Where the baselines live.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/visual")
}

/// Covers: [S-ED-01][S-ED-02][S-ED-03][S-ED-04][S-ED-05][S-ED-06][S-ED-07][S-ED-08] S-ED-02 start screen and S-ED-03 New image
#[test]
fn s_ed_02_start_screen_and_s_ed_03_new_image() {
    run(APP, |s| {
        // 1. The start screen of an editor without a picture, at the design's window size
        open_start(&mut s.client)?;
        resize(&mut s.client, "editor", 1238.0, 640.0)?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-02")?;
        // 2. New opens the New image dialog with the design's state: 1280 x 720, solid colour
        click_ed(&mut s.client, "editor-start-new")?;
        wait_id(&mut s.client, "s-ed-03")?;
        fill(&mut s.client, "editor", "editor-new-width", "1280")?;
        fill(&mut s.client, "editor", "editor-new-height", "720")?;
        click_ed(&mut s.client, "editor-new-solid")?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-03")
    });
}

/// A standalone editor with a white 400 x 300 picture at the design's window size, the view fitted.
fn editor_with_picture(s: &mut Session) -> Result<(), String> {
    blank(s, 400, 300)?;
    // The design's window size, so the toolbar fits on one row
    resize(&mut s.client, "editor", 1238.0, 640.0)?;
    Ok(())
}

/// Covers: [S-ED-01][S-ED-04] the editor with a rectangle and its handles; File > Exit on a changed picture asks first
#[test]
fn s_ed_01_editor_with_a_rectangle_s_ed_04_exit_confirmation() {
    run(APP, |s| {
        editor_with_picture(s)?;
        // 1. One rectangle so the canvas shows an annotation and its handles
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (60.0, 60.0), (220.0, 180.0))?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-01")?;
        // 2. File > Exit on a changed picture asks first
        click_ed(&mut s.client, "tb-File")?;
        click_ed(&mut s.client, "file-exit")?;
        wait_id(&mut s.client, "s-ed-04")?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-04")
    });
}

/// Covers: [S-ED-05][S-ED-06] the insert dialog of a picked image and the emoji picker in its browse state
#[test]
fn s_ed_05_insert_image_s_ed_06_emoji_picker() {
    run(APP, |s| {
        editor_with_picture(s)?;
        // 1. The Image tool asks where the picked picture goes
        let incoming = s.personal_folder.join("visual-inputs").join("incoming.png");
        write_png(&incoming, 100, 50, [128, 128, 128, 255])?;
        answer_dialog(&mut s.client, "open", Some(&incoming))?;
        select_tool(&mut s.client, "Image")?;
        click_image(&mut s.client, (50.0, 50.0))?;
        wait_id(&mut s.client, "s-ed-05")?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-05")?;
        // 2. The Emoji tool's picker in its browse state: the insert dialog goes first
        click_ed(&mut s.client, "insert-close")?;
        sx_e2e_client::editor::wait_no_id(&mut s.client, "s-ed-05")?;
        select_tool(&mut s.client, "Emoji")?;
        click_image(&mut s.client, (20.0, 20.0))?;
        wait_id(&mut s.client, "s-ed-06")?;
        wait_text(&mut s.client, "Browse emojis")?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-06")
    });
}

/// Covers: [S-ED-07] the effect browser and the parameter dialog generated from an effect's schema
#[test]
fn s_ed_07_effect_parameter_dialog() {
    run(APP, |s| {
        editor_with_picture(s)?;
        // 1. The effect browser (the right panel)
        click_ed(&mut s.client, "tb-ImageEffects")?;
        wait_id(&mut s.client, "fx-item-adjustments-invert")?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-07")?;
        // 2. An effect with parameters opens its dialog
        click_scrolled(&mut s.client, "fx-item-adjustments-brightness")?;
        wait_id(&mut s.client, "s-ed-07-dialog")?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-07a")
    });
}

/// Covers: [S-ED-08] the toolbar customisation dialog
#[test]
fn s_ed_08_toolbar_customization() {
    run(APP, |s| {
        editor_with_picture(s)?;
        // The dialog opens from the e2e probe: the task settings entry point is not built (parity gap, see the handoff)
        s.client.call("editor.core", json!({ "op": "customize" }))?;
        wait_id(&mut s.client, "s-ed-08")?;
        expect_baseline(&mut s.client, "editor", &root(), "s-ed-08")?;
        check_drawn(s)
    });
}

/// The dialog's rows are drawn, so the baseline is not of an empty frame.
fn check_drawn(s: &mut Session) -> Result<(), String> {
    // At least one row of the toolbar list shows
    if ids(&mut s.client).iter().any(|i| i.starts_with("tbc-visible-")) {
        return Ok(());
    }
    Err("the customize dialog shows no rows".to_owned())
}

/// Covers: [S-PIN-01][S-PIN-02][S-PIN-03] the start-up window, a pinned picture and the options window
#[test]
fn s_pin_01_startup_s_pin_02_pinned_picture_s_pin_03_options() {
    run(APP, |s| {
        // 1. The start-up window offers the three sources
        trigger_job(&mut s.client, "pin.run", json!({}))?;
        sx_e2e_client::pin::wait_drawn(&mut s.client, "pin-startup", "pin-startup-clipboard")?;
        expect_baseline(&mut s.client, "pin-startup", &root(), "s-pin-01")?;
        // 2. A grey 200 x 100 picture pinned from the clipboard, shot with the hover toolbar that the pointer's last move over the window leaves showing
        put_clipboard_image(s, 200, 100)?;
        sx_e2e_client::editor::click(&mut s.client, "pin-startup", "pin-startup-clipboard")?;
        sx_e2e_client::pin::wait_new_pin(&mut s.client, 0)?;
        expect_baseline(&mut s.client, "pin", &root(), "s-pin-02")?;
        // 3. The options window from the hover toolbar
        sx_e2e_client::pin::hover(&mut s.client, sx_e2e_client::pin::centre(224, 124))?;
        sx_e2e_client::pin::wait_drawn(&mut s.client, "pin", "pin-options")?;
        sx_e2e_client::editor::click(&mut s.client, "pin", "pin-options")?;
        sx_e2e_client::pin::wait_drawn(&mut s.client, "pin-options", "pin-opt-placement")?;
        expect_baseline(&mut s.client, "pin-options", &root(), "s-pin-03")
    });
}

/// Covers: [S-VIEW-01] the image viewer on a grey picture
#[test]
fn s_view_01_the_image_viewer_on_a_grey_picture() {
    run(APP, |s| {
        let file = s.personal_folder.join("visual-inputs").join("viewer.png");
        write_png(&file, 320, 200, [128, 128, 128, 255])?;
        trigger_job(
            &mut s.client,
            "viewer.open",
            json!({ "file": file.to_string_lossy() }),
        )?;
        // The viewer is open once its probe says so and has a rectangle
        sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(15), "the viewer opens", || {
            let state = s.client.call("viewer.probe", json!({})).ok()?;
            // The window has drawn once it reports its rectangle
            (state["open"] == true && state["window"].is_array()).then_some(())
        })?;
        sx_e2e_client::editor::expect_baseline_top(&mut s.client, "viewer", &root(), "s-view-01", 90)
    });
}

/// Covers: [S-FX-01][S-FX-02][S-FX-03] the effects window with one effect, the packager and the Clear confirmation
#[test]
fn s_fx_01_the_window_s_fx_02_the_packager_s_fx_03_the_clear_confirmation() {
    run(APP, |s| {
        sx_e2e_client::effects::open_tool(s)?;
        // 1. A named preset with Canvas, rendered
        fill(&mut s.client, "image-effects", "s-fx-preset-name", "Visual")?;
        sx_e2e_client::effects::add_effect_scrolled(&mut s.client, "legacy.Canvas", 1)?;
        sx_e2e_client::effects::wait_preview(&mut s.client, "720", "480")?;
        expect_baseline(&mut s.client, "image-effects", &root(), "s-fx-01")?;
        // 2. The packager, with a fixed folder text instead of the run's temp folder
        sx_e2e_client::effects::press(&mut s.client, "s-fx-package")?;
        sx_e2e_client::effects::wait_id(&mut s.client, "s-fx-02")?;
        fill(&mut s.client, "image-effects", "s-fx-pack-output", "Visual.sxie")?;
        expect_baseline(&mut s.client, "image-effects", &root(), "s-fx-02")?;
        sx_e2e_client::effects::press(&mut s.client, "s-fx-pack-close")?;
        // 3. Clear effects asks first
        sx_e2e_client::effects::press(&mut s.client, "s-fx-effect-clear")?;
        sx_e2e_client::effects::wait_id(&mut s.client, "s-fx-03")?;
        expect_baseline(&mut s.client, "image-effects", &root(), "s-fx-03")
    });
}
