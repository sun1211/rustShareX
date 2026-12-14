//! The `notifications` core feature: toast queue, placement, duration and auto-hide, fullscreen suppression, the twelve
//! toast click actions as commands, sounds as effects (architect §5.5, plan R4-03).
//!
//! Original: `NotificationWindow` rules, `TaskHelpers.PlayNotificationSoundAsync`, `TaskHelpers.ToggleHotkeys`,
//! `HotkeyManager.ShowFailedHotkeys`. Ported from: `$TS services/{notification-service,hotkey-notices}.ts`. No window
//! here: the toast window (R5-12) draws `NotificationsState.current` and reports clicks and hover.

pub mod commands;
pub mod rules;
pub mod settings;
pub mod state;
#[cfg(feature = "ui")]
pub mod ui;

/// The English catalog; the host adds it to the translator under the feature name `notifications`.
pub const NOTIFICATIONS_EN: &str = include_str!("../i18n/en.ftl");

pub use rules::{NotificationSound, ToastContext, can_execute};
pub use settings::{NotificationSettings, ToastButton, ToastPlacement};
pub use state::{NotificationsEnv, NotificationsState, Toast, WorkArea};

use std::sync::Arc;
use sx_contracts::contrib::toast_action::ToastAction;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the platform parts its commands use (the kernel's effect environment does not carry them yet).
pub struct Notifications {
    env: NotificationsEnv,
}

impl Notifications {
    /// Notifications on the platform's sound player.
    pub fn new(platform: &Platform) -> Self {
        Self {
            env: NotificationsEnv {
                sound: Arc::clone(&platform.sound),
                displays: Arc::clone(&platform.displays),
                cursor: Arc::clone(&platform.cursor),
            },
        }
    }
}

impl Feature for Notifications {
    fn id(&self) -> &'static str {
        "notifications"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The sound player first: commands read it from this slice.
        ins.slice(false, self.env.clone())?;
        // The state the toast window reads.
        ins.slice(true, NotificationsState::default())?;
        // The twelve toast actions as a contribution table (the toast window lists them for the button editor).
        for (action, id, label_key) in rules::TOAST_ACTIONS {
            ins.contribute(
                id,
                ToastAction {
                    id,
                    label_key,
                    action,
                },
            )?;
        }
        commands::install(ins)
    }
}
