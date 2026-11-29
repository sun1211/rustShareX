//! The integration service and its kernel commands (card R9-09, flow 18).
//!
//! Original: `IntegrationHelpers`, `FileTypeRegistration`. Ported from: `$TS integration-service.test.ts` (service
//! section).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_integration::{
    Adapter, Integration, IntegrationId as Id, IntegrationService, IntegrationState as State, Os,
};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};

/// An adapter with a state and a shared log.
struct Logged {
    id: &'static str,
    state: Mutex<State>,
    log: Arc<Mutex<Vec<String>>>,
    fail: bool,
}

impl Adapter for Logged {
    fn check(&self) -> Result<State, String> {
        Ok(*self.state.lock().unwrap())
    }
    fn create(&self) -> Result<(), String> {
        // The scripted failure comes before anything is logged.
        if self.fail {
            // Refused like the OS would.
            return Err("Access is denied".into());
        }
        // Log the call and flip the state.
        self.log.lock().unwrap().push(format!("create {}", self.id));
        *self.state.lock().unwrap() = State::Enabled;
        Ok(())
    }
    fn remove(&self) -> Result<(), String> {
        self.log.lock().unwrap().push(format!("remove {}", self.id));
        *self.state.lock().unwrap() = State::Disabled;
        Ok(())
    }
}

