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
use sx_contracts::events::settings::SettingsChanged;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::hotkey_status::HotkeyStatus;
use sx_hotkeys_model::HotkeyPlatform;
use sx_kernel::inbox::{InboxItem, InboxSender};
use sx_kernel::scheduler::Clock;
use sx_kernel::{Command, CommandRequest, Feature, FeatureKind, InstallError, Installer};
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

/// The sink for `GlobalHotkeys::set_sink`: posts `hotkeys.press` with origin `Hotkey`, stamped with the clock. An id that
/// is no workflow is the command another feature registered its key for, and runs as it is.
pub fn press_sink(sender: InboxSender, clock: Arc<dyn Clock>) -> HotkeySink {
    Box::new(move |id| {
        // The press time is what the repeat limit compares.
        let at_ms = u64::try_from(clock.now().as_millis()).unwrap_or(u64::MAX);
        // A workflow has rules of its own (repeat limit, fullscreen)
        let request = if id.starts_with("workflow:") {
            CommandRequest {
                id: "hotkeys.press".into(),
                params: serde_json::json!({ "id": id, "atMs": at_ms }),
            }
        } else {
            CommandRequest {
                id: id.to_owned().into(),
                params: serde_json::json!({}),
            }
        };
        sender.post(InboxItem {
            request,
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
        // The saved `DisableHotkeys` decides what is registered: it is applied when the application document loads or
        // changes (Original: `HotkeyManager.RegisterHotkey` reads `Settings.DisableHotkeys`; `$TS` `disabled()` reads it live).
        ins.subscribe::<SettingsChanged>(|e, view, rx| {
            // Only the application document holds the flag.
            if e.section != "application" {
                return;
            }
            // The shared config view carries the document's switches; without it nothing can be applied.
            let Some(menu) = view.get::<AppConfigView>().map(|v| &v.menu_settings) else {
                return;
            };
            // `menu_settings` is `Null` until the settings load: there is no saved flag to apply yet.
            if !menu.is_object() {
                return;
            }
            // A document without the member means enabled (the original's default).
            let disabled = menu
                .get("DisableHotkeys")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            rx.enqueue(CommandRequest {
                id: commands::Settings::ID.into(),
                params: serde_json::json!({ "disableHotkeys": disabled }),
            });
        });
        commands::install(ins)
    }
}
