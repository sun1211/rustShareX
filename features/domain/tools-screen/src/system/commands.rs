//! The commands of the system tool windows: opening and closing them, and every change they make. A window reads the
//! services directly and asks for changes through these commands, so the control surface and the tests reach them too.
//!
//! Original: the click handlers of `BorderlessWindowForm`, `InspectWindowForm`, `ClipboardViewerForm`,
//! `NetworkMonitorForm`. Ported from `$TS apps/desktop/src/main/tool-jobs.ts` (the window tool jobs).

use super::SystemTools;
use super::hub::SystemTool;
use super::windows::BorderlessOptions;
use crate::host::{NoParams, host};
use serde::{Deserialize, Serialize};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};

/// The system tools of the context; a host without them cannot run these commands.
fn system(ctx: &Ctx) -> Result<SystemTools, CommandError> {
    // The host must have been built with the system tools
    host(ctx)?
        .system()
        .cloned()
        .ok_or_else(|| failed("tools-screen-system", String::new()))
}

/// A failed command with its reason.
fn failed(key: &str, detail: String) -> CommandError {
    CommandError::Failed {
        key: key.to_owned(),
        detail,
    }
}

/// Declares a command: its id, the key of its name, its params and its body over the system tools.
macro_rules! system_command {
    ($(#[$doc:meta])* $name:ident, $id:literal, $params:ty, |$sys:ident, $p:ident| $body:block) => {
        $(#[$doc])*
        pub struct $name;

        impl Command for $name {
            const ID: &'static str = $id;
            type Params = $params;
            type Output = ();

            fn metadata() -> CommandMeta {
                CommandMeta::new(concat!("cmd.", $id))
            }

            fn run(ctx: &mut Ctx, $p: $params) -> Result<(), CommandError> {
                let $sys = system(ctx)?;
                $body
            }
        }
    };
}

/// Params with an id (a window, a choice).
#[derive(Deserialize, Serialize)]
pub struct IdParams {
    /// The id.
    pub id: String,
}

/// Params of the borderless toggle.
#[derive(Deserialize, Serialize)]
pub struct TitleParams {
    /// The window title typed or chosen.
    pub title: String,
}

/// Params of the borderless options.
#[derive(Deserialize, Serialize)]
pub struct OptionsParams {
    /// Keep the typed title.
    pub remember_window_title: bool,
    /// The title.
    pub window_title: String,
    /// Close after a successful toggle.
    pub auto_close_window: bool,
    /// Keep the taskbar visible.
    pub exclude_taskbar_area: bool,
}

/// Params of the inspect target (`None` clears it).
#[derive(Deserialize, Serialize)]
pub struct TargetParams {
    /// The window id.
    pub id: Option<String>,
}

/// Params of the inspect pick.
#[derive(Deserialize, Serialize)]
pub struct PickParams {
    /// Pick a control instead of a window.
    pub controls: bool,
}

/// Params of the top-most switch.
#[derive(Deserialize, Serialize)]
pub struct TopMostParams {
    /// Whether the window should stay on top.
    pub on: bool,
}

/// Params of the opacity slider.
#[derive(Deserialize, Serialize)]
pub struct OpacityParams {
    /// Percent, 10 to 100.
    pub percent: i32,
}

/// Params of the commands that copy a text.
#[derive(Deserialize, Serialize)]
pub struct TextParams {
    /// The text.
    pub text: String,
}

system_command!(
    /// `BorderlessWindow`: opens the tool.
    OpenBorderless,
    "tools_screen.borderless.open",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::Borderless, true);
        Ok(())
    }
);

system_command!(
    /// Closes the borderless tool.
    CloseBorderless,
    "tools_screen.borderless.close",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::Borderless, false);
        Ok(())
    }
);

system_command!(
    /// Saves the borderless options.
    SetBorderlessOptions,
    "tools_screen.borderless.options",
    OptionsParams,
    |sys, p| {
        sys.windows.set_options(BorderlessOptions {
            remember_window_title: p.remember_window_title,
            window_title: p.window_title,
            auto_close_window: p.auto_close_window,
            exclude_taskbar_area: p.exclude_taskbar_area,
        });
        Ok(())
    }
);

system_command!(
    /// The tool's Toggle: a refusal is shown in the window, a success closes it when asked to.
    ToggleBorderless,
    "tools_screen.borderless.toggle",
    TitleParams,
    |sys, p| {
        // The reason of a refusal goes to the window's error line
        match sys.windows.toggle_borderless(&p.title) {
            Ok(()) => {
                sys.hub.set_error(None);
                // Close after toggling, when the option is on
                if sys.windows.options().auto_close_window {
                    sys.hub.set_open(SystemTool::Borderless, false);
                }
            }
            Err(reason) => sys.hub.set_error(Some(reason)),
        }
        Ok(())
    }
);

