//! The effect browser. Ported from `$TS packages/ui-dom/test/editor-effects.test.tsx` (the browser's behaviour as the
//! pure model; the screens are in `operations_ui.rs`).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::time::{Duration, Instant};

use sx_editor_core::{BrowserGroupId, EditorCore, EditorTool, ImageEditorOptions};
use sx_effects::{EffectCategory, effect_catalog};
use sx_feature_editor::effects_browser::{
    Choice, EffectsBrowser, PREVIEW_DELAY_MS, ParamRow, PreviewWorker, parameter_rows,
};
use sx_feature_editor::operations::OperationId;
use sx_raster::RgbaImage;
use sx_sharex_json::Value;

/// An 8×8 grey picture.
fn grey() -> RgbaImage {
    RgbaImage::new(8, 8, [100u8; 8 * 8 * 4].to_vec()).unwrap()
}

fn core_with_picture() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(grey());
    core
}

fn first(core: &EditorCore) -> u8 {
    core.source_image().unwrap().data()[0]
}

fn category_of(group: BrowserGroupId) -> Option<EffectCategory> {
    match group {
        BrowserGroupId::Category(c) => Some(c),
        BrowserGroupId::Recent | BrowserGroupId::Favorites => None,
    }
}

/// Covers: [F-ED-27][S-ED-07] Recent, Favorites and the four categories show with the original hints; a search narrows
#[test]
fn shows_the_groups_the_hints_and_a_search_that_narrows() {
    let core = core_with_picture();
    let mut browser = EffectsBrowser::default();
    let groups = browser.groups(&core);
    assert_eq!(groups.len(), 6);
    assert_eq!(groups[0].id, BrowserGroupId::Recent);
    assert_eq!(groups[1].id, BrowserGroupId::Favorites);
    assert_eq!(
        EffectsBrowser::RECENT_HINT,
        "Right-click an effect item to remove it from Recent."
    );
    assert_eq!(
        EffectsBrowser::FAVORITES_HINT,
        "Right-click an effect item to add or remove it from Favorites."
    );
    // The placeholder carries the number of searchable effects
    let placeholder = browser.placeholder();
    assert!(
        placeholder.starts_with("Search image effects... ("),
        "{placeholder}"
    );
    browser.query = "invert".to_owned();
    let found = browser.groups(&core);
    assert!(
        found
            .iter()
            .any(|g| category_of(g.id) == Some(EffectCategory::Adjustments)
                && g.effects.iter().any(|e| e.id == "invert"))
    );
    assert!(
        !found
            .iter()
            .any(|g| category_of(g.id) == Some(EffectCategory::Drawings))
    );
    // The defaults list the editor's own operations as favourites
    assert!(
        core.tool_options()
            .favorite_effects
            .iter()
            .any(|id| id == "resize_image")
    );
}

/// Covers: [F-ED-27][S-ED-07] an immediate effect applies at once, is one undo step, lands in Recent and raises the notice
#[test]
fn an_immediate_effect_applies_at_once_into_recent() {
    // An immediate effect needs no dialog
    let mut core = core_with_picture();
    let mut browser = EffectsBrowser::default();
    let choice = browser.choose(&mut core, "invert");
    assert_eq!(choice, Choice::Applied("Image effect applied.".to_owned()));
    assert_eq!(first(&core), 155);
    assert_eq!(core.tool_options().recent_effects, ["invert"]);
    core.undo();
    assert_eq!(first(&core), 100);
}

/// Covers: [F-ED-27][S-ED-07] an effect with parameters opens the dialog: live preview after a pause, Apply commits, Cancel restores
#[test]
fn a_parameter_effect_previews_after_a_pause_and_commits_on_apply() {
    let mut core = core_with_picture();
    let mut browser = EffectsBrowser::default();
    assert_eq!(browser.choose(&mut core, "brightness"), Choice::Dialog);
    assert!(browser.dialog().is_some());
    let t0 = Instant::now();
    browser.set_param("amount", Value::from(50_i64), t0);
    // Before the pause nothing is requested
    browser.tick(&core, t0 + Duration::from_millis(PREVIEW_DELAY_MS - 10));
    assert!(browser.wait_preview(Duration::from_millis(50)).is_none());
    // After the pause the preview arrives, and the editor itself is untouched
    browser.tick(&core, t0 + Duration::from_millis(PREVIEW_DELAY_MS + 50));
    let preview = browser.wait_preview(Duration::from_secs(10)).expect("a preview");
    assert_ne!(preview.data()[0], 100);
    assert_eq!(first(&core), 100);
    // Cancel clears the preview and changes nothing
    browser.cancel();
    assert!(browser.dialog().is_none() && browser.preview().is_none());
    assert!(!core.can_undo());
    // Open again and apply
    browser.choose(&mut core, "brightness");
    browser.set_param("amount", Value::from(50_i64), t0);
    let notice = browser.apply(&mut core);
    assert_eq!(notice.as_deref(), Some("Image effect applied."));
    assert!(core.can_undo());
    assert_ne!(first(&core), 100);
}

