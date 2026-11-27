//! Ported from `$TS packages/core/test/editor/{editor-core,effects-browser}.test.ts` (toolbar and effect browser cases).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    missing_docs,
    clippy::missing_docs_in_private_items
)]

use std::sync::Arc;
use sx_annotations::AnnotationType;
use sx_editor_core::{
    BrowserGroupId, EditorTool, ToolbarItemOptions, build_effect_browser, create_default_toolbar,
    create_toolbar_from_options, find_toolbar_item_for_hotkey, is_rememberable_annotation_tool,
    is_size_based_tool, searchable_effect_count, tool_of_annotation, toolbar_to_options,
};
use sx_effects::{EffectCategory, EffectSpec, ImageEffect, define_effect, effect_catalog};

/// A no-op effect for catalog tests.
fn stub(id: &str, name: &str, category: EffectCategory) -> Arc<dyn ImageEffect> {
    define_effect(
        category,
        EffectSpec {
            id: id.to_string(),
            name: name.to_string(),
            icon_key: String::new(),
            description: format!("{name} effect"),
            parameters: Vec::new(),
            execution_mode: None,
            apply: Arc::new(|image, _values, _context| Ok(image.clone())),
        },
    )
}

/// A plain key matcher: the text must equal the key (the real parser lives in `hotkeys-model`).
fn same_key(hotkey: &str, key: &str, _modifiers: ()) -> bool {
    !hotkey.is_empty() && hotkey.eq_ignore_ascii_case(key)
}

/// Covers: [F-ED-30]
/// Ports: R3-16 editor-core#46
#[test]
fn default_toolbar_has_the_original_items_hotkeys_and_groups() {
    let items = create_default_toolbar();
    // The original toolbar has 23 entries
    assert_eq!(items.len(), 23);
    let ids: Vec<&str> = items.iter().take(3).map(|i| i.id.as_str()).collect();
    assert_eq!(ids, vec!["File", "Select", "Rectangle"]);
    let crop = items.iter().find(|i| i.id == "Crop").unwrap();
    assert_eq!((crop.hotkey.as_str(), crop.begin_group), ("C", true));
    let file = items.iter().find(|i| i.id == "File").unwrap();
    assert_eq!((file.is_visible, file.hotkey.as_str()), (true, ""));
}

/// Covers: [F-ED-30]
#[test]
fn stored_options_reorder_the_toolbar_and_missing_items_are_appended() {
    let stored = create_toolbar_from_options(Some(&[
        ToolbarItemOptions {
            id: "blur".into(),
            begin_group: Some(true),
            is_visible: false,
            hotkey: "Q".into(),
        },
        ToolbarItemOptions {
            id: "Nope".into(),
            begin_group: None,
            is_visible: true,
            hotkey: String::new(),
        },
    ]));
    let first = &stored[0];
    assert_eq!(
        (
            first.id.as_str(),
            first.is_visible,
            first.hotkey.as_str(),
            first.begin_group
        ),
        ("Blur", false, "Q", true)
    );
    assert_eq!(stored.len(), 23);
    // Unknown ids are dropped
    assert!(!stored.iter().any(|i| i.id == "Nope"));
    assert_eq!(create_toolbar_from_options(None).len(), 23);
    assert_eq!(create_toolbar_from_options(Some(&[])).len(), 23);
    let options = toolbar_to_options(&create_default_toolbar());
    let file = options.iter().find(|o| o.id == "File").unwrap();
    assert_eq!((file.is_visible, file.hotkey.as_str()), (true, ""));
    // Hidden items do not match a hotkey
    assert_eq!(
        find_toolbar_item_for_hotkey(&create_default_toolbar(), "R", (), same_key)
            .unwrap()
            .id,
        "Rectangle"
    );
    assert!(find_toolbar_item_for_hotkey(&stored, "B", (), same_key).is_none());
}

