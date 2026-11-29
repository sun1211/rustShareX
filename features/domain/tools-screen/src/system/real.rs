//! The adapters of the system tools over the platform: the `ping` probe, the event log file, the local time offset and
//! the builder that puts the services together.
//!
//! Original: `NetworkMonitorViewModel` (ping through `System.Net.NetworkInformation.Ping`), `WindowInfo`.
//! Ported from `$TS apps/desktop/src/main/index.ts` (`createNodeMonitorLog`, the ping probe).

use super::SystemTools;
use super::WindowPicker;
use super::clipboard::ClipboardViewerService;
use super::network::{EventLog, NetworkMonitorService, Probe, ProbeResult};
use super::windows::{OptionsStore, WindowToolsService};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;
use sx_platform::bundle::Platform;
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_platform::time::{Clock, SystemClock};
use sx_tools_data::network_monitor::{MONITOR_TARGETS, PingPlatform, parse_ping_latency, ping_args};

/// How `ping` spells its options on this OS.
fn ping_platform() -> PingPlatform {
    // The build target decides the dialect
    if cfg!(target_os = "windows") {
        PingPlatform::Windows
    } else if cfg!(target_os = "macos") {
        PingPlatform::Macos
    } else {
        PingPlatform::Linux
    }
}

/// Pings one host once; the round trip in milliseconds when it answered.
fn ping_once(runner: &dyn ProcessRunner, host: &str, timeout_ms: u64) -> Option<f64> {
    let request = SpawnRequest {
        program: "ping".to_owned(),
        args: ping_args(ping_platform(), host, timeout_ms),
        ..SpawnRequest::default()
    };
    // A missing `ping` is a failed check
    let mut process = runner.spawn(request).ok()?;
    let output = process.wait().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    // Only a clean exit with a time in its output is an answer
    if output.code != Some(0) {
        return None;
    }
    parse_ping_latency(&text)
}

/// The probe over the system `ping`: every endpoint of the target at once, the fastest answer counts.
pub struct PingProbe {
    runner: Arc<dyn ProcessRunner>,
}

impl PingProbe {
    /// A probe over `runner`.
    pub fn new(runner: Arc<dyn ProcessRunner>) -> Self {
        Self { runner }
    }
}

impl Probe for PingProbe {
    fn check(&self, target_id: &str, timeout_ms: u64) -> ProbeResult {
        let target = MONITOR_TARGETS
            .iter()
            .find(|t| t.id == target_id)
            .unwrap_or(&MONITOR_TARGETS[0]);
        let (tx, rx) = mpsc::channel();
        // One thread per endpoint so a slow one does not hold the fast ones back
        for endpoint in target.endpoints {
            let (tx, runner, host) = (tx.clone(), Arc::clone(&self.runner), endpoint.host);
            std::thread::spawn(move || {
                // The receiver may have left already; that is fine
                let _ = tx.send(ping_once(runner.as_ref(), host, timeout_ms));
            });
        }
        drop(tx);
        // Each answer may take the probe timeout plus a grace period for the thread to report
        let wait = Duration::from_millis(timeout_ms + 1500);
        // The first answer wins; the check fails when every endpoint failed or the wait ran out
        for _ in target.endpoints {
            // A closed channel or a timeout ends the wait
            let Ok(answer) = rx.recv_timeout(wait) else {
                break;
            };
            // A failed endpoint leaves the others a chance
            if let Some(ms) = answer {
                return ProbeResult {
                    ok: true,
                    latency_ms: Some(ms),
                };
            }
        }
        ProbeResult {
            ok: false,
            latency_ms: None,
        }
    }
}

/// The event log file `Logs/NetworkMonitor.log`.
pub struct FileEventLog {
    fs: Arc<dyn FileSystem>,
    launcher: Arc<dyn Launcher>,
    path: PathBuf,
}

impl FileEventLog {
    /// A log at `path`.
    pub fn new(fs: Arc<dyn FileSystem>, launcher: Arc<dyn Launcher>, path: PathBuf) -> Self {
        Self { fs, launcher, path }
    }
}

impl EventLog for FileEventLog {
    fn append(&self, line: &str) {
        // The folder may not exist yet; a refused write loses only the log line
        if let Some(dir) = self.path.parent() {
            let _ = self.fs.create_dir_all(dir);
        }
        let _ = self.fs.append(&self.path, format!("{line}\n").as_bytes());
    }

    fn clear(&self) -> bool {
        self.ensure_dir();
        self.fs.write_atomic(&self.path, b"", false).is_ok()
    }

    fn ensure(&self) -> bool {
        self.ensure_dir();
        // An existing file stays as it is
        self.fs.write_if_absent(&self.path, b"").is_ok()
    }

    fn open(&self) {
        // The default program may be missing; the window has nothing to say about it
        let _ = self.launcher.open_path(&self.path);
    }
}

impl FileEventLog {
    /// Creates the folder of the file.
    fn ensure_dir(&self) {
        // A file without a folder cannot be written; the write then reports it
        if let Some(dir) = self.path.parent() {
            let _ = self.fs.create_dir_all(dir);
        }
    }
}

/// The local offset from UTC in minutes, read through `date +%z`; 0 where `date` is missing.
pub fn local_offset_minutes(runner: &dyn ProcessRunner) -> i64 {
    let request = SpawnRequest {
        program: "date".to_owned(),
        args: vec!["+%z".to_owned()],
        ..SpawnRequest::default()
    };
    let text = runner
        .spawn(request)
        .ok()
        .and_then(|mut p| p.wait().ok())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    // "+0700" or "-0330": sign, hours, minutes
    let (sign, digits) = match text.split_at_checked(1) {
        Some(("+", rest)) => (1, rest),
        Some(("-", rest)) => (-1, rest),
        // No sign (empty output, `date` missing): the offset is unknown, so UTC
        _ => return 0,
    };
    // Anything else than four digits is not an offset
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    let hours: i64 = digits[..2].parse().unwrap_or(0);
    let minutes: i64 = digits[2..].parse().unwrap_or(0);
    sign * (hours * 60 + minutes)
}

/// The system tools over the real platform; the borderless options live in `options`, the log in `logs_dir`.
pub fn platform_system(
    platform: &Platform,
    options: Arc<dyn OptionsStore>,
    picker: Option<Arc<dyn WindowPicker>>,
    logs_dir: PathBuf,
) -> SystemTools {
    let windows = WindowToolsService::new(
        Arc::clone(&platform.windows),
        Arc::clone(&platform.window_controller),
        options,
    );
    let clipboard = ClipboardViewerService::new(Arc::clone(&platform.clipboard));
    let clock = SystemClock;
    let now: Arc<dyn Fn() -> i64 + Send + Sync> =
        Arc::new(move || i64::try_from(clock.now_ms()).unwrap_or(i64::MAX));
    let offset = local_offset_minutes(platform.process.as_ref());
    let log = FileEventLog::new(
        Arc::clone(&platform.fs),
        Arc::clone(&platform.launcher),
        logs_dir.join("NetworkMonitor.log"),
    );
    let network = NetworkMonitorService::new(
        Arc::new(PingProbe::new(Arc::clone(&platform.process))),
        now,
        offset,
    )
    .with_log(Arc::new(log));
    let tools = SystemTools::new(windows, clipboard, network);
    // The pick is optional: the desktop supplies the capture overlay
    match picker {
        Some(p) => tools.with_picker(p),
        None => tools,
    }
}
