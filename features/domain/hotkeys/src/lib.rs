//! The `hotkeys` feature: registers the workflows' global hotkeys and turns presses into `workflows.trigger`
//! (architect §5.5, plan R4-04).
//!
//! Original: `HotkeyManager`. Ported from: `$TS packages/core/src/services/hotkey-service.ts` and
//! `hotkey-notices.ts`. The OS sink only posts to the inbox: the composition root installs [`press_sink`].

pub mod commands;
pub mod notices;
pub mod state;

pub use state::{Entry, HotkeysState, Pressed, RegistrationFailed, Status, Toggled};
use state::{HotkeysDeps, HotkeysEnv};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_contracts::shared::hotkey_status::HotkeyStatus;
use sx_hotkeys_model::HotkeyPlatform;
use sx_kernel::inbox::{InboxItem, InboxSender};
use sx_kernel::scheduler::Clock;
use sx_kernel::{CommandRequest, Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;
use sx_platform::input::HotkeySink;

/// The feature.
pub struct Hotkeys {
    deps: Arc<HotkeysDeps>,
}

impl Hotkeys {
    /// Hotkeys over the platform's registration and window inspector; `os` picks the display text and hints.
    pub fn new(platform: &Platform, os: HotkeyPlatform) -> Self {
        Self {
            deps: Arc::new(HotkeysDeps {
                hotkeys: Arc::clone(&platform.hotkeys),
                windows: Arc::clone(&platform.windows),
                os,
            }),
        }
    }
}

/// The sink for `GlobalHotkeys::set_sink`: posts `hotkeys.press` with origin `Hotkey`, stamped with the clock.
pub fn press_sink(sender: InboxSender, clock: Arc<dyn Clock>) -> HotkeySink {
    Box::new(move |id| {
        // The press time is what the repeat limit compares.
        let at_ms = u64::try_from(clock.now().as_millis()).unwrap_or(u64::MAX);
        sender.post(InboxItem {
            request: CommandRequest {
                id: "hotkeys.press".into(),
                params: serde_json::json!({ "id": id, "atMs": at_ms }),
            },
            origin: Origin::Hotkey,
            stamp: None,
        });
    })
}

impl Feature for Hotkeys {
    fn id(&self) -> &'static str {
        "hotkeys"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The status the settings page and the status bar read.
        ins.slice(true, HotkeysState::default())?;
        // The outcome the hotkey settings window reads without knowing this feature.
        ins.slice(
            true,
            HotkeyStatus {
                enabled: true,
                ..HotkeyStatus::default()
            },
        )?;
        // The platform handles; never written.
        ins.slice(false, HotkeysEnv(Arc::clone(&self.deps)))?;
        // A toggle plays the sound and shows the tip with the triggering workflow's settings (FS-03-07).
        ins.subscribe::<Toggled>(|e, _view, rx| {
            rx.enqueue(CommandRequest {
                id: "notifications.hotkeys_toggled".into(),
                params: serde_json::json!({ "disabled": e.disabled, "settings": e.settings }),
            });
        });
        commands::install(ins)
    }
}
