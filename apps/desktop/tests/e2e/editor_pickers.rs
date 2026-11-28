//! Port of `$TS` `editor-pickers` e2e (plan P4-11): the Emoji tool opens the picker and places the glyph, the Cursor
//! tool places one of the generated cursor pictures.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use sx_e2e_client::editor::{
    annotations, check, click_ed, click_image, fill, run_on_screen, select_option, select_tool, task_editor,
    wait_id, wait_no_id, wait_probe,
};
use sx_e2e_client::pipeline::configure_pipeline;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [F-ED-14][F-ED-16][S-ED-06] the Emoji tool picks a glyph from the catalog and the Cursor tool places a cursor picture
#[test]
fn the_emoji_tool_picks_a_glyph_from_the_catalog_and_the_cursor_tool_places_a_cursor_picture() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &serde_json::json!({}))?;
        let state = task_editor(s, "AnnotateImage")?;
        let (w, h) = (
            state["width"].as_f64().unwrap_or(0.0),
            state["height"].as_f64().unwrap_or(0.0),
        );
        // 1. Emoji: click the canvas with the tool, search, pick
        select_tool(&mut s.client, "Emoji")?;
        click_image(&mut s.client, (w / 2.0, h / 2.0))?;
        wait_id(&mut s.client, "s-ed-06")?;
        fill(&mut s.client, "editor", "emoji-search", "grinning face")?;
        wait_id(&mut s.client, "emoji-1f600")?;
        click_ed(&mut s.client, "emoji-1f600")?;
        let placed = wait_probe(&mut s.client, "the emoji annotation", |p| {
            annotations(p).len() == 1
        })?;
        let emoji = &annotations(&placed)[0];
        // The glyph is a 160 px square painted into the annotation
        check(emoji["type"] == "Emoji", || format!("first annotation {emoji}"))?;
        check(
            emoji["endX"].as_f64().unwrap_or(0.0) - emoji["x"].as_f64().unwrap_or(0.0) == 160.0,
            || format!("emoji size {emoji}"),
        )?;
        // The picker closes a frame after the pick: a click on the toolbar before that lands on its backdrop
        wait_no_id(&mut s.client, "s-ed-06")?;
        // 2. Cursor: choose the Hand type in the options bar, click: a Cursor annotation with a size
        select_tool(&mut s.client, "Cursor")?;
        select_option(&mut s.client, "opt-cursor-type", "Hand")?;
        click_image(&mut s.client, (80.0, 80.0))?;
        let all = wait_probe(&mut s.client, "the cursor annotation", |p| {
            annotations(p).len() == 2
        })?;
        let cursor = &annotations(&all)[1];
        check(cursor["type"] == "Cursor", || {
            format!("second annotation {cursor}")
        })?;
        check(
            cursor["endX"].as_f64().unwrap_or(0.0) > cursor["x"].as_f64().unwrap_or(0.0),
            || format!("cursor has no size {cursor}"),
        )
    });
}
