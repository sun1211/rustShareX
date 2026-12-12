//! A double click on a thumbnail opens the file only when the single-click rule (`ThumbnailClickAction`) is `Select` (BUG-14).
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is the Avalonia `MainWindow`):
//! - Original `ShareX/Presentation/MainWindow/MainWindow.axaml.cs:1423-1432` `OnThumbnailDoubleTapped`: a double tap runs
//!   `ExecuteThumbnailClick(item, ThumbnailViewClickAction.OpenFile)` only when `ThumbnailClickAction == Select`; with any
//!   other rule it does nothing (the rule's own action already ran on the click, `:1350-1352`, which skips `Select`).
//! - `$TS` `packages/core/src/services/task-actions-service.ts:188` `thumbnailDoubleClick`: `Select` runs `open-file`, every
//!   other rule answers `not-applicable`; the unit test `packages/core/test/services/task-actions-service.test.ts:327-334`
//!   ("a double click opens the file only with the Select action") pins `Select` -> done and `Default` -> not-applicable.
//! - `$TS` `packages/ui-dom/src/main-window/main-window.tsx:203` `onTileOpen` -> `thumbnailDoubleClick`.
//! - The setting defaults to `Default` (`settings.ts:139`), so a document without the key never opens on a double click.
//!
//! Covers: [FS-16-04] [FS-19-07]
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use support::*;
use sx_feature_main_window::ui::Action;
use sx_feature_main_window::ui::events::thumbnail_action;

/// The action of a double click on a tile when the setting is `name`.
fn double(name: &str) -> Option<&'static str> {
    thumbnail_action(Some(&json!({ "ThumbnailClickAction": name })), true)
}

/// The task actions the window returned, as `(action, ids)`.
fn task_actions(rig: &Rig) -> Vec<(String, Value)> {
    rig.actions
        .iter()
        .filter_map(|a| match a {
            Action::Command { id, params } if id == "tasks.action" => Some((
                params["action"].as_str().unwrap_or_default().to_owned(),
                params["ids"].clone(),
            )),
            Action::Command { .. }
            | Action::Menu(_)
            | Action::SetSetting { .. }
            | Action::Topmost(_)
            | Action::DropFiles(_)
            | Action::RefreshMenu(_) => None,
        })
        .collect()
}

/// Two quick clicks on the tile of task `id`, which is a double click for the window.
fn double_click(h: &mut egui_kittest::Harness<'static, Rig>, id: &str) {
    let tile = h.get_by(|n| n.author_id() == Some(format!("s-main-tile-{id}").as_str()));
    // Two presses in quick succession (the harness frames are short) make the double click
    tile.click();
    tile.click();
    h.run();
}

/// Covers: [FS-16-04]
/// Bug (BUG-14): `Default` ran `open-default` on a double click and `Select` ran nothing, the reverse of the spec
/// (`MainWindow.axaml.cs:1423-1432`, `task-actions-service.ts:188`): only `Select` opens the file on a double click.
#[test]
fn a_double_click_opens_the_file_only_when_the_click_rule_is_select() {
    // (the rule, what a double click runs): Select plain-clicks only select, so the double click is the way to open the file;
    // every other rule ran its action on the click already, and the double click adds nothing
    let rows = [
        ("Select", Some("open-file")),
        ("Default", None),
        ("OpenImageViewer", None),
        ("OpenFile", None),
        ("OpenFolder", None),
        ("OpenURL", None),
        ("EditImage", None),
    ];
    // Every row is checked, so one failure does not hide the others
    let wrong: Vec<String> = rows
        .iter()
        .filter(|(rule, want)| double(rule) != *want)
        .map(|(rule, want)| format!("{rule}: a double click runs {:?}, wanted {want:?}", double(rule)))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of 7 rules wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Covers: [FS-16-04]
/// Boundary (`settings.ts:139` the default is `Default`; `task-actions-service.ts:188` compares with `Select` only): no
/// document, an empty one and a value the app does not know all mean "not Select", so no double-click action; the lower-case
/// key of the `$TS` document is read like the other, for `Select` too.
#[test]
fn a_missing_or_unknown_rule_never_opens_on_a_double_click() {
    // (what the document is, the action of a double click, what it must be)
    let rows = [
        ("no document", thumbnail_action(None, true), None),
        ("empty document", thumbnail_action(Some(&json!({})), true), None),
        ("a value that is no member", double("NoSuchAction"), None),
        (
            "lower-case key, Select",
            thumbnail_action(Some(&json!({ "thumbnailClickAction": "Select" })), true),
            Some("open-file"),
        ),
    ];
    // Every row is checked, so one failure does not hide the others
    let wrong: Vec<String> = rows
        .iter()
        .filter(|(_, got, want)| got != want)
        .map(|(what, got, want)| format!("{what}: a double click runs {got:?}, wanted {want:?}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of 4 documents wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Covers: [FS-16-04]
/// Control (green today, guards the fix): the single click is unchanged by the double-click rule. `Select` only selects;
/// `Default` opens the viewer on the pictures; `OpenFile` opens the file.
#[test]
fn control_the_single_click_actions_stay_as_they_are() {
    // The action of a plain click when the setting is `name`
    let single = |name: &str| thumbnail_action(Some(&json!({ "ThumbnailClickAction": name })), false);
    assert_eq!(single("Select"), None);
    assert_eq!(single("Default"), Some("thumbnail-default"));
    assert_eq!(single("OpenFile"), Some("open-file"));
}

/// Covers: [FS-16-04] [FS-19-07]
/// Bug (BUG-14), through the drawn window: with `Select` a double click on a tile asks for `open-file` on that task, once
/// (`OnThumbnailDoubleTapped`); the two single clicks it is made of only select.
#[test]
fn a_double_click_on_a_tile_with_the_select_rule_opens_that_task_s_file_once() {
    // 1. The rule is Select; a tile with a file
    let mut rig = Rig::new(vec![view_with_file("a")]);
    rig.data.application = Some(json!({ "ThumbnailClickAction": "Select" }));
    let mut h = harness(rig);
    // 2. A double click on the tile
    double_click(&mut h, "a");
    // 3. The tile is selected, as any click does (green today: the clicks reached the tile)
    assert_eq!(selected(&h, "s-main-tile-a"), Some(true));
    // 4. Exactly one action: open the file of task a
    assert_eq!(
        task_actions(h.state()),
        vec![("open-file".to_owned(), json!(["a"]))]
    );
}

/// Covers: [FS-16-04] [FS-19-07]
/// Bug (BUG-14), through the drawn window: with the default rule the double click adds no action of its own. The clicks of
/// the double click run the rule's click action (`thumbnail-default`, which opens the viewer); `open-default` / `open-file`
/// (open the file with the system) must not follow.
#[test]
fn a_double_click_on_a_tile_with_the_default_rule_adds_no_open_action() {
    // 1. The default rule (no document key) and a tile with a file
    let mut h = harness(Rig::new(vec![view_with_file("a")]));
    // 2. A double click on the tile
    double_click(&mut h, "a");
    let actions: Vec<String> = task_actions(h.state()).into_iter().map(|(a, _)| a).collect();
    // 3. The clicks reached the window: at least the rule's click action ran
    assert!(
        actions.contains(&"thumbnail-default".to_owned()),
        "the click action did not run: {actions:?}"
    );
    // 4. Nothing but the click action: no open-with-the-system action from the double click
    assert!(
        actions.iter().all(|a| a == "thumbnail-default"),
        "the double click added an action: {actions:?}"
    );
}
