//! The effects feature on real parts: the job opens the window state, and a preset goes from settings through edits, a
//! rendered preview and a `.sxie` package to another folder, with `libs/effects` and the codecs unmocked.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::FakeHost;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_effects::feature::{Effects, EffectsWindowState};
use sx_feature_effects::service::{EffectsFiles, PackStatus};
use sx_feature_effects::session::{Action, EffectsSession, Outgoing};
use sx_feature_effects::store::{presets_from_settings, presets_to_settings};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::TestKernel;
use sx_platform::fake::MemoryFileSystem;
use sx_raster::RgbaImage;
use sx_sharex_json::Value;

fn picture() -> RgbaImage {
    RgbaImage::new(8, 8, vec![100; 8 * 8 * 4]).unwrap()
}

/// Covers: [F-FX-03] the ImageEffects job's command asks for the window, with the file it came with
#[test]
fn open_command_requests_the_window() {
    let mut k = TestKernel::with(KernelBuilder::new().add(Effects))
        .start()
        .unwrap();
    k.dispatch_as(Origin::Ui, "effects.open", json!({})).unwrap();
    k.dispatch_as(Origin::Ui, "effects.open", json!({ "file": "/p/a.png" }))
        .unwrap();
    let state = k.view().get::<EffectsWindowState>().unwrap().clone();
    assert_eq!(state.window_opens, 2);
    assert_eq!(state.file.as_deref(), Some("/p/a.png"));
    // The path is user content: it stays out of the inspectable state
    assert!(!serde_json::to_string(&state).unwrap().contains("a.png"));
}

/// Covers: [F-FX-03] settings → edit parameters → preview → package → import in another folder
#[test]
fn preset_round_trips_through_edit_preview_and_package() {
    let host = FakeHost::new();
    host.fs.seed(Path::new("/fx/Logo/logo.png"), b"png-bytes");
    let stored = json!([{ "Name": "Logo", "Effects": [] }]);
    let presets = presets_from_settings(Some(&stored), Some(0));
    let mut session = EffectsSession::new(&presets, Some(picture()), true);
    session.refresh();
    let before = session.preview.image.clone().unwrap();
    // Edit: a brightness effect with a changed amount
    session.apply(Action::EffectAdd("legacy.Brightness".to_owned()), &host);
    session.apply(
        Action::Param("Value".to_owned(), sx_effects::number_value(50.0)),
        &host,
    );
    session.refresh();
    let after = session.preview.image.clone().unwrap();
    assert_ne!(before.data(), after.data(), "the preview shows the effect");
    // Every change was reported for saving, the last one with both edits
    let last = session
        .take_outgoing()
        .into_iter()
        .rev()
        // One branch per case
        .find_map(|o| match o {
            Outgoing::SavePresets(state) => Some(state),
            Outgoing::StartFile(_) | Outgoing::Close => None,
        })
        .unwrap();
    let (list, selected) = presets_to_settings(&last);
    assert_eq!(selected, 0);
    assert_eq!(list[0]["Effects"].as_array().unwrap().len(), 1);
    // Package with the assets, then import into a different folder (a different machine)
    let preset = last.presets[0].clone();
    assert_eq!(
        host.files.package(&preset, "/fx/Logo", "/fx/Logo.sxie", false),
        PackStatus::Created
    );
    assert_eq!(
        host.files.package(&preset, "/fx/Logo", "/fx/Logo.sxie", false),
        PackStatus::Exists
    );
    assert_eq!(
        host.files.package(&preset, "/fx/Logo", "/fx/Logo.sxie", true),
        PackStatus::Created
    );
    let other_fs = Arc::new(MemoryFileSystem::new());
    other_fs.seed(Path::new("/other/Logo.sxie"), &host.fs_read("/fx/Logo.sxie"));
    let other = EffectsFiles::new(other_fs.clone(), "/other/fx");
    let imported = other.import(Path::new("/other/Logo.sxie")).unwrap();
    // The key order is bookkeeping of the stored form, everything else survives
    assert_eq!(imported.name, preset.name);
    assert_eq!(imported.effects[0].effect_id, preset.effects[0].effect_id);
    assert_eq!(imported.effects[0].params, preset.effects[0].params);
    assert!(other_fs.exists(Path::new("/other/fx/Logo/logo.png")));
}

/// Covers: [F-FX-03] a package cannot point a picture effect at a file outside the effects folder, nor pack one from there
#[test]
fn unsafe_paths_are_refused() {
    let host = FakeHost::new();
    let mut session = EffectsSession::new(&presets_from_settings(None, None), Some(picture()), true);
    session.apply(Action::EffectAdd("legacy.DrawImage".to_owned()), &host);
    session.apply(
        Action::Param(
            "ImageLocation".to_owned(),
            Value::String("/etc/passwd.png".to_owned()),
        ),
        &host,
    );
    let preset = session.presets.presets[0].clone();
    assert_eq!(
        host.files.package(&preset, "/etc", "/fx/a.sxie", false),
        PackStatus::AssetsOutside
    );
    assert_eq!(host.files.package(&preset, "", "", false), PackStatus::NoOutput);
    // Packed without assets, the foreign path is blanked on the way in
    assert_eq!(
        host.files.package(&preset, "", "/fx/a.sxie", false),
        PackStatus::Created
    );
    let imported = host.files.import(Path::new("/fx/a.sxie")).unwrap();
    assert_eq!(
        imported.effects[0].params.get("ImageLocation"),
        Some(&Value::String(String::new()))
    );
    // A file that is no package imports nothing
    host.fs.seed(Path::new("/fx/bad.sxie"), b"not a zip");
    assert_eq!(
        host.files.import(Path::new("/fx/bad.sxie")).err(),
        Some("not-a-zip")
    );
}
