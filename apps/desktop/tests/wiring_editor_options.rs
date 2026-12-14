//! The Editor page's `ZoomToFitOnOpen` and `ShowNotifications` reach the editor: what the settings window writes into the
//! application document is what the editor window reads (FR-54, v4/03 A-11).
//!
//! Spec (`$TS` = commit `6f1119d1`): `editor-canvas.tsx:215` opens a picture fitted only with `ImageEditorOptions.ZoomToFitOnOpen`
//! (the schema default is off: 100%, centred); `editor-session-window.tsx:102` `say` shows no notice with
//! `ImageEditorOptions.ShowNotifications` off (the schema default is on). Both sit in `DefaultTaskSettings.ToolsSettings
//! .ImageEditorOptions` of the application document (`libs/config/src/generated.rs`).
//! The tests run the real `compose`, `settings.load`, `settings.set` and the real editor options hook; only the OS is fake.
//! Covers: [F-ED-01] [S-SET-01]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::editor_host::settings_hook;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};

/// The app: the real catalog over an in-memory platform, with the editor options hook of the shell.
struct App {
    composed: Composed,
    hook: FrameHook,
}

/// A fresh install: nothing edited, the schema defaults in the document.
fn fresh() -> App {
    let fs = MemoryFileSystem::new();
    let mut platform = Platform::unsupported(Arc::new(fs), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let mut composed = compose(platform, Path::new("/p"), &|_| None).expect("compose");
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    let hook = settings_hook(composed.editor.clone());
    let mut app = App { composed, hook };
    // The first frame hands the loaded document to the editor
    (app.hook)(&mut app.composed.dispatcher);
    app
}

impl App {
    /// An Editor page member of the application document, as the settings pages send it; `true` when the document took it.
    fn set(&mut self, member: &str, value: Value) -> bool {
        let taken = self
            .composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": "application",
                "path": format!("DefaultTaskSettings.ToolsSettings.ImageEditorOptions.{member}"),
                "value": value,
            })))
            .is_ok();
        // The next frame of the shell: the hook looks at the document
        (self.hook)(&mut self.composed.dispatcher);
        taken
    }

    /// What the editor window reads: (zoom to fit on open, show notifications).
    fn read(&self) -> (bool, bool) {
        let settings = self.composed.editor.settings();
        (settings.zoom_to_fit_on_open, settings.show_notifications)
    }
}

/// Spec: a fresh install opens at 100% and tells its notices (the schema defaults).
#[test]
fn a_fresh_install_has_the_schema_defaults() {
    assert_eq!(fresh().read(), (false, true));
}

/// Spec: both switches follow an edit of the document, in both directions.
#[test]
fn the_switches_follow_an_edit_of_the_settings_document() {
    let mut app = fresh();
    // Each switch flipped away from its default, one after the other
    assert!(app.set("ZoomToFitOnOpen", json!(true)));
    assert_eq!(app.read(), (true, true));
    assert!(app.set("ShowNotifications", json!(false)));
    assert_eq!(app.read(), (true, false));
    // And back to the defaults
    assert!(app.set("ZoomToFitOnOpen", json!(false)));
    assert!(app.set("ShowNotifications", json!(true)));
    assert_eq!(app.read(), (false, true));
}

/// Edge case (invalid input): a value of the wrong kind changes nothing the editor reads.
#[test]
fn a_value_of_the_wrong_kind_changes_nothing() {
    let mut app = fresh();
    // The document may refuse the write or keep the text; either way the editor keeps its defaults
    app.set("ZoomToFitOnOpen", json!("yes"));
    app.set("ShowNotifications", json!("no"));
    assert_eq!(app.read(), (false, true));
}

/// Spec (FR-01, B-6, `$TS` reads on the `changed` event): the hook looks at the document only when its revision changed. A value
/// the hub got from somewhere else is not overwritten while the document stands still, and the next edit of the document
/// (here one that leaves the value as it was) is read again, so the document wins.
#[test]
fn the_hook_reads_the_document_only_when_its_revision_changed() {
    let mut app = fresh();
    let hub = app.composed.editor.clone();
    // The hub is changed behind the hook's back, as a test of what the hook does at a revision it has already read
    let diverged = sx_feature_editor::hub::EditorSettings {
        zoom_to_fit_on_open: true,
        ..hub.settings()
    };
    hub.set_settings(diverged);
    // A frame with no edit: nothing to read, so the hub keeps what it has
    (app.hook)(&mut app.composed.dispatcher);
    assert!(
        hub.settings().zoom_to_fit_on_open,
        "the hook read an unchanged document"
    );
    // An edit that gives the document the value it had: the revision moved, so the document is read and wins
    assert!(app.set("ZoomToFitOnOpen", json!(false)));
    assert!(
        !hub.settings().zoom_to_fit_on_open,
        "the hook missed a changed document"
    );
}
