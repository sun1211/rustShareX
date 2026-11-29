//! The toolbar, quick task and print settings survive a restart: edits go through `settings.set` into the settings file
//! and a fresh app reads them back (R9-07), on the real catalog with native files.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sharex_desktop::compose::{Composed, compose};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::origin::Origin;
use sx_feature_actions_toolbar::OptionsPatch;
use sx_feature_print::service::PrintOptions;
use sx_kernel::Request;
use sx_menu_model::build_quick_task;
use sx_platform::bundle::Platform;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;

/// A fresh empty folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharex-toolbar-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch");
    dir
}

/// The catalog on native files in `personal`, settings loaded.
fn app(personal: &Path) -> Composed {
    let mut platform = Platform::unsupported(Arc::new(NativeFileSystem), Arc::new(NativePaths::detect()));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(sx_platform::fake::MemorySecureStore::new());
    let mut composed = compose(platform, personal, &|_| None).expect("compose");
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    composed
}

/// Runs the settings frame hook once.
fn frame(composed: &mut Composed, hook: &mut sharex_desktop::app::FrameHook) {
    hook(&mut composed.dispatcher);
}

/// Saves the application settings now.
fn save(composed: &mut Composed) {
    composed
        .dispatcher
        .dispatch(Request::new("settings.save", Origin::Ui).params(json!({ "kind": "application" })))
        .expect("save");
}

/// Covers: [FS-19-05] the strip list, flags and position, the quick tasks and the print options are saved and reloaded
#[test]
fn the_toolbar_quick_task_and_print_settings_survive_a_restart() {
    let personal = scratch("restart");
    let mut first = app(&personal);
    let mut hook = first.toolbar.settings.frame_hook();
    let services = Arc::clone(&first.toolbar.hub.services);
    // The user edits the strip, drags it, edits the quick tasks and the print options
    services.set_list(vec!["FileUpload".into(), "None".into(), "PrintScreen".into()]);
    services.set_options(OptionsPatch::LockPosition(true));
    services.set_options(OptionsPatch::StayTopMost(true));
    services.set_options(OptionsPatch::RunAtStartup(true));
    services.save_position(120.4, 140.0);
    first.toolbar.hub.quick.save(vec![
        build_quick_task(
            "Mine",
            AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::SEND_IMAGE_TO_PRINTER,
            AfterUploadTasks::COPY_URL_TO_CLIPBOARD,
        ),
        build_quick_task("", AfterCaptureTasks::empty(), AfterUploadTasks::empty()),
    ]);
    let options = PrintOptions {
        margin: 12.0,
        center_image: true,
        show_print_dialog: false,
        default_printer_override: "Office".into(),
        ..PrintOptions::default()
    };
    first.toolbar.settings.set_print(options.clone());
    // One frame sends the edits to the settings, then the file is written
    frame(&mut first, &mut hook);
    save(&mut first);
    let text = std::fs::read_to_string(personal.join("ApplicationConfig.json")).expect("settings file");
    assert!(text.contains("\"ActionsToolbarList\""), "{text}");
    drop(first);

    // A fresh app on the same folder reads everything back
    let mut second = app(&personal);
    let mut hook = second.toolbar.settings.frame_hook();
    frame(&mut second, &mut hook);
    let state = second.toolbar.hub.services.state();
    assert_eq!(state.list, ["FileUpload", "None", "PrintScreen"]);
    assert!(state.lock_position && state.stay_top_most && state.run_at_startup);
    assert_eq!(second.toolbar.hub.services.saved_position(), Some((120.0, 140.0)));
    let quick = second.toolbar.hub.quick.list();
    assert_eq!(quick.len(), 2);
    assert_eq!(quick[0].name.as_deref(), Some("Mine"));
    assert_eq!(
        quick[0].after_capture,
        AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::SEND_IMAGE_TO_PRINTER
    );
    assert_eq!(quick[0].after_upload, AfterUploadTasks::COPY_URL_TO_CLIPBOARD);
    // The empty entry is still a separator
    assert!(quick[1].after_capture.is_empty());
    assert_eq!(second.toolbar.settings.print(), options);
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [FS-19-05] on a fresh install the defaults show: the six default jobs and nine quick tasks
#[test]
fn a_fresh_install_shows_the_default_strip_and_quick_tasks() {
    let personal = scratch("fresh");
    let mut composed = app(&personal);
    let mut hook = composed.toolbar.settings.frame_hook();
    // One frame loads the (empty) settings, so nothing saved means the defaults stay
    frame(&mut composed, &mut hook);
    let state = composed.toolbar.hub.services.state();
    assert_eq!(state.list.len(), 6);
    assert_eq!(state.list[0], "RectangleRegion");
    assert_eq!(composed.toolbar.hub.services.saved_position(), None);
    assert_eq!(composed.toolbar.hub.quick.list().len(), 9);
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [FS-19-05] edits made before the settings load wait for it instead of being lost or overwritten
#[test]
fn an_edit_before_the_first_load_is_kept_until_the_settings_exist() {
    let personal = scratch("early");
    let platform = Platform::unsupported(Arc::new(NativeFileSystem), Arc::new(NativePaths::detect()));
    let mut composed = compose(platform, &personal, &|_| None).expect("compose");
    let mut hook = composed.toolbar.settings.frame_hook();
    composed.toolbar.hub.services.set_list(vec!["None".into()]);
    // No document yet: the frame does nothing and the edit stays visible
    frame(&mut composed, &mut hook);
    assert_eq!(composed.toolbar.hub.services.state().list, ["None"]);
    // After the load the edit is written and stays
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    frame(&mut composed, &mut hook);
    assert_eq!(composed.toolbar.hub.services.state().list, ["None"]);
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [FS-19-05] a stored position that is not a point reads as "never moved"
#[test]
fn a_garbled_position_reads_as_never_moved() {
    let personal = scratch("garbled");
    let mut composed = app(&personal);
    let mut hook = composed.toolbar.settings.frame_hook();
    // A position that is not a point reads as "never moved"
    composed
        .dispatcher
        .dispatch(
            Request::new("settings.set", Origin::Ui)
                .params(json!({ "section": "application", "path": "ActionsToolbarPosition", "value": "x" })),
        )
        .expect("set");
    frame(&mut composed, &mut hook);
    assert_eq!(composed.toolbar.hub.services.saved_position(), None);
    let _ = std::fs::remove_dir_all(&personal);
}