/// Covers: [F-ED-30]
#[test]
fn tool_classification_matches_the_original() {
    assert_eq!(tool_of_annotation(AnnotationType::Number), EditorTool::Step);
    assert_eq!(tool_of_annotation(AnnotationType::Blur), EditorTool::Blur);
    // Step, freehand, text and cursor are not drag-a-box tools
    assert!(!is_size_based_tool(EditorTool::Step) && !is_size_based_tool(EditorTool::Text));
    assert!(is_size_based_tool(EditorTool::Rectangle));
    assert!(
        !is_rememberable_annotation_tool(EditorTool::Crop)
            && is_rememberable_annotation_tool(EditorTool::Arrow)
    );
}

/// Covers: [F-ED-27][FS-14-12]
/// Ports: R3-16 effects-browser#1
#[test]
fn browser_lists_recent_and_favourites_first_then_categories_and_hides_legacy() {
    let catalog = effect_catalog();
    let groups = build_effect_browser(
        catalog,
        &["sepia".to_string(), "unknown_effect".to_string()],
        &["invert".to_string()],
        "",
    );
    let ids: Vec<BrowserGroupId> = groups.iter().map(|g| g.id).collect();
    assert_eq!(
        ids,
        vec![
            BrowserGroupId::Recent,
            BrowserGroupId::Favorites,
            BrowserGroupId::Category(EffectCategory::Adjustments),
            BrowserGroupId::Category(EffectCategory::Manipulations),
            BrowserGroupId::Category(EffectCategory::Drawings),
            BrowserGroupId::Category(EffectCategory::Filters),
        ]
    );
    // Unknown ids are skipped, known ones keep the stored order
    assert!(groups[0].effects.iter().all(|e| e.id != "unknown_effect"));
    assert!(
        !groups
            .iter()
            .flat_map(|g| &g.effects)
            .any(|e| e.id.starts_with("legacy."))
    );
    assert_eq!(
        searchable_effect_count(catalog),
        catalog
            .definitions()
            .iter()
            .filter(|d| !sx_effects::is_legacy_effect_id(d.id()))
            .count()
    );
}

/// Covers: [FS-14-12]
/// Ports: R3-16 effects-browser#2
#[test]
fn search_keeps_matching_effects_hides_empty_groups_and_ignores_case() {
    let catalog = effect_catalog();
    let groups = build_effect_browser(catalog, &[], &[], "  ZZZZ no effect has this ");
    assert!(groups.is_empty());
    let any = catalog
        .definitions()
        .iter()
        .find(|d| !sx_effects::is_legacy_effect_id(d.id()));
    // With a populated catalog a search by an effect's own name finds it; an empty catalog finds nothing
    if let Some(d) = any {
        let found = build_effect_browser(catalog, &[], &[], &d.name().to_uppercase());
        assert!(found.iter().flat_map(|g| &g.effects).any(|e| e.id == d.id()));
        assert!(found.iter().all(|g| !g.effects.is_empty()));
    }
}

/// Covers: [F-ED-27]
#[test]
fn a_small_catalog_groups_by_category_and_lists_recent_in_stored_order() {
    let catalog = sx_effects::create_effect_catalog(vec![vec![
        stub("sepia", "Sepia", EffectCategory::Adjustments),
        stub("blur_it", "Blur", EffectCategory::Filters),
        stub("legacy.Old", "Old", EffectCategory::Filters),
    ]])
    .unwrap();
    // Recent keeps the stored order (ids compared ignoring case); legacy effects never show
    let groups = build_effect_browser(&catalog, &["BLUR_IT".to_string(), "sepia".to_string()], &[], "");
    let recent: Vec<&str> = groups[0].effects.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(recent, vec!["blur_it", "sepia"]);
    assert!(groups[1].effects.is_empty());
    assert_eq!(searchable_effect_count(&catalog), 2);
    // Edge: a search keeps only matching groups
    let found = build_effect_browser(&catalog, &[], &[], "sep");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, BrowserGroupId::Category(EffectCategory::Adjustments));
}
