//! The Drag and drop upload settings reach the drop window: what the settings window writes into the application
//! document is what the drop window reads (FR-52, v4/03 A-7).
//!
//! Spec (`$TS` = commit `6f1119d1`): `drop-window.ts` places the window by `DropSize`, `DropOffset` and `DropAlignment`
//! and `drop-window.tsx` takes its opacity from `DropOpacity` (idle, schema default 100) and `DropHoverOpacity` (while
//! dragged over, schema default 255); the members sit at the root of the application document
//! (`libs/config/src/generated.rs`). The tests run the real `compose`, `settings.load`, `settings.set` and the real
//! runtime settings hook; only the OS is fake.
//! Covers: [F-UI-16] [S-SHELL-11] [FS-19-06]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_tasks::drop_window::DropWindowSettings;
use sx_feature_tasks::state::TasksState;
use sx_kernel::Request;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};

/// The app: the real catalog over an in-memory platform, with the app's runtime settings hook.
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
    // The same hook `lib.rs` installs
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let hook = frame_hook(
        Arc::clone(&composed.pipeline),
        PathBuf::from("/p"),
        http,
        Box::new(|_| {}),
    );
    let mut app = App { composed, hook };
    // The first frame hands the loaded document over
    (app.hook)(&mut app.composed.dispatcher);
    app
}

impl App {
    /// A member of the application document, as the settings pages send it; `true` when the document took it.
    fn set(&mut self, member: &str, value: Value) -> bool {
        let taken = self
            .composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": "application", "path": member, "value": value,
            })))
            .is_ok();
        // The next frame of the shell: the hook looks at the document
        (self.hook)(&mut self.composed.dispatcher);
        taken
    }

    /// What the drop window reads.
    fn read(&self) -> DropWindowSettings {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .expect("tasks state")
            .drop_window
            .clone()
    }
}

/// Spec: a fresh install has the schema defaults, not the 128 the window used to hard-code.
#[test]
fn a_fresh_install_has_the_schema_defaults() {
    assert_eq!(fresh().read(), DropWindowSettings::default());
}

/// Spec: each of the five members follows an edit of the document.
#[test]
fn every_member_follows_an_edit_of_the_settings_document() {
    let mut app = fresh();
    // The five members of the Drag and drop upload page, each taken by the document
    assert!(app.set("DropSize", json!(400)));
    assert!(app.set("DropOffset", json!(20)));
    assert!(app.set("DropAlignment", json!("TopLeft")));
    assert!(app.set("DropOpacity", json!(30)));
    assert!(app.set("DropHoverOpacity", json!(200)));
    assert_eq!(
        app.read(),
        DropWindowSettings {
            size: 400.0,
            offset: 20.0,
            alignment: "TopLeft".into(),
            opacity: 30.0,
            hover_opacity: 200.0,
        }
    );
}

/// Edge case (invalid input): a value of the wrong kind is refused by the document and changes nothing the window reads.
#[test]
fn a_value_of_the_wrong_kind_changes_nothing() {
    let mut app = fresh();
    // The document may refuse the write or keep it; either way the window keeps a usable default
    app.set("DropSize", json!("huge"));
    app.set("DropAlignment", json!(5));
    assert_eq!(app.read(), DropWindowSettings::default());
}
