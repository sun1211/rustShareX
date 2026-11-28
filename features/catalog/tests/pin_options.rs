//! Pin options saved from the options window reach the settings file through the full catalog (R6-06).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{config, platform};
use serde_json::json;
use std::path::Path;
use sx_catalog::all;
use sx_contracts::origin::Origin;
use sx_feature_pin::PinHub;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::TestKernel;

/// Covers: [F-PIN-01] saved pin options are written under `DefaultTaskSettings.ToolsSettings.PinToScreenOptions`
#[test]
fn saved_pin_options_land_in_the_application_settings_file() {
    // Step of the scenario, checked against the real app
    let (p, _fakes) = platform();
    let hub = PinHub::new();
    let mut cfg = config(&p);
    cfg.pin = Some(hub.clone());
    let (builder, table) = all(KernelBuilder::new(), &p, cfg);
    let mut k = TestKernel::with(builder).platform(p).start().unwrap();
    table.fill_from(k.dispatcher().registry());
    k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    // The window's save path: the hub gives the stored value, the settings command writes it
    let mut settings = hub.options();
    settings.initial_scale = 150;
    let value = hub.save_options(settings, None);
    k.dispatch_as(
        Origin::Ui,
        "settings.set",
        json!({
            "section": "application",
            "path": "DefaultTaskSettings.ToolsSettings.PinToScreenOptions",
            "value": value,
        }),
    )
    .unwrap();
    k.dispatch_as(Origin::Ui, "settings.save", json!({ "kind": "application" }))
        .unwrap();
    k.settle().unwrap();
    let text = String::from_utf8(
        k.platform()
            .fs
            .read(Path::new("/test/ShareX/ApplicationConfig.json"))
            .unwrap(),
    )
    .unwrap();
    assert!(text.contains("PinToScreenOptions"), "{text}");
    assert!(text.contains("150"), "{text}");
}
