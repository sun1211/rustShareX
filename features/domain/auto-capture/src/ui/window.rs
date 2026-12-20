//! The shell content of the auto capture window (S-CAP-05).

use super::model::build_view;
use super::render::{AutoAction, Look, WindowState, render_window};
use crate::state::{AutoCaptureState, OptionsSlice};
use egui::Ui;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

/// What the host does when "Select region" is pressed: it opens the overlay and stores the answer itself.
pub trait RegionPicker: Send + Sync {
    /// Starts the pick; returns at once.
    fn pick(&self);
}

/// The window over the feature's slices.
pub struct AutoCaptureWindow {
    picker: Arc<dyn RegionPicker>,
    state: WindowState,
    seen_opens: AtomicU64,
}

impl AutoCaptureWindow {
    /// A window whose "Select region" goes to `picker`.
    pub fn new(picker: Arc<dyn RegionPicker>) -> Self {
        Self {
            picker,
            state: WindowState::default(),
            seen_opens: AtomicU64::new(0),
        }
    }
}

/// An intent that runs one `auto_capture.*` command.
fn intent(id: &str, params: Value) -> Intent {
    Intent::Run(Request::new(id, Origin::Ui).params(params))
}

/// The command a user action becomes; `SelectRegion` goes to the picker instead.
fn command_of(action: &AutoAction) -> Option<Intent> {
    // One command per action
    match action {
        AutoAction::Start => Some(intent("auto_capture.start", json!({}))),
        AutoAction::Stop => Some(intent("auto_capture.stop", json!({}))),
        AutoAction::SelectRegion => None,
        AutoAction::Fullscreen => Some(intent("auto_capture.configure", json!({ "fullscreen": true }))),
        AutoAction::Repeat(v) => Some(intent("auto_capture.configure", json!({ "repeatTime": v }))),
        AutoAction::Minimize(v) => Some(intent("auto_capture.configure", json!({ "minimizeToTray": v }))),
        AutoAction::Wait(v) => Some(intent("auto_capture.configure", json!({ "waitUpload": v }))),
    }
}

impl WindowContent for AutoCaptureWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let options = cx
            .view
            .get::<OptionsSlice>()
            .map(|o| o.0.clone())
            .unwrap_or_default();
        let state = cx.view.get::<AutoCaptureState>().cloned().unwrap_or_default();
        let view = build_view(&options, &state, self.state.picked);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The status bar runs edge to edge, so the panel has no margin of its own
        let actions = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| render_window(ui, &look, &view, &mut self.state))
            .inner;
        // The countdown is a timer in the kernel: keep reading it while a run is under way; an idle window asks for nothing
        // (plan v6 card R-01, RC3)
        if view.running {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        // Each action is a command, or the host's region pick
        for action in &actions {
            // The pick is not a command
            if *action == AutoAction::SelectRegion {
                self.picker.pick();
            }
            // Actions without a command add nothing
            if let Some(command) = command_of(action) {
                cx.intents.push(command);
            }
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<AutoCaptureState>().map_or(0, |s| s.window_opens);
        // The job's request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, Ordering::SeqCst) {
            Some(true)
        } else {
            None
        }
    }
}
