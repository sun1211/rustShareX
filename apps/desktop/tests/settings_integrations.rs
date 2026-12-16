//! The Integration page's list over the integration service (S-SET-01, F-INT-05, UI-F-9-04..05): the page lists what the service lists for
//! this OS, with the ids and states the settings window draws, and a switch goes to the adapter of that row.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::settings_host::ServiceIntegrations;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use sx_feature_integration::{
    Adapter, IntegrationId as Id, IntegrationService, IntegrationState as State, Os,
};
use sx_feature_settings::ui::editors::{IntegrationList, IntegrationState as Shown};

/// An adapter with a state, a shared log and an optional refusal.
struct Scripted {
    name: &'static str,
    state: Mutex<State>,
    log: Arc<Mutex<Vec<String>>>,
    refuse: Option<&'static str>,
}

impl Adapter for Scripted {
    fn check(&self) -> Result<State, String> {
        Ok(*self.state.lock().unwrap())
    }
    fn create(&self) -> Result<(), String> {
        // The scripted refusal comes before anything is logged
        if let Some(reason) = self.refuse {
            return Err(reason.to_owned());
        }
        self.log.lock().unwrap().push(format!("create {}", self.name));
        *self.state.lock().unwrap() = State::Enabled;
        Ok(())
    }
    fn remove(&self) -> Result<(), String> {
        self.log.lock().unwrap().push(format!("remove {}", self.name));
        *self.state.lock().unwrap() = State::Disabled;
        Ok(())
    }
}

/// A Mac's service: start-up (switched off by the user in System Settings), Chrome on, Firefox off and refusing to switch on.
fn mac_service(log: &Arc<Mutex<Vec<String>>>) -> IntegrationService {
    let mut adapters: BTreeMap<Id, Box<dyn Adapter>> = BTreeMap::new();
    // One scripted adapter per row of a Mac
    for (id, name, state, refuse) in [
        (Id::Startup, "startup", State::DisabledByUser, None),
        (Id::Chrome, "chrome", State::Enabled, None),
        (Id::Firefox, "firefox", State::Disabled, Some("Access is denied")),
    ] {
        adapters.insert(
            id,
            Box::new(Scripted {
                name,
                state: Mutex::new(state),
                log: Arc::clone(log),
                refuse,
            }),
        );
    }
    IntegrationService::new(Os::Macos, adapters)
}

/// Covers: [UI-F-9-04][S-SET-01] the list is what the service lists for the OS, in the order of the old page, with the ids the window
/// draws and the states the OS reported (Windows-only rows are not listed on a Mac)
#[test]
fn the_list_holds_the_rows_of_this_os_with_their_states() {
    let log = Arc::default();
    let list = ServiceIntegrations::new(Arc::new(mac_service(&log)));
    let rows = list.rows();
    // The rows and their ids
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["startup", "chrome", "firefox"]);
    // The states: off by the user (a locked note), on, off
    let seen: Vec<(Shown, bool)> = rows.iter().map(|r| (r.state, r.on)).collect();
    assert_eq!(
        seen,
        [
            (Shown::DisabledByUser, false),
            (Shown::Enabled, true),
            (Shown::Disabled, false)
        ]
    );
}

/// Covers: [UI-F-9-05][S-SET-01] a switch reaches the adapter of its row, the next read shows it, and a refusal says why
#[test]
fn a_switch_reaches_its_adapter_and_a_refusal_says_why() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let list = ServiceIntegrations::new(Arc::new(mac_service(&log)));
    // 1. Chrome off: its adapter removes the registration and the row reads off
    list.set("chrome", false).unwrap();
    assert_eq!(log.lock().unwrap().as_slice(), ["remove chrome"]);
    assert!(!list.rows().iter().find(|r| r.id == "chrome").unwrap().on);
    // 2. Firefox on is refused by the OS: the reason comes back and the row stays off
    let refused = list.set("firefox", true).unwrap_err();
    assert!(refused.contains("Access is denied"), "{refused}");
    assert!(!list.rows().iter().find(|r| r.id == "firefox").unwrap().on);
    // 3. A row the service does not know is an error, not a silent no-op
    assert!(list.set("shell-upload", true).is_err());
}

/// Covers: [UI-S-04-12] The Open… button of the personal folder (old window, `$TS folder-editors.tsx`): the settings host hands that exact folder to the
/// platform launcher, and a folder the OS cannot open is not an error the window must handle.
#[test]
fn the_settings_host_opens_a_folder_through_the_platform_launcher() {
    use sharex_desktop::settings_host::NativeSettingsHost;
    use std::path::PathBuf;
    use sx_feature_settings::ui::windows::SettingsHost;
    use sx_platform::fake::{LaunchCall, RecordingLauncher, ScriptedDialogs};
    let launcher = RecordingLauncher::new();
    let host = NativeSettingsHost::new(Arc::new(ScriptedDialogs::default()), Arc::new(launcher.clone()));
    // 1. The folder reaches the launcher as a path to open
    host.open_path("/Users/me/Documents/ShareX");
    assert_eq!(
        launcher.calls(),
        [LaunchCall::Path(PathBuf::from("/Users/me/Documents/ShareX"))]
    );
    // 2. A refusing launcher does not panic the window
    let refusing = RecordingLauncher::with_fs(sx_platform::fake::MemoryFileSystem::default());
    NativeSettingsHost::new(Arc::new(ScriptedDialogs::default()), Arc::new(refusing.clone()))
        .open_path("/gone");
    assert!(refusing.calls().is_empty());
}