system_command!(
    /// `ActiveWindowBorderless`: flips the border of the foreground window.
    ToggleActiveBorderless,
    "tools_screen.active_borderless.toggle",
    NoParams,
    |sys, _p| {
        sys.windows
            .toggle_active_borderless()
            .map_err(|e| failed("tools-screen-window", e))
    }
);

system_command!(
    /// `ActiveWindowTopMost`: flips always-on-top of the foreground window.
    ToggleActiveTopMost,
    "tools_screen.active_top_most.toggle",
    NoParams,
    |sys, _p| {
        sys.windows
            .toggle_active_top_most()
            .map_err(|e| failed("tools-screen-window", e))
    }
);

system_command!(
    /// `InspectWindow`: opens the tool.
    OpenInspect,
    "tools_screen.inspect.open",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::Inspect, true);
        Ok(())
    }
);

system_command!(
    /// Closes the inspect tool.
    CloseInspect,
    "tools_screen.inspect.close",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::Inspect, false);
        Ok(())
    }
);

system_command!(
    /// Chooses the window to inspect.
    SetInspectTarget,
    "tools_screen.inspect.target",
    TargetParams,
    |sys, p| {
        sys.hub.set_error(None);
        sys.hub.set_target(p.id);
        Ok(())
    }
);

system_command!(
    /// Points at a window or a control on the screen; the target follows when the user clicked one.
    PickInspectTarget,
    "tools_screen.inspect.pick",
    PickParams,
    |sys, p| {
        // Without a pick adapter there is nothing to point with
        let Some(picker) = sys.picker.clone() else {
            return Err(failed("tools-screen-pick", String::new()));
        };
        // One pick at a time
        if sys.hub.picking() {
            return Ok(());
        }
        sys.hub.set_picking(true);
        // The overlay waits for the user, so the pick runs off the command thread
        std::thread::spawn(move || {
            let picked = picker.pick(p.controls);
            // A cancel keeps the old target
            if let Some(id) = picked {
                sys.hub.set_target(Some(id));
            }
            sys.hub.set_picking(false);
        });
        Ok(())
    }
);

system_command!(
    /// The Always on top switch of the inspect tool; a refusal is shown in the window.
    SetInspectTopMost,
    "tools_screen.inspect.top_most",
    TopMostParams,
    |sys, p| {
        // Without a target there is nothing to change
        let Some(id) = sys.hub.target() else {
            return Ok(());
        };
        sys.hub.set_error(sys.windows.set_top_most(&id, p.on).err());
        Ok(())
    }
);

system_command!(
    /// The opacity slider of the inspect tool.
    SetInspectOpacity,
    "tools_screen.inspect.opacity",
    OpacityParams,
    |sys, p| {
        // Without a target there is nothing to change
        let Some(id) = sys.hub.target() else {
            return Ok(());
        };
        sys.hub.set_error(sys.windows.set_opacity(&id, p.percent).err());
        Ok(())
    }
);

system_command!(
    /// Copy all of the inspect tool.
    CopyInspect,
    "tools_screen.inspect.copy",
    TextParams,
    |sys, p| {
        sys.clipboard.copy_text(&p.text);
        Ok(())
    }
);

system_command!(
    /// `ClipboardViewer`: opens the tool.
    OpenClipboardViewer,
    "tools_screen.clipboard_viewer.open",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::Clipboard, true);
        Ok(())
    }
);

system_command!(
    /// Closes the clipboard viewer.
    CloseClipboardViewer,
    "tools_screen.clipboard_viewer.close",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::Clipboard, false);
        Ok(())
    }
);

system_command!(
    /// Empties the clipboard.
    ClearClipboard,
    "tools_screen.clipboard_viewer.clear",
    NoParams,
    |sys, _p| {
        sys.clipboard.clear();
        sys.hub.wake();
        Ok(())
    }
);

system_command!(
    /// `MonitorTest`: opens the tool.
    OpenMonitorTest,
    "tools_screen.monitor_test.open",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::MonitorTest, true);
        Ok(())
    }
);

system_command!(
    /// Closes the monitor test.
    CloseMonitorTest,
    "tools_screen.monitor_test.close",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::MonitorTest, false);
        Ok(())
    }
);

system_command!(
    /// `NetworkMonitor`: opens the tool, which starts checking.
    OpenNetworkMonitor,
    "tools_screen.network_monitor.open",
    NoParams,
    |sys, _p| {
        sys.hub.set_open(SystemTool::Network, true);
        sys.network.start();
        Ok(())
    }
);

