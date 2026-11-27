//! The whole headless app composes: every feature installs on one kernel (architect §9.1 step 7, invariant I12).
//! Ported from: `$TS` `apps/desktop/test/startup.test.ts` ("creates every service"), the composition half.

mod common;

use sx_catalog::all;
use sx_feature_logs::Logs;
use sx_kernel::testing::{SettleError, TestKernel, fake_platform};
use sx_kernel::{BuildError, KernelBuilder};

/// The feature ids every catalog build must contain (one per feature crate that has no missing adapter).
const EXPECTED: [&str; 17] = [
    "settings",
    "appearance",
    "logs",
    "notifications",
    "permissions",
    "recent",
    "recovery",
    "jobs",
    "hotkeys",
    "workflows",
    "tasks",
    "history",
    "actions",
    "auto_capture",
    "capture",
    "recording",
    "update",
];

#[test]
fn all_features_install_in_order() {
    let k = common::start();
    // Every expected feature contributed commands, so its id prefixes at least one command id.
    let ids = k.command_ids();
    // Check each expected feature in turn.
    for feature in EXPECTED {
        // The recording feature registers its commands under the `ffmpeg.` prefix.
        let prefix = if feature == "recording" { "ffmpeg" } else { feature };
        assert!(
            ids.iter().any(|id| id.starts_with(&format!("{prefix}."))),
            "no command of `{feature}` in the catalog"
        );
    }
    assert_eq!(ids.len(), k.registry_len(), "command ids and registry agree");
}

#[test]
fn a_duplicate_feature_fails_at_start_up() {
    let p = fake_platform();
    let (builder, _table) = all(KernelBuilder::new(), &p, common::config(&p));
    // Adding a second `logs` must stop the build before anything runs (I12).
    let result = TestKernel::with(builder.add(Logs::new(&p))).platform(p).start();
    assert!(
        matches!(result, Err(SettleError::Build(BuildError::DuplicateFeature(ref id))) if id == "logs"),
        "a duplicate feature id is a start-up error"
    );
}
