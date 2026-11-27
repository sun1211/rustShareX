//! Slices of the update feature. Nothing here is user content; release URLs are public.

use crate::model::{UpdateInfo, UpdateSource};
use serde::{Serialize, Serializer};
use std::sync::Arc;
use sx_platform::launcher::Launcher;
use sx_platform::updater::Updater;

/// The update question that is on screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Question {
    /// The offered update.
    pub info: UpdateInfo,
    /// The first question of this session (the window shows the changelog hint).
    pub first: bool,
}

/// What a manual check says when no question follows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Notice {
    /// "ShareX is up to date."
    UpToDate,
    /// The check or the download failed; the text is safe to show.
    Failed(String),
}

/// What the About window's quiet probe found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Probe {
    /// A newer version exists.
    Available,
    /// Nothing newer.
    UpToDate,
    /// The feed could not be read.
    Failed,
    /// `DisableUpdateCheck`: the panel is hidden.
    Disabled,
}

/// Settings, session flags and the question of the update manager.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    /// `AutoCheckUpdate`.
    pub auto_check: bool,
    /// `UpdateChannel`: `Release`, `PreRelease` or `Dev`.
    pub channel: String,
    /// The `DisableUpdateCheck` policy.
    pub policy_disabled: bool,
    /// A portable build opens the release page instead of installing.
    pub portable: bool,
    /// The hourly check is scheduled.
    pub running: bool,
    /// Cleared by answering No: no automatic check until restart.
    pub session_enabled: bool,
    /// The question or its install is in progress.
    pub window_open: bool,
    /// The next question is the first of the session.
    pub first_check: bool,
    /// The open question.
    pub question: Option<Question>,
    /// Download progress 0-100 while installing.
    pub progress: Option<u8>,
    /// The result of the last manual check or the last failed install.
    pub notice: Option<Notice>,
    /// The update the last probe found.
    pub found: Option<UpdateInfo>,
    /// The last probe.
    pub probe: Option<Probe>,
    /// An update is staged and applies when the app quits.
    pub install_pending: bool,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            auto_check: true,
            channel: "Release".to_owned(),
            policy_disabled: false,
            portable: false,
            running: false,
            session_enabled: true,
            window_open: false,
            first_check: true,
            question: None,
            progress: None,
            notice: None,
            found: None,
            probe: None,
            install_pending: false,
        }
    }
}

/// The feed and the platform pieces, reachable from commands through a never-written slice.
pub struct UpdateDeps {
    /// Asks the release feed.
    pub source: Arc<dyn UpdateSource>,
    /// Downloads, verifies and stages installers.
    pub updater: Arc<dyn Updater>,
    /// Opens the release page of portable builds.
    pub launcher: Arc<dyn Launcher>,
}

/// Holds [`UpdateDeps`].
#[derive(Clone)]
pub struct UpdateEnv(pub Arc<UpdateDeps>);

impl Serialize for UpdateEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting.
        serializer.serialize_unit()
    }
}