/// Covers: [F-ED-27][S-ED-07] the editor's own operations go to their dialogs and Crop selects the tool
#[test]
fn own_operations_are_handed_over_and_crop_selects_the_tool() {
    // The host starts operations and the core selects the tool
    let mut core = core_with_picture();
    let mut browser = EffectsBrowser::default();
    assert_eq!(
        browser.choose(&mut core, "resize_image"),
        Choice::Operation(OperationId::ResizeImage)
    );
    assert_eq!(
        browser.choose(&mut core, "rotate_90_clockwise"),
        Choice::Operation(OperationId::RotateCw)
    );
    assert_eq!(browser.choose(&mut core, "crop_image"), Choice::CropTool);
    assert_eq!(core.active_tool(), EditorTool::Crop);
}

/// Covers: [F-ED-27][S-ED-07] right click: add to / remove from Favorites, remove from Recent
#[test]
fn the_context_menu_edits_favorites_and_recent() {
    // The menu follows the list the item belongs to
    let mut core = core_with_picture();
    let mut browser = EffectsBrowser::default();
    browser.open_menu("sepia", BrowserGroupId::Category(EffectCategory::Adjustments));
    assert_eq!(browser.menu_labels(&core), ["Add to Favorites"]);
    browser.menu_favorite(&mut core);
    assert!(
        core.tool_options()
            .favorite_effects
            .iter()
            .any(|id| id == "sepia")
    );
    browser.open_menu("sepia", BrowserGroupId::Favorites);
    assert_eq!(browser.menu_labels(&core), ["Remove from Favorites"]);
    browser.menu_favorite(&mut core);
    assert!(
        !core
            .tool_options()
            .favorite_effects
            .iter()
            .any(|id| id == "sepia")
    );
    // Only the Recent group offers its own removal
    core.change_effect_lists(Some(vec!["invert".to_owned()]), None);
    browser.open_menu("invert", BrowserGroupId::Recent);
    assert_eq!(
        browser.menu_labels(&core),
        ["Add to Favorites", "Remove from Recent"]
    );
    browser.menu_remove_recent(&mut core);
    assert!(core.tool_options().recent_effects.is_empty());
}

/// Covers: [F-ED-27][S-ED-07] without a picture every item is disabled
#[test]
fn without_a_picture_choosing_does_nothing() {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    let mut browser = EffectsBrowser::default();
    assert!(!browser.items_enabled(&core));
    assert_eq!(browser.choose(&mut core, "invert"), Choice::Ignored);
}

/// Covers: [F-ED-27][S-ED-07] each kind of parameter gets its row, with the schema's default
#[test]
fn every_parameter_kind_gets_a_row() {
    let mut kinds = std::collections::BTreeSet::new();
    // One effect per row kind among the editor effects
    for effect in effect_catalog().definitions() {
        // Legacy effects do not appear in the editor
        if sx_effects::is_legacy_effect_id(effect.id()) {
            continue;
        }
        // Every editor effect contributes its rows
        for row in parameter_rows(
            effect.parameters(),
            &sx_effects::default_values(effect.parameters()),
        ) {
            kinds.insert(row.kind_name());
            assert!(!matches!(row, ParamRow::Hidden), "{}", effect.id());
        }
    }
    assert!(kinds.len() >= 5, "{kinds:?}");
}

/// Covers: [F-ED-27] the keyed worker drops the results of a superseded request: only the latest one arrives
#[test]
fn the_keyed_worker_keeps_only_the_latest_request() {
    let worker = PreviewWorker::default();
    let image = grey();
    let mut slow = sx_sharex_json::Object::new();
    slow.insert("amount", Value::from(10_i64));
    let mut last = sx_sharex_json::Object::new();
    last.insert("amount", Value::from(90_i64));
    worker.submit("brightness", &image, "brightness", &slow);
    worker.submit("brightness", &image, "brightness", &last);
    let done = worker.wait(Duration::from_secs(10)).expect("a result");
    // Brightness 90 is brighter than 10
    assert!(done.data()[0] > 150, "{}", done.data()[0]);
    assert!(worker.wait(Duration::from_millis(200)).is_none());
}

/// Covers: [F-ED-27] the preview of a 1080p picture is ready in under 100 ms (acceptance criterion; release build)
#[test]
fn a_full_hd_preview_is_fast_enough() {
    let image = RgbaImage::new(1920, 1080, vec![100u8; 1920 * 1080 * 4]).unwrap();
    let worker = PreviewWorker::default();
    let mut values = sx_sharex_json::Object::new();
    values.insert("amount", Value::from(30_i64));
    let started = Instant::now();
    worker.submit("brightness", &image, "brightness", &values);
    let done = worker.wait(Duration::from_secs(30));
    let elapsed = started.elapsed();
    assert!(done.is_some());
    println!("1080p brightness preview: {elapsed:?}");
    // The budget holds for optimised builds; a debug build only has to finish
    if !cfg!(debug_assertions) {
        assert!(elapsed < Duration::from_millis(100), "{elapsed:?}");
    }
}
