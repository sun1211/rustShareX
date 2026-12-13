//! The window host of the image tools: the jobs that open the background remover and Analyze image windows, and the
//! hub the windows read (S-TOOL-09, S-TOOL-13).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_tools_image::host::{ImageToolsHost, ToolsImageWindows};
use sx_feature_tools_image::real::{NoIo, platform_deps};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};

/// A kernel with the windows feature over the fake platform, plus the host to read the hub.
fn kernel() -> (TestKernel, ImageToolsHost) {
    let p = fake_platform();
    // One picture in the memory file system
    p.fs.write_atomic(Path::new("/pics/a.png"), &[1, 2, 3], false)
        .unwrap();
    let deps = platform_deps(
        Arc::clone(&p.fs),
        Arc::clone(&p.http),
        Arc::clone(&p.secure_store),
        Arc::clone(&p.ml),
        Path::new("/test"),
    );
    let host = ImageToolsHost::new(Arc::new(deps), Arc::new(NoIo));
    let k = TestKernel::with(KernelBuilder::new().add(ToolsImageWindows::new(host.clone())))
        .platform(p)
        .start()
        .unwrap();
    (k, host)
}

/// Runs a command as the UI.
fn ui(k: &mut TestKernel, id: &str, params: Value) -> Result<Value, sx_kernel::CommandError> {
    k.dispatch_as(Origin::Ui, id, params).map(|d| d.output)
}

/// Covers: [F-IMG-REMOVE]
#[test]
fn the_remover_job_opens_the_session_with_the_handed_file() {
    // Scenario: start without a file, with a file, then close.
    let (mut k, host) = kernel();
    assert!(host.hub().remover().is_none());
    ui(&mut k, "tools_image.remover.start", json!({})).unwrap();
    assert_eq!(host.hub().remover().unwrap().file, None);
    ui(
        &mut k,
        "tools_image.remover.start",
        json!({"file": "/pics/a.png"}),
    )
    .unwrap();
    let session = host.hub().remover().unwrap();
    assert_eq!(session.file.as_deref(), Some("/pics/a.png"));
    // Each start is a new session so the window reloads
    assert!(session.id > 1);
    ui(&mut k, "tools_image.remover.close", json!({})).unwrap();
    assert!(host.hub().remover().is_none());
}

/// Covers: [F-T-13]
#[test]
fn the_analyze_job_opens_empty_or_with_a_readable_file_only() {
    // Scenario: empty window, a readable file, an unreadable file (refused, previous session kept).
    let (mut k, host) = kernel();
    ui(&mut k, "tools_image.analyze.start", json!({})).unwrap();
    let empty = host.hub().analyze().unwrap();
    assert!(empty.image.is_none());
    assert_eq!(empty.name, "");
    ui(
        &mut k,
        "tools_image.analyze.start",
        json!({"file": "/pics/a.png"}),
    )
    .unwrap();
    let shown = host.hub().analyze().unwrap();
    assert_eq!(shown.name, "a.png");
    assert_eq!(shown.image.as_deref().map(Vec::as_slice), Some(&[1u8, 2, 3][..]));
    // An unreadable file is an error and the window keeps what it had
    assert!(
        ui(
            &mut k,
            "tools_image.analyze.start",
            json!({"file": "/pics/none.png"})
        )
        .is_err()
    );
    assert_eq!(host.hub().analyze().unwrap().name, "a.png");
    ui(&mut k, "tools_image.analyze.close", json!({})).unwrap();
    assert!(host.hub().analyze().is_none());
}

/// Covers: [F-T-13]
#[test]
fn the_options_window_opens_and_closes_with_the_analyze_window() {
    // Scenario: open the options window, close the analyze window, the options window goes too.
    let (mut k, host) = kernel();
    ui(&mut k, "tools_image.analyze.start", json!({})).unwrap();
    ui(
        &mut k,
        "tools_image.analyze.options_window",
        json!({"open": true}),
    )
    .unwrap();
    assert!(host.hub().options_open());
    ui(&mut k, "tools_image.analyze.close", json!({})).unwrap();
    assert!(!host.hub().options_open());
}

/// Covers: [F-T-09][F-T-10][F-T-11][F-T-12][F-T-13][F-T-14][F-T-15][F-T-16]
#[test]
fn every_tool_job_opens_and_closes_its_window() {
    // Scenario: each tool starts with a file, shows in the hub, and closes by its id.
    let (mut k, host) = kernel();
    // Every tool goes through the same open and close round trip
    for tool in sx_feature_tools_image::tools::Tool::ALL {
        let start = format!("tools_image.{}.start", tool.id());
        assert!(host.hub().tool(tool).is_none());
        ui(&mut k, &start, json!({"file": "/pics/a.png"})).unwrap();
        assert_eq!(
            host.hub().tool(tool).unwrap().files,
            vec!["/pics/a.png".to_owned()]
        );
        ui(&mut k, "tools_image.tool.close", json!({"tool": tool.id()})).unwrap();
        assert!(host.hub().tool(tool).is_none());
    }
}

/// Covers: [F-T-09][S-TOOL-01]
#[test]
fn a_tool_setting_is_saved_and_loaded_beside_the_models_folder() {
    // Scenario: the combiner layout is saved, then read back by the next window.
    let (_k, host) = kernel();
    assert_eq!(host.load_setting("combiner"), None);
    host.save_setting("combiner", json!({"space": 12}));
    assert_eq!(host.load_setting("combiner"), Some(json!({"space": 12})));
}