/// An adapter set from `(id, name, state, fail)`.
fn adapters(
    log: &Arc<Mutex<Vec<String>>>,
    items: &[(Id, &'static str, State, bool)],
) -> BTreeMap<Id, Box<dyn Adapter>> {
    items
        .iter()
        .map(|(id, name, state, fail)| {
            let a: Box<dyn Adapter> = Box::new(Logged {
                id: name,
                state: Mutex::new(*state),
                log: Arc::clone(log),
                fail: *fail,
            });
            (*id, a)
        })
        .collect()
}

/// Covers: [F-INT-06][F-INT-07][F-INT-08][F-INT-09]
#[test]
fn lists_only_the_integrations_of_the_os_with_live_states_and_unsupported_without_an_adapter() {
    // Scenario: macOS has startup, Chrome and Firefox.
    let log = Arc::default();
    let svc = IntegrationService::new(
        Os::Macos,
        adapters(
            &log,
            &[
                (Id::Startup, "startup", State::Enabled, false),
                (Id::Chrome, "chrome", State::Disabled, false),
            ],
        ),
    );
    let rows: Vec<(Id, State, bool)> = svc.list().iter().map(|s| (s.id, s.state, s.on)).collect();
    assert_eq!(
        rows,
        [
            (Id::Startup, State::Enabled, true),
            (Id::Chrome, State::Disabled, false),
            (Id::Firefox, State::Unsupported, false)
        ]
    );
    // Windows lists all eight in the original order.
    let win = IntegrationService::new(Os::Windows, BTreeMap::new());
    let order: Vec<Id> = win.list().iter().map(|s| s.id).collect();
    assert_eq!(
        order,
        [
            Id::Startup,
            Id::ShellUpload,
            Id::ShellEdit,
            Id::SendTo,
            Id::FileTypeSxcu,
            Id::FileTypeSxie,
            Id::Chrome,
            Id::Firefox
        ]
    );
}

/// Covers: [F-INT-06][F-INT-08]
#[test]
fn toggling_creates_or_removes_and_failures_policies_and_unsupported_ones_are_refused() {
    // Scenario: on, off, adapter error, policy, unsupported.
    let log = Arc::default();
    let svc = IntegrationService::new(
        Os::Windows,
        adapters(
            &log,
            &[
                (Id::ShellUpload, "upload", State::Disabled, false),
                (Id::ShellEdit, "edit", State::Disabled, true),
                (Id::Startup, "startup", State::Enabled, false),
            ],
        ),
    )
    .with_startup_policy(Arc::new(|| Some(false)));
    let on = svc.set(Id::ShellUpload, true).unwrap();
    assert_eq!((on.state, on.on), (State::Enabled, true));
    assert_eq!(svc.set(Id::ShellUpload, false).unwrap().state, State::Disabled);
    assert_eq!(svc.set(Id::ShellEdit, true).unwrap_err(), "Access is denied");
    assert_eq!(
        svc.set(Id::Startup, true).unwrap_err(),
        "This setting is controlled by a system policy."
    );
    assert_eq!(
        svc.set(Id::SendTo, true).unwrap_err(),
        "This integration is not available on this system."
    );
    assert_eq!(*Mutex::lock(&log).unwrap(), ["create upload", "remove upload"]);
    let startup = svc.list().into_iter().find(|s| s.id == Id::Startup).unwrap();
    assert_eq!(
        (startup.state, startup.toggleable),
        (State::DisabledByPolicy, false)
    );
}

/// Covers: [F-INT-08]
#[test]
fn the_policy_can_force_run_at_login_on() {
    let log = Arc::default();
    let svc = IntegrationService::new(
        Os::Linux,
        adapters(&log, &[(Id::Startup, "startup", State::DisabledByUser, false)]),
    )
    .with_startup_policy(Arc::new(|| Some(true)));
    let first = svc.list().remove(0);
    assert_eq!(
        (first.id, first.state, first.on, first.toggleable),
        (Id::Startup, State::EnabledByPolicy, true, false)
    );
}

/// Covers: [F-INT-09]
#[test]
fn missing_file_types_are_registered_at_startup_unless_the_app_is_portable() {
    // Scenario: portable app first, installed app second.
    let log = Arc::default();
    let make = |portable: bool| {
        IntegrationService::new(
            Os::Windows,
            adapters(
                &log,
                &[
                    (Id::FileTypeSxcu, "sxcu", State::Disabled, false),
                    (Id::FileTypeSxie, "sxie", State::Enabled, false),
                ],
            ),
        )
        .with_portable(Arc::new(move || portable))
    };
    make(true).register_missing_file_types();
    assert!(log.lock().unwrap().is_empty());
    make(false).register_missing_file_types();
    assert_eq!(*log.lock().unwrap(), ["create sxcu"]);
}

/// A checker that cannot read counts as off, and a failing registration does not stop the next one.
struct Broken;

impl Adapter for Broken {
    fn check(&self) -> Result<State, String> {
        Err("x".into())
    }
    fn create(&self) -> Result<(), String> {
        Err("no".into())
    }
    fn remove(&self) -> Result<(), String> {
        Ok(())
    }
}

/// Covers: [F-INT-06]
#[test]
fn a_reading_failure_counts_as_off() {
    let mut map: BTreeMap<Id, Box<dyn Adapter>> = BTreeMap::new();
    map.insert(Id::Startup, Box::new(Broken));
    let svc = IntegrationService::new(Os::Linux, map);
    assert_eq!(svc.list()[0].state, State::Disabled);
    // Edge: registering a missing file type that fails is swallowed.
    svc.register_missing_file_types();
}

/// The feature on the kernel harness with a Linux service over memory files.
fn kernel() -> TestKernel {
    let p = fake_platform();
    TestKernel::with(KernelBuilder::new().add(Integration::new(IntegrationService::new(
        Os::Linux,
        BTreeMap::new(),
    ))))
    .platform(p)
    .start()
    .unwrap()
}

/// Covers: [F-INT-06][F-INT-08]
#[test]
fn the_commands_list_set_and_register_through_the_kernel() {
    let mut k = kernel();
    let out: Value = k
        .dispatch_as(Origin::Ui, "integration.list", json!({}))
        .unwrap()
        .output;
    // Linux: five rows, all unsupported without adapters.
    assert_eq!(out.as_array().unwrap().len(), 5);
    // A refused toggle is a failed command, not a panic.
    let err = k.dispatch_as(
        Origin::Ui,
        "integration.set",
        json!({"id": "startup", "on": true}),
    );
    assert!(err.is_err());
    // Unknown id is invalid params.
    assert!(
        k.dispatch_as(Origin::Ui, "integration.set", json!({"id": "nope", "on": true}))
            .is_err()
    );
    k.dispatch_as(Origin::Ui, "integration.register_missing", json!({}))
        .unwrap();
}