system_command!(
    /// Closes the network monitor and stops its checks.
    CloseNetworkMonitor,
    "tools_screen.network_monitor.close",
    NoParams,
    |sys, _p| {
        sys.network.stop();
        sys.hub.set_open(SystemTool::Network, false);
        Ok(())
    }
);

system_command!(
    /// Starts the checks again.
    StartNetworkMonitor,
    "tools_screen.network_monitor.start",
    NoParams,
    |sys, _p| {
        sys.network.start();
        Ok(())
    }
);

system_command!(
    /// Pauses the checks.
    StopNetworkMonitor,
    "tools_screen.network_monitor.stop",
    NoParams,
    |sys, _p| {
        sys.network.stop();
        Ok(())
    }
);

system_command!(
    /// Chooses what is checked.
    SetNetworkTarget,
    "tools_screen.network_monitor.target",
    IdParams,
    |sys, p| {
        sys.network.set_target(&p.id);
        Ok(())
    }
);

system_command!(
    /// Chooses how often it is checked.
    SetNetworkInterval,
    "tools_screen.network_monitor.interval",
    IdParams,
    |sys, p| {
        sys.network.set_interval(&p.id);
        Ok(())
    }
);

system_command!(
    /// Chooses the chart range.
    SetNetworkRange,
    "tools_screen.network_monitor.range",
    IdParams,
    |sys, p| {
        sys.network.set_range(&p.id);
        Ok(())
    }
);

system_command!(
    /// Copy all of the event list.
    CopyNetworkEvents,
    "tools_screen.network_monitor.copy",
    NoParams,
    |sys, _p| {
        // Nothing is copied without events
        if let Some(text) = sys.network.copy_text() {
            sys.clipboard.copy_text(&text);
        }
        Ok(())
    }
);

system_command!(
    /// Empties the event list and the log.
    ClearNetworkEvents,
    "tools_screen.network_monitor.clear",
    NoParams,
    |sys, _p| {
        sys.network.clear_events();
        Ok(())
    }
);

system_command!(
    /// Opens the log file.
    OpenNetworkLog,
    "tools_screen.network_monitor.open_log",
    NoParams,
    |sys, _p| {
        // A monitor without a log has no file to open
        if sys.network.open_log() {
            return Ok(());
        }
        Err(failed("tools-screen-log", String::new()))
    }
);

/// Registers every command and the job handlers of the seven tools.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Borderless window: the tool window, its options and the two active-window toggles
    ins.command::<OpenBorderless>()?;
    ins.command::<CloseBorderless>()?;
    ins.command::<SetBorderlessOptions>()?;
    ins.command::<ToggleBorderless>()?;
    ins.command::<ToggleActiveBorderless>()?;
    ins.command::<ToggleActiveTopMost>()?;
    // Inspect window: open, pick a target, the two window options and the copy action
    ins.command::<OpenInspect>()?;
    ins.command::<CloseInspect>()?;
    ins.command::<SetInspectTarget>()?;
    ins.command::<PickInspectTarget>()?;
    ins.command::<SetInspectTopMost>()?;
    ins.command::<SetInspectOpacity>()?;
    ins.command::<CopyInspect>()?;
    // Clipboard viewer and monitor test: open, close and (viewer only) clear
    ins.command::<OpenClipboardViewer>()?;
    ins.command::<CloseClipboardViewer>()?;
    ins.command::<ClearClipboard>()?;
    ins.command::<OpenMonitorTest>()?;
    ins.command::<CloseMonitorTest>()?;
    // Network monitor: window, start/stop, target, interval, range, event list and log file
    ins.command::<OpenNetworkMonitor>()?;
    ins.command::<CloseNetworkMonitor>()?;
    ins.command::<StartNetworkMonitor>()?;
    ins.command::<StopNetworkMonitor>()?;
    ins.command::<SetNetworkTarget>()?;
    ins.command::<SetNetworkInterval>()?;
    ins.command::<SetNetworkRange>()?;
    ins.command::<CopyNetworkEvents>()?;
    ins.command::<ClearNetworkEvents>()?;
    ins.command::<OpenNetworkLog>()?;
    // Each job opens its tool or runs its action
    for (job, command) in [
        (JobKind::ClipboardViewer, OpenClipboardViewer::ID),
        (JobKind::BorderlessWindow, OpenBorderless::ID),
        (JobKind::ActiveWindowBorderless, ToggleActiveBorderless::ID),
        (JobKind::ActiveWindowTopMost, ToggleActiveTopMost::ID),
        (JobKind::InspectWindow, OpenInspect::ID),
        (JobKind::NetworkMonitor, OpenNetworkMonitor::ID),
        (JobKind::MonitorTest, OpenMonitorTest::ID),
    ] {
        ins.job_handler(JobHandler { job, command })?;
    }
    Ok(())
}
