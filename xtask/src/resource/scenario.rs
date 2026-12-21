//! The scenarios: how each launches the app, which state it seeds, when it samples and which gate ids it fills.
//!
//! Original: none. Spec: plan v6 card P1 (scenario list) and recipes RR-2 … RR-7, RR-10 (§13.4). The app is started by
//! argv in a fresh personal folder, sampled only through the OS tools of `sample.rs`, and stopped by its own pid.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;

use super::hotkey::{
    CAPTURE_KEY, ESCAPE_KEY, HotkeyOptions, Press, REGION_KEY, SOAK_CYCLES, split_marks, t3e_metric_name,
};
use super::report::{Metrics, Outcome, Run, append_run};
use super::sample::{Footprint, ProcessSample, Sampler, wakeups_in_window};
use super::size as size_report;

/// Every scenario of the card, in the order of the plan's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scenario {
    /// Spawn → `tray_ready` mark, CPU to +5 s.
    StartSilent,
    /// Spawn → `main_window_first_frame` mark.
    StartWindow,
    /// The gate state: `-silent` as a user launches it, tray seed, footprint at fixed times, then a CPU / wake-up window.
    IdleReal,
    /// The same without the seed: the start screen opens.
    IdleFirstRun,
    /// The diagnostic of plan §2: `-multi -NSAppSleepDisabled YES`.
    IdleTray,
    /// The two flags varied independently.
    IdleMatrix,
    /// Main window open, nothing running.
    IdleWindow,
    /// A second launch without arguments wakes the first.
    WakeMain,
    /// e2e build: a capture request until the overlay is drawn.
    WakeCapture,
    /// e2e build: 35 captures and 5 editor open/close cycles, footprint before and after.
    Soak35,
    /// Real hotkey presses (Ctrl+Option+1) on the release build, one run per press (card P7-04).
    HotkeyReal,
    /// The release soak with real key presses and real wake/close cycles (card P7-05, RR-12).
    SoakReal,
    /// The peak footprint around one real capture (card P7-05, RR-13).
    PeakReal,
    /// The binary on disk.
    Size,
}

impl Scenario {
    /// All scenarios, in the order `--help` lists them.
    pub(crate) const ALL: [Scenario; 14] = [
        Scenario::StartSilent,
        Scenario::StartWindow,
        Scenario::IdleReal,
        Scenario::IdleFirstRun,
        Scenario::IdleTray,
        Scenario::IdleMatrix,
        Scenario::IdleWindow,
        Scenario::WakeMain,
        Scenario::WakeCapture,
        Scenario::Soak35,
        Scenario::HotkeyReal,
        Scenario::SoakReal,
        Scenario::PeakReal,
        Scenario::Size,
    ];

    /// The name used on the command line and in the file name of the results.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Scenario::StartSilent => "start-silent",
            Scenario::StartWindow => "start-window",
            Scenario::IdleReal => "idle-real",
            Scenario::IdleFirstRun => "idle-first-run",
            Scenario::IdleTray => "idle-tray",
            Scenario::IdleMatrix => "idle-matrix",
            Scenario::IdleWindow => "idle-window",
            Scenario::WakeMain => "wake-main",
            Scenario::WakeCapture => "wake-capture",
            Scenario::Soak35 => "soak-35",
            Scenario::HotkeyReal => "hotkey-real",
            Scenario::SoakReal => "soak-real",
            Scenario::PeakReal => "peak-real",
            Scenario::Size => "size",
        }
    }

    /// The scenario called `name`, if there is one.
    pub(crate) fn parse(name: &str) -> Option<Scenario> {
        Scenario::ALL.iter().copied().find(|s| s.name() == name)
    }

    /// Whether the scenario starts the app (every one except `size`).
    pub(crate) fn launches_app(self) -> bool {
        self != Scenario::Size
    }

    /// Whether the scenario needs the e2e build and its control channel.
    pub(crate) fn needs_e2e(self) -> bool {
        matches!(self, Scenario::WakeCapture | Scenario::Soak35)
    }

    /// Runs when `--runs` is not given: 3 for state scenarios, 10 for latency scenarios (plan §1.2: medians of 3, 10 for
    /// latency), 1 for the size.
    pub(crate) fn default_runs(self) -> usize {
        match self {
            Scenario::StartSilent
            | Scenario::StartWindow
            | Scenario::WakeMain
            | Scenario::WakeCapture
            | Scenario::HotkeyReal => 10,
            Scenario::IdleReal
            | Scenario::IdleFirstRun
            | Scenario::IdleTray
            | Scenario::IdleMatrix
            | Scenario::IdleWindow
            | Scenario::SoakReal
            | Scenario::PeakReal
            | Scenario::Soak35 => 3,
            Scenario::Size => 1,
        }
    }
}

/// `-silent` plus the two flags that separate the allocator, the accept loop and App Nap (plan C-5).
fn silent_args(multi: bool, app_nap_off: bool) -> Vec<String> {
    let mut args = vec!["-silent".to_owned()];
    // `-multi` skips the single-instance accept loop
    if multi {
        args.push("-multi".to_owned());
    }
    // `-NSAppSleepDisabled YES` is the macOS default-domain override that turns App Nap off
    if app_nap_off {
        args.extend(["-NSAppSleepDisabled".to_owned(), "YES".to_owned()]);
    }
    args
}

/// The four argument sets of `idle-matrix`: `-multi` on and off × App Nap off and on, each exactly once.
pub(crate) fn idle_matrix_args() -> Vec<Vec<String>> {
    let mut sets = Vec::new();
    // Both flags are varied independently, so every pair appears once
    for multi in [false, true] {
        for app_nap_off in [false, true] {
            sets.push(silent_args(multi, app_nap_off));
        }
    }
    sets
}

/// The arguments the app is launched with in `scenario` (RR-2).
pub(crate) fn launch_args(scenario: Scenario) -> Vec<String> {
    match scenario {
        // A user's launch: the single-instance loop runs and App Nap is on
        Scenario::StartSilent
        | Scenario::IdleReal
        | Scenario::IdleFirstRun
        | Scenario::IdleMatrix
        | Scenario::WakeMain
        | Scenario::WakeCapture
        | Scenario::HotkeyReal
        | Scenario::SoakReal
        | Scenario::PeakReal
        | Scenario::Soak35 => silent_args(false, false),
        // The mode plan §2 measured
        Scenario::IdleTray => silent_args(true, true),
        // A start that opens the main window
        Scenario::StartWindow | Scenario::IdleWindow | Scenario::Size => Vec::new(),
    }
}

/// The tray state of recipe RR-2: no start screen, and an after-capture job that only saves (a capture must not overwrite
/// the clipboard of the person running the measurement).
const TRAY_SEED: &str = r#"{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}"#;

/// The settings file the seed writes.
const SEED_FILE: &str = "ApplicationConfig.json";

/// Puts the state of `scenario` into the empty personal `folder` before the launch: the tray seed, except in
/// `idle-first-run`, which must open the start screen (C-11).
pub(crate) fn seed_personal_folder(folder: &Path, scenario: Scenario) -> std::io::Result<()> {
    // The first-run state is a folder with nothing in it, and `size` starts no app at all
    if scenario == Scenario::IdleFirstRun || !scenario.launches_app() {
        return Ok(());
    }
    std::fs::write(folder.join(SEED_FILE), TRAY_SEED)
}

/// One mebibyte in bytes, the unit of `footprint`.
const MIB: f64 = 1024.0 * 1024.0;

/// Bytes as MiB.
fn mib(bytes: u64) -> f64 {
    bytes as f64 / MIB
}

/// The moments of the idle scenarios at which `footprint` and `ps` are read, in seconds after the launch (RR-3).
const IDLE_OFFSETS: [u64; 5] = [5, 15, 30, 60, 90];

/// Length of the CPU and wake-up window of the idle scenarios: 5 minutes (gate T2a).
const DEFAULT_WINDOW_SECS: u64 = 300;

/// `idle-matrix` reads one footprint at +100 s and a 60 s window (plan P1).
const MATRIX_OFFSET: u64 = 100;
/// The window of `idle-matrix`.
const MATRIX_WINDOW_SECS: u64 = 60;

/// How long a latency run waits for its perf mark; a build without marks costs this much per run.
const MARK_WAIT: Duration = Duration::from_secs(5);

/// What every scenario function needs.
pub(crate) struct Ctx<'a> {
    /// The app binary: the release build, or the e2e build for the e2e scenarios.
    pub bin: PathBuf,
    /// The OS tools.
    pub sampler: &'a dyn Sampler,
    /// How many runs to make.
    pub runs: usize,
    /// Overrides the window length of the idle scenarios (for a short try; the gate runs use the default).
    pub window_secs: Option<u64>,
    /// A `.app` bundle to measure for T4c, when there is one.
    pub app_bundle: Option<PathBuf>,
    /// `size` only: also print the code size per crate (the binary must have its symbols, `strip = none`).
    pub by_crate: bool,
    /// `soak-35` only: which steps the session makes (row N-26).
    pub phase: SoakPhase,
    /// `soak-35` only: where the raw `footprint` and `vmmap` text of each sample point goes; none keeps the numbers only.
    pub samples_dir: Option<PathBuf>,
    /// The `.jsonl` file every finished run is appended to at once (row N-33); none keeps the runs in memory only.
    pub runs_file: Option<PathBuf>,
    /// `hotkey-real` only: the state to press in and the waits.
    pub hotkey: HotkeyOptions,
}

impl Ctx<'_> {
    /// A run has ended: it is written to the file of finished runs before anything else can go wrong, then added to the outcome.
    pub(crate) fn finish(&self, outcome: &mut Outcome, run: Run) -> Result<(), String> {
        // The file first: a later run that fails must not take this one with it
        if let Some(file) = &self.runs_file {
            append_run(file, &run)?;
        }
        outcome.runs.push(run);
        Ok(())
    }
}

/// A fresh personal and documents folder under the OS temp folder, removed again when dropped.
pub(crate) struct Workspace {
    /// The folder that holds everything of this run; dropping the workspace removes it.
    pub(crate) root: PathBuf,
}

impl Workspace {
    /// Creates `<temp>/sx-resource-<pid>-<n>/{p,d,h}`.
    pub(crate) fn new() -> Result<Workspace, String> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("sx-resource-{}-{n}", std::process::id()));
        // A folder left by an earlier run of the same pid would seed the wrong state
        let _ = std::fs::remove_dir_all(&root);
        // The folders the app is given must exist before the launch; `h` is its empty HOME (owner decision D25)
        for sub in ["p", "d", "h"] {
            std::fs::create_dir_all(root.join(sub)).map_err(|e| format!("{}: {e}", root.display()))?;
        }
        Ok(Workspace { root })
    }

    /// The personal folder (`SHAREX_PERSONAL_FOLDER`).
    pub(crate) fn personal(&self) -> PathBuf {
        self.root.join("p")
    }

    /// The perf mark file (`SHAREX_PERF_FILE`).
    fn perf_file(&self) -> PathBuf {
        self.root.join("perf.txt")
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        // Only the folder this run created
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A running app started by this harness.
struct App {
    child: Child,
    started: Instant,
    ws: Workspace,
}

/// The variables a timed launch gets (RR-2): the seeded personal and documents folders and the perf marks, plus an empty
/// `HOME` of its own (owner decision D25): with the real one a new release binary stops on a Keychain dialog before the
/// tray is up, and the wait lands in the latency being measured.
pub(crate) fn launch_env(ws: &Workspace) -> Vec<(&'static str, std::ffi::OsString)> {
    vec![
        ("HOME", ws.root.join("h").into_os_string()),
        ("SHAREX_PERSONAL_FOLDER", ws.personal().into_os_string()),
        ("SHAREX_DOCUMENTS_FOLDER", ws.root.join("d").into_os_string()),
        ("SHAREX_PERF", "1".into()),
        ("SHAREX_PERF_FILE", ws.perf_file().into_os_string()),
    ]
}

/// Starts `bin args…` in the environment of RR-2; `started` is taken just before the spawn.
fn spawn(bin: &Path, args: &[String], ws: &Workspace) -> Result<(Child, Instant), String> {
    let log = std::fs::File::create(ws.root.join("app.log")).map_err(|e| e.to_string())?;
    let started = Instant::now();
    let child = Command::new(bin)
        .args(args)
        .envs(launch_env(ws))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", bin.display()))?;
    Ok((child, started))
}

impl App {
    /// Seeds `scenario`'s state into a fresh workspace and starts the app with `args`.
    fn launch(bin: &Path, args: &[String], scenario: Scenario) -> Result<App, String> {
        let ws = Workspace::new()?;
        seed_personal_folder(&ws.personal(), scenario).map_err(|e| format!("seed: {e}"))?;
        let (child, started) = spawn(bin, args, &ws)?;
        Ok(App { child, started, ws })
    }

    /// The process id of the app.
    fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Sleeps `secs` seconds from now.
    fn wait_for(&self, secs: u64) {
        std::thread::sleep(Duration::from_secs(secs));
    }

    /// Sleeps until `secs` seconds after the launch (a moment already past returns at once).
    fn wait_until(&self, secs: u64) {
        let due = self.started + Duration::from_secs(secs);
        // The deadline may be behind us when the previous sample took long
        if let Some(left) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(left);
        }
    }

    /// Fails when the app has exited: a sample of a dead process says nothing.
    fn require_alive(&mut self, when: &str) -> Result<(), String> {
        match self.child.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(status)) => Err(format!("the app exited ({status}) before {when}")),
            Err(e) => Err(format!("cannot ask the app's state: {e}")),
        }
    }

    /// Waits for a line naming `mark` in the perf file; the time since `from`, or `None` when it did not come.
    fn wait_mark(&self, mark: &str, from: Instant, within: Duration) -> Option<Duration> {
        let file = self.ws.perf_file();
        // Poll every 2 ms, which is finer than the gates (150 ms and up)
        loop {
            // A file that is not there yet has no marks
            if std::fs::read_to_string(&file).is_ok_and(|text| text.lines().any(|l| l.contains(mark))) {
                return Some(from.elapsed());
            }
            // The build does not write the mark, or too late
            if from.elapsed() > within {
                return None;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The text of the perf file now (empty while it is not there).
    fn perf_text(&self) -> String {
        std::fs::read_to_string(self.ws.perf_file()).unwrap_or_default()
    }

    /// Waits for a line naming `mark` among the lines after the first `after`; whether it came within `within`.
    fn wait_mark_after(&self, after: usize, mark: &str, within: Duration) -> bool {
        let from = Instant::now();
        // Poll every 2 ms, which is finer than the gates
        loop {
            // The mark came after the press
            if self.perf_text().lines().skip(after).any(|l| l.contains(mark)) {
                return true;
            }
            // The build does not write it, or too late
            if from.elapsed() > within {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Stops the app: SIGTERM by its pid (RR-10), five seconds to leave, then a kill. Only the child this harness spawned.
    fn stop(&mut self) {
        // Already gone
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            return;
        }
        let _ = Command::new("kill").arg(self.pid().to_string()).status();
        let deadline = Instant::now() + Duration::from_secs(5);
        // Give it five seconds to leave on its own
        while Instant::now() < deadline {
            // The app left within the five seconds
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // A run that fails half way must not leave the app running
        self.stop();
    }
}

/// Records the sample taken `at` seconds after the launch under the names the report uses, and prints it.
pub(crate) fn record(
    metrics: &mut Metrics,
    tag: &str,
    at: &str,
    footprint: &Footprint,
    process: &ProcessSample,
) {
    // Everything one sample tells, stored under the names the report and the gates use
    let large = footprint.categories.get("Malloc Large").copied().unwrap_or(0);
    let mut put = |name: String, value: f64| {
        metrics.insert(name, Some(value));
    };
    put(format!("footprint_{at}_mb"), mib(footprint.total_bytes));
    put(format!("malloc_large_{at}_mb"), mib(large));
    put(format!("rss_{at}_mb"), process.rss_kb as f64 / 1024.0);
    put(format!("cpu_{at}_ms"), process.cpu_ms as f64);
    put(format!("threads_{at}"), f64::from(process.threads));
    put(format!("fds_{at}"), f64::from(process.fds));
    println!(
        "[{tag}] +{at}: footprint {:.1} MB, Malloc Large {:.1} MB, rss {:.1} MB, cpu {} ms, threads {}, fds {}",
        mib(footprint.total_bytes),
        mib(large),
        process.rss_kb as f64 / 1024.0,
        process.cpu_ms,
        process.threads,
        process.fds
    );
}

/// Stores the exact footprint of the sample taken `at` (`30s`, `end`) next to the whole-MB value `record` wrote (plan v7 D-01:
/// T1a is judged on these bytes, so that rounding never decides it).
pub(crate) fn record_bytes(metrics: &mut Metrics, at: &str, bytes: u64) {
    // A byte count below 2^53 is exact as an f64 (a footprint is a few tens of millions)
    metrics.insert(format!("footprint_{at}_bytes"), Some(bytes as f64));
}

/// The largest of the metrics named `names` that were measured.
fn max_of(metrics: &Metrics, names: &[String]) -> Option<f64> {
    names
        .iter()
        .filter_map(|name| metrics.get(name).copied().flatten())
        .max_by(f64::total_cmp)
}

/// Reads the footprint of `pid` in bytes (plan v7 D-01) and stores it as the sample `at`; `from_physfoot` turns false when the
/// reading came from the fallback instead of `physfoot`.
fn record_exact(
    ctx: &Ctx,
    pid: u32,
    metrics: &mut Metrics,
    at: &str,
    from_physfoot: &mut bool,
) -> Result<(), String> {
    let (bytes, method) = ctx.sampler.physical_footprint_bytes(pid)?;
    record_bytes(metrics, at, bytes);
    // Only `physfoot` is the method of the plan; the fallback is exact too but is said out loud
    *from_physfoot &= method == "physfoot";
    Ok(())
}

/// One run of an idle scenario: footprint and process facts at each of `offsets`, then one CPU / wake-up window of
/// `window` seconds, then a last footprint.
pub(crate) fn idle_run(
    ctx: &Ctx,
    scenario: Scenario,
    label: &str,
    args: &[String],
    offsets: &[u64],
    window: u64,
) -> Result<Run, String> {
    let mut app = App::launch(&ctx.bin, args, scenario)?;
    let pid = app.pid();
    let tag = format!("{} {label}", scenario.name());
    println!("[{tag}] pid {pid}, arguments {args:?}");
    let mut metrics = Metrics::new();
    let mut from_physfoot = true;
    // 1. The footprint samples at the fixed moments; no sample is taken inside the window that follows
    for &at in offsets {
        app.wait_until(at);
        app.require_alive(&format!("+{at} s"))?;
        let (footprint, process) = (ctx.sampler.footprint(pid)?, ctx.sampler.process(pid)?);
        record(&mut metrics, &tag, &format!("{at}s"), &footprint, &process);
        record_exact(ctx, pid, &mut metrics, &format!("{at}s"), &mut from_physfoot)?;
    }
    // 2. The CPU window: `ps` CPU time before and after (10 ms steps) and the wake-ups `top` counts in between
    app.require_alive("the CPU window")?;
    let cpu_before = ctx.sampler.cpu_ms(pid)?;
    let window_start = Instant::now();
    // `top` can print no row for the app (row N-33). It is asked once more while the app is still there; a second failure is a
    // failed sample (recorded, and the readings that only `top` gives are left unmeasured) and the run goes on
    let top = match ctx.sampler.top_window(pid, window) {
        Ok(samples) => Ok(samples),
        Err(first) => {
            // An app that is gone has nothing to retry: this fails the run as it always did, and the finished runs are in the file
            app.require_alive("the second try of top")?;
            println!("[{tag}] top failed ({first}); asking once more");
            ctx.sampler.top_window(pid, window)
        }
    };
    // `top -l 2` also spends about a second on its first sample, so the window is what the clock says it was
    let window_s = window_start.elapsed().as_secs_f64();
    let cpu_after = ctx.sampler.cpu_ms(pid)?;
    let cpu_ms = cpu_after.saturating_sub(cpu_before) as f64;
    let mut put = |name: &str, value: f64| {
        metrics.insert(name.to_owned(), Some(value));
    };
    put("window_s", window_s);
    put("cpu_window_ms", cpu_ms);
    put("cpu_window_pct", cpu_ms / (window_s * 1000.0) * 100.0);
    // 0 when `top` answered (first or second try), 1 when it did not
    put("failed_sample", if top.is_ok() { 0.0 } else { 1.0 });
    // The second sample is the end of the window; the wake-ups are how far the counter grew from the first
    match top.and_then(|samples| {
        let last = samples.last().cloned().ok_or("top printed no sample")?;
        let wakeups = wakeups_in_window(&samples)?;
        Ok((last, wakeups))
    }) {
        Ok((top, wakeups)) => {
            let wakeups_per_s = wakeups as f64 / window as f64;
            put("top_cpu_pct", top.cpu_percent);
            put("wakeups_window", wakeups as f64);
            put("wakeups_per_s", wakeups_per_s);
            put("wakeups_total", top.idle_wakeups as f64);
            put("power", top.power);
            put("top_threads", f64::from(top.threads));
            println!(
                "[{tag}] window {window_s:.1} s: cpu {cpu_ms} ms ({:.4} %), top cpu {} %, wake-ups {wakeups} in {window} s ({wakeups_per_s:.2}/s, {} since the start), power {}",
                cpu_ms / (window_s * 1000.0) * 100.0,
                top.cpu_percent,
                top.idle_wakeups,
                top.power
            );
        }
        // Not measured is not zero: the metrics stay out of the run, and so out of T2b
        Err(why) => println!(
            "[{tag}] window {window_s:.1} s: cpu {cpu_ms} ms ({:.4} %); top failed twice ({why}): failed sample, the run goes on",
            cpu_ms / (window_s * 1000.0) * 100.0
        ),
    }
    // 3. The last footprint, taken after the window (+5 minutes for the gate run)
    app.require_alive("the last sample")?;
    let (footprint, process) = (ctx.sampler.footprint(pid)?, ctx.sampler.process(pid)?);
    record(&mut metrics, &tag, "end", &footprint, &process);
    record_exact(ctx, pid, &mut metrics, "end", &mut from_physfoot)?;
    // 1 when every exact reading of the run came from `physfoot`, 0 when one came from the fallback (the notes say which)
    metrics.insert(
        "footprint_bytes_from_physfoot".to_owned(),
        // A flag the report reads as a number
        Some(if from_physfoot { 1.0 } else { 0.0 }),
    );
    app.stop();
    // 4. The gate ids this scenario owns
    gate_metrics(scenario, offsets, &mut metrics);
    Ok(Run {
        label: stored_label(scenario, label),
        metrics,
    })
}

/// The label a run is stored under. Only `idle-matrix` has variants: the report makes one group per distinct label and leaves
/// the overall median empty then, so the runs of a plain scenario (`run 1`, `run 2`, …, named for the console line) all carry
/// the empty label and stay one group, and `--check` reads their median.
pub(crate) fn stored_label(scenario: Scenario, label: &str) -> String {
    // The matrix names each argument set; every other scenario has one set
    if scenario == Scenario::IdleMatrix {
        label.to_owned()
    } else {
        String::new()
    }
}

/// Adds the gate ids (`T1a` …) of the scenarios that are gate runs; the diagnostic scenarios keep their raw names only.
pub(crate) fn gate_metrics(scenario: Scenario, offsets: &[u64], metrics: &mut Metrics) {
    // The sample moments at +30 s or later, plus the last sample: the state after the allocator settled
    let settled: Vec<String> = offsets
        .iter()
        .filter(|at| **at >= 30)
        .map(|at| format!("{at}s"))
        .chain(["end".to_owned()])
        .collect();
    // A footprint in MiB: the exact bytes when the run has them (plan v7 D-01), else the whole MB `footprint` printed. A byte
    // count over 2^20 is exact in an f64, so a limit of 40 MiB is crossed by 41,943,041 B and not by 41,943,040 B
    let footprint_mib = |metrics: &Metrics, at: &str| -> Option<f64> {
        metrics
            .get(&format!("footprint_{at}_bytes"))
            .copied()
            .flatten()
            .map(|bytes| bytes / MIB)
            .or_else(|| metrics.get(&format!("footprint_{at}_mb")).copied().flatten())
    };
    let settled_threads: Vec<String> = offsets
        .iter()
        .filter(|at| **at >= 30)
        .map(|at| format!("threads_{at}s"))
        .chain(["threads_end".to_owned()])
        .collect();
    // Only the gate scenarios own gate ids; every other scenario keeps its raw readings
    match scenario {
        // S0: the gate scenario
        Scenario::IdleReal => {
            // D16: the highest sample of the settled part of the window
            let t1a = settled
                .iter()
                .filter_map(|at| footprint_mib(metrics, at))
                .max_by(f64::total_cmp);
            let t2d = max_of(metrics, &settled_threads);
            let pick = |name: &str| metrics.get(name).copied().flatten();
            let (t1b, t2a, t2b) = (
                footprint_mib(metrics, "5s"),
                pick("cpu_window_pct"),
                pick("wakeups_per_s"),
            );
            metrics.insert("T1a".to_owned(), t1a);
            metrics.insert("T1b".to_owned(), t1b);
            metrics.insert("T2a".to_owned(), t2a);
            metrics.insert("T2b".to_owned(), t2b);
            metrics.insert("T2d".to_owned(), t2d);
        }
        // S1: the window state, 90 s after the start
        Scenario::IdleWindow => {
            let t1d = footprint_mib(metrics, "90s");
            metrics.insert("T1d".to_owned(), t1d);
        }
        // The other scenarios own no gate id of this shape
        Scenario::StartSilent
        | Scenario::StartWindow
        | Scenario::IdleFirstRun
        | Scenario::IdleTray
        | Scenario::IdleMatrix
        | Scenario::WakeMain
        | Scenario::WakeCapture
        | Scenario::Soak35
        | Scenario::HotkeyReal
        | Scenario::SoakReal
        | Scenario::PeakReal
        | Scenario::Size => {}
    }
}

/// The note that says which tool read the exact footprints: `physfoot` is the method of plan v7 §12.1; the fallback
/// (`footprint -f bytes`) prints the same number but is a different tool, so a run that used it says so.
fn footprint_method_note(outcome: &Outcome) -> Option<String> {
    let total = outcome.runs.len();
    // Runs whose exact readings did not all come from `physfoot`
    let fallback = outcome
        .runs
        .iter()
        .filter(|run| {
            run.metrics
                .get("footprint_bytes_from_physfoot")
                .copied()
                .flatten()
                == Some(0.0)
        })
        .count();
    // No run, no note; no fallback, the plain statement
    match (total, fallback) {
        (0, _) => None,
        (_, 0) => Some("the footprints in bytes were read by `physfoot` (proc_pid_rusage)".to_owned()),
        _ => Some(format!(
            "the footprints in bytes of {fallback} of {total} run(s) were read by `footprint -f bytes` because `physfoot` was not found (set RR_TOOLS) or refused the pid; it prints the same number"
        )),
    }
}

/// `idle-real`, `idle-first-run`, `idle-tray`, `idle-window`: the same schedule with different arguments and seed.
fn idle(ctx: &Ctx, scenario: Scenario) -> Result<Outcome, String> {
    let window = ctx.window_secs.unwrap_or(DEFAULT_WINDOW_SECS);
    let mut outcome = Outcome::default();
    // The runs are independent launches, one after the other
    for n in 1..=ctx.runs {
        let run = idle_run(
            ctx,
            scenario,
            &format!("run {n}"),
            &launch_args(scenario),
            &IDLE_OFFSETS,
            window,
        )?;
        // Written to the file of finished runs before the next run starts
        ctx.finish(&mut outcome, run)?;
    }
    outcome.notes.extend(footprint_method_note(&outcome));
    // Say it when the window is not the 5 minutes of the gate
    if window != DEFAULT_WINDOW_SECS {
        outcome.notes.push(format!(
            "the CPU window was {window} s, not the 5 minutes of gate T2a"
        ));
    }
    Ok(outcome)
}

/// `idle-matrix`: each of the four argument sets `runs` times, a footprint at +100 s and a 60 s window.
fn matrix(ctx: &Ctx) -> Result<Outcome, String> {
    let window = ctx.window_secs.unwrap_or(MATRIX_WINDOW_SECS);
    let mut outcome = Outcome::default();
    // Every argument set, each repeated; the label names the set so the report can group the runs
    for args in idle_matrix_args() {
        let label = args.join(" ");
        // Each repetition is an independent launch
        for n in 1..=ctx.runs {
            let run_label = label.clone();
            println!("[idle-matrix] set `{label}`, run {n} of {}", ctx.runs);
            let run = idle_run(
                ctx,
                Scenario::IdleMatrix,
                &run_label,
                &args,
                &[MATRIX_OFFSET],
                window,
            )?;
            ctx.finish(&mut outcome, run)?;
        }
    }
    outcome.notes.extend(footprint_method_note(&outcome));
    Ok(outcome)
}

/// `start-silent` and `start-window`: spawn → the first appearance of a perf mark, and the CPU time to +5 s.
fn start(ctx: &Ctx, scenario: Scenario) -> Result<Outcome, String> {
    // The mark that ends the latency: the tray for a silent start, the first frame for a windowed one
    let mark = if scenario == Scenario::StartSilent {
        "tray_ready"
    } else {
        "main_window_first_frame"
    };
    let args = launch_args(scenario);
    let mut outcome = Outcome::default();
    // The first launch of a new binary is slow (the OS checks it): one start whose numbers are thrown away
    {
        let mut warm = App::launch(&ctx.bin, &args, scenario)?;
        warm.wait_until(3);
        warm.stop();
    }
    outcome
        .notes
        .push("one start before the runs was discarded: the first launch of a new binary is slow".to_owned());
    let mut missing = 0;
    // The measured runs
    for n in 1..=ctx.runs {
        let mut app = App::launch(&ctx.bin, &args, scenario)?;
        let seen = app.wait_mark(mark, app.started, MARK_WAIT);
        app.wait_until(5);
        app.require_alive("+5 s")?;
        let cpu = ctx.sampler.cpu_ms(app.pid())?;
        let mut metrics = Metrics::new();
        metrics.insert("mark_ms".to_owned(), seen.map(|d| d.as_secs_f64() * 1000.0));
        metrics.insert("cpu_5s_ms".to_owned(), Some(cpu as f64));
        // Gate ids: T3a (tray ready) and T3f (start CPU, seconds) or T3b (first frame of the main window)
        if scenario == Scenario::StartSilent {
            metrics.insert("T3a".to_owned(), seen.map(|d| d.as_secs_f64() * 1000.0));
            metrics.insert("T3f".to_owned(), Some(cpu as f64 / 1000.0));
        } else {
            metrics.insert("T3b".to_owned(), seen.map(|d| d.as_secs_f64() * 1000.0));
        }
        println!(
            "[{}] run {n}: mark `{mark}` {}, cpu to +5 s {cpu} ms",
            scenario.name(),
            seen.map_or("not written".to_owned(), |d| format!(
                "after {:.0} ms",
                d.as_secs_f64() * 1000.0
            ))
        );
        // A missing mark is counted so the notes can say how many runs lack it
        if seen.is_none() {
            missing += 1;
        }
        app.stop();
        ctx.finish(
            &mut outcome,
            Run {
                label: String::new(),
                metrics,
            },
        )?;
    }
    // A build without the mark leaves the latency unmeasured, which the reader must not take for zero
    if missing > 0 {
        outcome.notes.push(format!(
            "the build wrote no `{mark}` mark in {missing} of {} run(s) within {} s (SHAREX_PERF=1 and SHAREX_PERF_FILE were set): that latency is not measured (card P2 adds the marks)",
            ctx.runs,
            MARK_WAIT.as_secs()
        ));
    }
    Ok(outcome)
}

/// `hotkey-real` (card P7-04, recipes RR-2 and RR-5): one app in the tray state, then `--runs` presses of the region hotkey
/// typed at the HID level, one run per press. Each run holds the gaps between the six marks of the capture (plan v6 §1.2: T3e is
/// `hotkey_pressed` → `overlay_first_frame`); Escape closes the overlay, and only while the overlay's own app is frontmost.
fn hotkey_real(ctx: &Ctx) -> Result<Outcome, String> {
    let options = ctx.hotkey;
    let timing = options.timing;
    let mut outcome = Outcome::default();
    require_no_other_instance(ctx)?;
    let displays = ctx.sampler.display_count()?;
    // D-02: the plain gate name only for the tray state with both displays on
    let t3e = t3e_metric_name(displays, options.window_open);
    // The tray state is `-silent`; the window-open state is a start without it
    let args = if options.window_open {
        Vec::new()
    } else {
        launch_args(Scenario::HotkeyReal)
    };
    // The mark that says the app is up: the tray, or the first frame of the main window
    let ready = if options.window_open {
        "main_window_first_frame"
    } else {
        "tray_ready"
    };
    let mut app = hotkey_start(ctx, Scenario::HotkeyReal, &args, ready, timing.settle_secs)?;
    let (mut restarts, mut incomplete, mut unsplit) = (0, 0, 0);
    // One run per press
    for n in 1..=ctx.runs {
        let pressed_at = Instant::now();
        app.require_alive("a press")?;
        // The marks of this press are the lines that come after the ones the file has now
        let before = app.perf_text().lines().count();
        ctx.sampler.press_key(REGION_KEY.0, REGION_KEY.1)?;
        let seen = app.wait_mark_after(before, "overlay_first_frame", timing.overlay_wait);
        std::thread::sleep(timing.after_overlay);
        // The first press in the lines after `before`; a press that did not finish has no hops
        let text = app.perf_text();
        let fresh = text.lines().skip(before).collect::<Vec<_>>().join("\n");
        let press = split_marks(&fresh).into_iter().next();
        // T3e needs two marks; the gaps need all six (a build from before card P-05 writes two)
        let total = press.as_ref().and_then(Press::total);
        let hops = press.as_ref().and_then(Press::hops);
        let mut metrics = Metrics::new();
        metrics.insert(t3e.to_owned(), total);
        // The five gaps and the last display's window, each unmeasured when the press did not finish
        for (name, value) in [
            ("pressed_to_received_ms", hops.as_ref().map(|h| h.gaps[0])),
            ("received_to_grab_started_ms", hops.as_ref().map(|h| h.gaps[1])),
            ("grab_ms", hops.as_ref().map(|h| h.gaps[2])),
            ("done_to_window_created_ms", hops.as_ref().map(|h| h.gaps[3])),
            ("created_to_first_frame_ms", hops.as_ref().map(|h| h.gaps[4])),
            ("last_window_created_ms", hops.as_ref().map(|h| h.last_window)),
        ] {
            metrics.insert(name.to_owned(), value);
        }
        println!(
            "[hotkey-real] press {n}: {}",
            hops.as_ref().map_or_else(
                || match total {
                    // Two marks only: T3e without the split
                    Some(total) => format!("{t3e} {total:.1} ms (no split marks in this build)"),
                    None => format!("no `hotkey_pressed` and `overlay_first_frame` pair (overlay mark {})", if seen { "seen" } else { "not seen" }),
                },
                |h| format!(
                    "pressed→received {:.1}, received→grab {:.1}, grab {:.1}, done→window {:.1}, window→frame {:.1}: {t3e} {:.1} ms",
                    h.gaps[0], h.gaps[1], h.gaps[2], h.gaps[3], h.gaps[4], h.total
                )
            )
        );
        // Presses without T3e or without the split are counted so the notes can say so
        if total.is_none() {
            incomplete += 1;
        } else if hops.is_none() {
            unsplit += 1;
        }
        // Close the overlay: Escape only when the overlay's own app has the keyboard, else nothing is typed into another app
        // and the app is started again
        if ctx.sampler.is_frontmost(app.pid())? {
            ctx.sampler.press_key(ESCAPE_KEY.0, ESCAPE_KEY.1)?;
            std::thread::sleep(timing.after_escape);
        } else {
            restarts += 1;
            app.stop();
            app = hotkey_start(ctx, Scenario::HotkeyReal, &args, ready, timing.settle_secs)?;
        }
        ctx.finish(
            &mut outcome,
            Run {
                label: String::new(),
                metrics,
            },
        )?;
        // Presses are `gap` apart, measured from one press to the next
        if let Some(left) = timing.gap.checked_sub(pressed_at.elapsed()) {
            std::thread::sleep(left);
        }
    }
    outcome.notes.push(format!(
        "displays: {displays}; state: {}; key: Ctrl+Option+1 (region capture, key 18); {} press(es), the metric is `{t3e}` (decision D-02: the gate `T3e` is the tray state with both displays on)",
        if options.window_open { "main window open" } else { "tray" },
        ctx.runs
    ));
    // Restarts and presses without marks change what the numbers mean, so they are said
    if restarts > 0 {
        outcome.notes.push(format!(
            "the app was restarted {restarts} time(s) because another app was frontmost after a press (Escape was not typed)"
        ));
    }
    // Presses that have no T3e at all are reported
    if incomplete > 0 {
        outcome.notes.push(format!(
            "{incomplete} of {} press(es) had no `hotkey_pressed` → `overlay_first_frame` pair: their latency is not measured",
            ctx.runs
        ));
    }
    // Presses that have T3e without the split are reported
    if unsplit > 0 {
        outcome.notes.push(format!(
            "{unsplit} of {} press(es) have T3e but not the five gaps: the build writes no `grab_started`, `grab_done`, `overlay_window_created` marks (it predates card P-05), so the split marks are missing",
            ctx.runs
        ));
    }
    Ok(outcome)
}

/// STOP-0 (plan R13): another ShareX would answer the hotkey instead of the app under test, so nothing is started and no key
/// is typed while one runs.
fn require_no_other_instance(ctx: &Ctx) -> Result<(), String> {
    let others = ctx.sampler.other_instances()?;
    // Any other instance stops the scenario here
    if !others.is_empty() {
        return Err(format!(
            "STOP-0: another sharex-desktop is running (pid {others:?}); its hotkey would answer instead of the app under test, so nothing was started and no key was typed"
        ));
    }
    Ok(())
}

/// The files under `dir` and its sub-folders (a folder that is not there has none).
fn count_files(dir: &Path) -> usize {
    // A folder that cannot be read has no files
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    // Folders are walked, everything else is one file
    entries
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            // A folder is walked, a file counts one
            if path.is_dir() { count_files(&path) } else { 1 }
        })
        .sum()
}

/// `soak-real` (card P7-05, recipe RR-12): the tray state, S0 at +60 s, 35 real full-screen captures 4 s apart, 5 cycles of a
/// real wake (the second launch) and a real close (`axclose`), 90 s, S0′. The captures only save (seed), so the clipboard of the
/// person running it stays as it was. The run holds the files the app saved and `T1c`, the growth S0′ − S0 in MiB.
fn soak_real(ctx: &Ctx) -> Result<Outcome, String> {
    let soak = ctx.hotkey.soak;
    let mut outcome = Outcome::default();
    require_no_other_instance(ctx)?;
    let args = launch_args(Scenario::SoakReal);
    // One launch and one whole soak per run
    for n in 1..=ctx.runs {
        // No warm-up wait here: S0 is read at its own time after the launch
        let mut app = hotkey_start(ctx, Scenario::SoakReal, &args, "tray_ready", 0)?;
        app.wait_until(soak.s0_secs);
        app.require_alive("S0")?;
        let mut metrics = Metrics::new();
        let (s0, _) = ctx.sampler.physical_footprint_bytes(app.pid())?;
        record_bytes(&mut metrics, "s0", s0);
        // The 35 captures
        for _ in 0..SOAK_CAPTURES {
            app.require_alive("a capture")?;
            ctx.sampler.press_key(CAPTURE_KEY.0, CAPTURE_KEY.1)?;
            std::thread::sleep(soak.capture_gap);
        }
        // The cycles: a second launch wakes the app (RR-6), `axclose` closes its windows (RR-7); a window that stays open ends
        // the cycles (the card's fallback: the scenario is then reduced to the captures, and says so)
        let mut cycles = 0;
        let mut reduced = None;
        // Up to five cycles of a wake and a close
        for cycle in 1..=SOAK_CYCLES {
            app.require_alive("a wake")?;
            let (mut second, _) = spawn(&ctx.bin, &[], &app.ws)?;
            let status = second.wait().map_err(|e| format!("second launch: {e}"))?;
            // A second launch that did not forward ends the cycles
            if !status.success() {
                reduced = Some(format!("cycle {cycle}: the second launch exited with {status}"));
                break;
            }
            std::thread::sleep(soak.cycle_pause);
            ctx.sampler.close_windows(app.pid())?;
            std::thread::sleep(soak.cycle_pause);
            // A window still on screen after the close ends the cycles
            if ctx.sampler.onscreen_windows(app.pid())? != 0 {
                reduced = Some(format!(
                    "cycle {cycle}: a window was still on screen after the close"
                ));
                break;
            }
            cycles += 1;
        }
        app.wait_for(soak.final_secs);
        app.require_alive("S0'")?;
        let (s1, _) = ctx.sampler.physical_footprint_bytes(app.pid())?;
        record_bytes(&mut metrics, "s0_after", s1);
        let files = count_files(&app.ws.personal().join("Screenshots"));
        let growth = (s1 as f64 - s0 as f64) / MIB;
        metrics.insert("s0_mb".to_owned(), Some(mib(s0)));
        metrics.insert("s0_after_mb".to_owned(), Some(mib(s1)));
        metrics.insert("growth_mb".to_owned(), Some(growth));
        metrics.insert("T1c".to_owned(), Some(growth));
        metrics.insert("files_saved".to_owned(), Some(files as f64));
        metrics.insert("cycles_done".to_owned(), Some(cycles as f64));
        println!(
            "[soak-real] run {n}: S0 {:.1} MB, S0' {:.1} MB ({growth:+.2} MB), {files} file(s) saved, {cycles} wake/close cycle(s)",
            mib(s0),
            mib(s1)
        );
        // A reduced scenario is said, so the reader does not take it for the whole soak
        if let Some(why) = reduced {
            outcome.notes.push(format!(
                "run {n}: reduced scenario, {why}; the 35 captures and S0' stand"
            ));
        }
        app.stop();
        ctx.finish(
            &mut outcome,
            Run {
                label: String::new(),
                metrics,
            },
        )?;
        // RR-12 "the 35 files exist": fewer means the soak was not the soak (a failed capture), so the run fails after it is kept
        if files != SOAK_CAPTURES {
            return Err(format!(
                "soak-real run {n}: {files} of {SOAK_CAPTURES} captures saved a file"
            ));
        }
    }
    outcome.notes.push(format!(
        "release build, real full-screen captures of the displays that are on, save-only seed; {SOAK_CAPTURES} captures and {SOAK_CYCLES} wake/close cycles (RR-12). The 4K and 5760x2160 pictures of plan section 1.1 cannot be made on these displays"
    ));
    Ok(outcome)
}

/// `peak-real` (card P7-05, recipe RR-13): the footprint of the tray-state app read about four times a second for 6 s around one
/// real full-screen capture; the run holds the value just before the press, the highest value, and their difference in MiB.
/// Observational: a peak between two reads is missed.
fn peak_real(ctx: &Ctx) -> Result<Outcome, String> {
    let soak = ctx.hotkey.soak;
    let mut outcome = Outcome::default();
    require_no_other_instance(ctx)?;
    let args = launch_args(Scenario::PeakReal);
    // One launch and one capture per run
    for n in 1..=ctx.runs {
        let app = hotkey_start(
            ctx,
            Scenario::PeakReal,
            &args,
            "tray_ready",
            ctx.hotkey.timing.settle_secs,
        )?;
        // The value just before the key
        let (pre, _) = ctx.sampler.physical_footprint_bytes(app.pid())?;
        ctx.sampler.press_key(CAPTURE_KEY.0, CAPTURE_KEY.1)?;
        let from = Instant::now();
        let mut peak = pre;
        // The reads until the window ends
        while from.elapsed() < soak.peak_window {
            std::thread::sleep(soak.peak_interval);
            peak = peak.max(ctx.sampler.physical_footprint_bytes(app.pid())?.0);
        }
        let over = (peak - pre) as f64 / MIB;
        let mut metrics = Metrics::new();
        metrics.insert("pre_press_bytes".to_owned(), Some(pre as f64));
        metrics.insert("peak_bytes".to_owned(), Some(peak as f64));
        metrics.insert("peak_over_pre_mb".to_owned(), Some(over));
        println!(
            "[peak-real] run {n}: before the press {:.1} MB, peak {:.1} MB, +{over:.1} MB",
            mib(pre),
            mib(peak)
        );
        ctx.finish(
            &mut outcome,
            Run {
                label: String::new(),
                metrics,
            },
        )?;
    }
    outcome.notes.push("release build, one real full-screen capture per run, the footprint read about four times a second for 6 s (RR-13, observational: a peak between two reads is missed)".to_owned());
    Ok(outcome)
}

/// Starts the app for `hotkey-real` and waits until it is up (`ready` mark) and its start-up has settled.
fn hotkey_start(
    ctx: &Ctx,
    scenario: Scenario,
    args: &[String],
    ready: &str,
    settle_secs: u64,
) -> Result<App, String> {
    // The scenario decides the seed, so a soak is seeded as a soak
    let app = App::launch(&ctx.bin, args, scenario)?;
    // The mark says the tray (or the window) exists; without it no key may be typed
    app.wait_mark(ready, app.started, Duration::from_secs(10))
        .ok_or(format!("the app wrote no `{ready}` mark within 10 s"))?;
    // The warm-up of the start has finished (P-05 waited 12 s) before the first press
    app.wait_until(settle_secs);
    Ok(app)
}

/// `wake-main`: a tray-only app, then a second launch without arguments; the second launch's exit and the time until the
/// main window's first frame mark.
fn wake_main(ctx: &Ctx) -> Result<Outcome, String> {
    let mut outcome = Outcome::default();
    let mut missing = 0;
    // Each run starts its own app so every wake comes from the same state
    for n in 1..=ctx.runs {
        let mut app = App::launch(&ctx.bin, &launch_args(Scenario::WakeMain), Scenario::WakeMain)?;
        // The tray state has settled after ten seconds
        app.wait_until(10);
        app.require_alive("the second launch")?;
        let (mut second, second_started) = spawn(&ctx.bin, &[], &app.ws)?;
        let status = second.wait().map_err(|e| format!("second launch: {e}"))?;
        let exit_ms = second_started.elapsed().as_secs_f64() * 1000.0;
        let seen = app.wait_mark("main_window_first_frame", second_started, MARK_WAIT);
        let mut metrics = Metrics::new();
        metrics.insert("second_launch_exit_code".to_owned(), status.code().map(f64::from));
        metrics.insert("second_launch_ms".to_owned(), Some(exit_ms));
        metrics.insert(
            "wake_to_first_frame_ms".to_owned(),
            seen.map(|d| d.as_secs_f64() * 1000.0),
        );
        // T3c: idle → active from the state the app is in today (tray only, the window never opened)
        metrics.insert("T3c".to_owned(), seen.map(|d| d.as_secs_f64() * 1000.0));
        println!(
            "[wake-main] run {n}: second launch exit {:?} after {exit_ms:.0} ms, first frame {}",
            status.code(),
            seen.map_or("mark not written".to_owned(), |d| format!(
                "after {:.0} ms",
                d.as_secs_f64() * 1000.0
            ))
        );
        // A missing mark is counted so the notes can say how many runs lack it
        if seen.is_none() {
            missing += 1;
        }
        app.stop();
        ctx.finish(
            &mut outcome,
            Run {
                label: String::new(),
                metrics,
            },
        )?;
    }
    outcome.notes.push(
        "state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)".to_owned(),
    );
    // A build without the mark leaves the latency unmeasured, which the reader must not take for zero
    if missing > 0 {
        outcome.notes.push(format!(
            "the build wrote no `main_window_first_frame` mark in {missing} of {} run(s): the wake latency is not measured (card P2 adds the marks)",
            ctx.runs
        ));
    }
    Ok(outcome)
}

/// Bytes of the output of `program args…` without keeping it (the compressed binary is tens of megabytes).
fn output_len(program: &str, args: &[&str]) -> Result<u64, String> {
    // Counts the bytes of the tool's output as they stream by, so a compressed binary is never held in memory
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    let mut stdout = child.stdout.take().ok_or("no stdout")?;
    let n = std::io::copy(&mut stdout, &mut std::io::sink()).map_err(|e| e.to_string())?;
    child.wait().map_err(|e| e.to_string())?;
    Ok(n)
}

/// The 25 crates with the most code, from `nm -n` of a build with symbols (plan §2.1's method): printed, and kept as metrics
/// `crate_<name>_bytes`.
fn by_crate_table(bin: &str, metrics: &mut Metrics, outcome: &mut Outcome) -> Result<(), String> {
    let nm = Command::new("nm")
        .args(["-n", bin])
        .output()
        .map_err(|e| format!("cannot start nm: {e}"))?;
    let sections = Command::new("size")
        .args(["-m", "-l", bin])
        .output()
        .map_err(|e| format!("cannot start size: {e}"))?;
    let range = size_report::text_range(&String::from_utf8_lossy(&sections.stdout))
        .ok_or("`size -m -l` shows no `__text` section")?;
    let per_crate = size_report::attribute(&String::from_utf8_lossy(&nm.stdout), range);
    let rust_crates = per_crate
        .keys()
        .filter(|name| name.as_str() != size_report::OTHER)
        .count();
    // A stripped binary has no Rust symbols to attribute
    if rust_crates == 0 {
        outcome.notes.push(
            "`--by-crate` found no Rust symbols: build with `CARGO_PROFILE_RELEASE_STRIP=none` and pass that binary".to_owned(),
        );
        // Nothing to attribute: the note says how to get a build with symbols
        return Ok(());
    }
    let mut ranked: Vec<(&String, &u64)> = per_crate.iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(a.1));
    let total: u64 = per_crate.values().sum();
    println!("[size] code size by crate ({total} B of `__text` attributed):");
    // The biggest first; the rest stays in the total
    for (name, bytes) in ranked.into_iter().take(25) {
        println!("[size]   {:>6.2} MB  {name}", *bytes as f64 / 1e6);
        metrics.insert(format!("crate_{name}_bytes"), Some(*bytes as f64));
    }
    Ok(())
}

/// `size`: the binary on disk. T4a and T4b are in decimal megabytes (10^6 bytes), the unit of the plan's "43.7 MB".
fn size(ctx: &Ctx) -> Result<Outcome, String> {
    let bin = ctx.bin.to_string_lossy().into_owned();
    let bytes = std::fs::metadata(&ctx.bin)
        .map_err(|e| format!("{bin}: {e}"))?
        .len();
    let mut metrics = Metrics::new();
    metrics.insert("binary_bytes".to_owned(), Some(bytes as f64));
    metrics.insert("T4a".to_owned(), Some(bytes as f64 / 1e6));
    // Compressed sizes: the plan's gzip -9 and xz -9e
    let gzip = output_len("gzip", &["-9", "-c", &bin])?;
    let xz = output_len("xz", &["-9e", "-c", &bin])?;
    metrics.insert("gzip_bytes".to_owned(), Some(gzip as f64));
    metrics.insert("xz_bytes".to_owned(), Some(xz as f64));
    metrics.insert("T4b-gzip".to_owned(), Some(gzip as f64 / 1e6));
    metrics.insert("T4b-xz".to_owned(), Some(xz as f64 / 1e6));
    // `size -m`: `Segment __TEXT: n` and `\tSection __text: n` lines become `section__TEXT.__text_bytes`
    let sections = Command::new("size")
        .args(["-m", &bin])
        .output()
        .map_err(|e| format!("cannot start size: {e}"))?;
    let mut segment = String::new();
    // `Segment` opens a segment and `Section` belongs to the last segment seen
    for line in String::from_utf8_lossy(&sections.stdout).lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        // `Segment <name>: <bytes>` opens a segment, `Section <name>: <bytes>` belongs to the last one
        match words.as_slice() {
            ["Segment", name, bytes, ..] => {
                segment = name.trim_end_matches(':').to_owned();
                metrics.insert(format!("segment_{segment}_bytes"), bytes.parse::<f64>().ok());
            }
            ["Section", name, bytes, ..] => {
                metrics.insert(
                    format!("section_{segment}.{}_bytes", name.trim_end_matches(':')),
                    bytes.parse::<f64>().ok(),
                );
            }
            _ => {}
        }
    }
    let mut outcome = Outcome::default();
    // The code size per crate, from the symbols of a build that kept them
    if ctx.by_crate {
        by_crate_table(&bin, &mut metrics, &mut outcome)?;
    }
    // T4c: the bundle on disk, when one was given (`du -sk`, kilobytes of disk)
    if let Some(app) = &ctx.app_bundle {
        let du = Command::new("du")
            .args(["-sk", &app.to_string_lossy()])
            .output()
            .map_err(|e| format!("cannot start du: {e}"))?;
        let kib = String::from_utf8_lossy(&du.stdout)
            .split_whitespace()
            .next()
            .and_then(|n| n.parse::<f64>().ok());
        metrics.insert("app_kib".to_owned(), kib);
        metrics.insert("T4c".to_owned(), kib.map(|k| k * 1024.0 / 1e6));
    } else {
        outcome.notes.push(
            "no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)".to_owned(),
        );
    }
    println!(
        "[size] {bin}: {bytes} B ({:.2} MB), gzip -9 {gzip} B, xz -9e {xz} B",
        bytes as f64 / 1e6
    );
    ctx.finish(
        &mut outcome,
        Run {
            label: String::new(),
            metrics,
        },
    )?;
    Ok(outcome)
}

/// The e2e build with the one-display fake screen; the personal folder is seeded like the other scenarios.
fn e2e_options(ctx: &Ctx) -> Result<sx_e2e_client::SessionOptions, String> {
    let layout = Path::new("fixtures/display-layouts/single")
        .canonicalize()
        .map_err(|e| format!("fixtures/display-layouts/single: {e}"))?;
    Ok(sx_e2e_client::SessionOptions {
        app: ctx.bin.clone(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        seed: vec![(SEED_FILE.to_owned(), TRAY_SEED.to_owned())],
        ..sx_e2e_client::SessionOptions::default()
    })
}

/// The settings of a capture that only saves the file.
fn save_only() -> serde_json::Value {
    json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" })
}

/// `wake-capture` (e2e build): one session; the first overlay (one-off costs) is thrown away, then `runs` requests, each
/// timed from the call to the moment the overlay window publishes its state. Regression only: the gate T3e is the real
/// hotkey on the release build.
fn wake_capture(ctx: &Ctx) -> Result<Outcome, String> {
    let mut session = sx_e2e_client::Session::start(&e2e_options(ctx)?)?;
    let mut outcome = Outcome::default();
    let result = (|| -> Result<(), String> {
        sx_e2e_client::harness::when_idle(&mut session.client)?;
        // Round 0 is the warm-up; rounds 1.. are the runs
        for round in 0..=ctx.runs {
            let started = Instant::now();
            sx_e2e_client::harness::trigger_job(
                &mut session.client,
                "capture.region",
                json!({ "settings": save_only() }),
            )?;
            let give_up = started + Duration::from_secs(15);
            // Poll tightly so the poll interval does not hide the latency
            let took = loop {
                let state = session.client.inspect("region-overlay-1").ok().and_then(|tree| {
                    tree["nodes"]
                        .as_array()?
                        .iter()
                        .find(|n| n["id"].as_str() == Some("s-cap-01"))
                        .map(|_| ())
                });
                // The overlay has drawn its state line
                if state.is_some() {
                    break started.elapsed();
                }
                // It never came
                if Instant::now() > give_up {
                    return Err("the overlay never appeared".to_owned());
                }
            };
            println!(
                "[wake-capture] round {round}: overlay after {:.0} ms{}",
                took.as_secs_f64() * 1000.0,
                if round == 0 { " (warm-up, discarded)" } else { "" }
            );
            // Escape closes it after the 500 ms input delay
            std::thread::sleep(Duration::from_millis(700));
            session.client.call(
                "ui.key",
                json!({ "key": "Escape", "viewport": "region-overlay-1" }),
            )?;
            sx_e2e_client::harness::when_idle(&mut session.client)?;
            // Round 0 only warms the app up
            if round > 0 {
                let mut metrics = Metrics::new();
                metrics.insert("overlay_ms_e2e".to_owned(), Some(took.as_secs_f64() * 1000.0));
                ctx.finish(
                    &mut outcome,
                    Run {
                        label: String::new(),
                        metrics,
                    },
                )?;
            }
        }
        Ok(())
    })();
    session.close();
    result?;
    outcome.notes.push("e2e build, fake display 320x200, engine command `capture.region`; regression only (the gate T3e is the real hotkey on the release build, card P4)".to_owned());
    Ok(outcome)
}

/// Which steps of `soak-35` a run makes (row N-26): the whole session, or only one of its two halves, so that P-07 can
/// say which half grows the footprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoakPhase {
    /// The 35 captures and the 5 editor cycles: the soak of plan §1.1.
    Both,
    /// The 35 captures only.
    Captures,
    /// The 5 editor cycles only.
    Editor,
}

impl SoakPhase {
    /// The value of `--phase`: exactly one of the three names, nothing else.
    pub(crate) fn parse(text: &str) -> Option<SoakPhase> {
        // The names are the ones `name` writes back
        match text {
            "both" => Some(SoakPhase::Both),
            "captures" => Some(SoakPhase::Captures),
            "editor" => Some(SoakPhase::Editor),
            _ => None,
        }
    }
    /// The value as written on the command line and in file names.
    pub(crate) fn name(self) -> &'static str {
        // One name per phase, the inverse of `parse`
        match self {
            SoakPhase::Both => "both",
            SoakPhase::Captures => "captures",
            SoakPhase::Editor => "editor",
        }
    }
    /// Whether the run makes the 35 captures.
    pub(crate) fn includes_captures(self) -> bool {
        // The editor half alone skips them
        self != SoakPhase::Editor
    }
    /// Whether the run makes the 5 editor cycles.
    pub(crate) fn includes_editor(self) -> bool {
        // The captures half alone skips them
        self != SoakPhase::Captures
    }
}

/// The file that holds one raw tool output of a soak sample, e.g. `captures-run1-s0-footprint.txt`.
pub(crate) fn sample_file_name(phase: SoakPhase, run: usize, point: &str, tool: &str) -> String {
    // Phase, run, point and tool tell two samples apart
    format!("{}-run{run}-{point}-{tool}.txt", phase.name())
}

/// Writes one raw tool output into `dir` (created when missing) under `name`.
pub(crate) fn save_sample(dir: &std::path::Path, name: &str, text: &str) -> Result<(), String> {
    // The folder of a first sample does not exist yet
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // The text is written as the tool printed it
    let file = dir.join(name);
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// Saves `footprint -p` and `vmmap -summary` of the process under the names of this run and point, when the run keeps samples.
fn save_soak_samples(ctx: &Ctx, run: usize, point: &str, pid: u32) -> Result<(), String> {
    // A run without a samples folder keeps only the numbers
    let Some(dir) = ctx.samples_dir.as_ref() else {
        return Ok(());
    };
    // The two tools, each into its own file; a tool that cannot be read is an error, never a silent gap
    let footprint = ctx.sampler.footprint_text(pid)?;
    save_sample(
        dir,
        &sample_file_name(ctx.phase, run, point, "footprint"),
        &footprint,
    )?;
    let vmmap = ctx.sampler.vmmap_summary(pid)?;
    save_sample(dir, &sample_file_name(ctx.phase, run, point, "vmmap"), &vmmap)
}

/// Captures in one soak and editor cycles in it (plan §1.1 S0′).
pub(crate) const SOAK_CAPTURES: usize = 35;
/// Editor open/close cycles of the soak.
const SOAK_EDITOR_CYCLES: usize = 5;

/// `soak-35` (e2e build): S0 at +60 s, 35 full-screen captures, 5 editor open/close cycles, S0′ 90 s later.
fn soak(ctx: &Ctx) -> Result<Outcome, String> {
    let mut outcome = Outcome::default();
    // Each run is a session of its own
    for n in 1..=ctx.runs {
        let mut session = sx_e2e_client::Session::start(&e2e_options(ctx)?)?;
        let pid = session.pid();
        let result = (|| -> Result<Run, String> {
            let started = Instant::now();
            sx_e2e_client::harness::when_idle(&mut session.client)?;
            // S0: the state 60 s after the start
            std::thread::sleep(Duration::from_secs(60).saturating_sub(started.elapsed()));
            let s0 = mib(ctx.sampler.footprint(pid)?.total_bytes);
            println!("[soak-35] run {n}: S0 {s0:.1} MB");
            save_soak_samples(ctx, n, "s0", pid)?;
            // 35 captures that only save; the editor half alone skips them
            for _ in 0..(if ctx.phase.includes_captures() {
                SOAK_CAPTURES
            } else {
                0
            }) {
                sx_e2e_client::harness::trigger_job(
                    &mut session.client,
                    "capture.fullscreen",
                    json!({ "settings": save_only() }),
                )?;
                sx_e2e_client::harness::when_idle(&mut session.client)?;
            }
            // 5 editor cycles on a picture file written into the personal folder
            let picture = session.personal_folder.join("soak-source.png");
            sx_e2e_client::editor::write_png(&picture, 1920, 1080, [200, 200, 200, 255])?;
            // Open the picture in the editor, wait for its canvas, close it again; the captures half alone skips the cycles
            for _ in 0..(if ctx.phase.includes_editor() {
                SOAK_EDITOR_CYCLES
            } else {
                0
            }) {
                sx_e2e_client::harness::trigger_job(
                    &mut session.client,
                    "editor.open",
                    json!({ "file": picture.to_string_lossy() }),
                )?;
                sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the editor canvas", || {
                    session.client.inspect("editor").ok().and_then(|tree| {
                        tree["nodes"]
                            .as_array()?
                            .iter()
                            .find(|n| n["id"].as_str() == Some("editor-canvas"))
                            .map(|_| ())
                    })
                })?;
                // Escape on a clean editor closes it
                session
                    .client
                    .call("ui.key", json!({ "key": "Escape", "viewport": "editor" }))?;
                sx_e2e_client::editor::wait_closed(&mut session.client)?;
            }
            // S0′: 90 s after the last step
            std::thread::sleep(Duration::from_secs(90));
            let after = mib(ctx.sampler.footprint(pid)?.total_bytes);
            println!("[soak-35] run {n}: S0' {after:.1} MB (+{:.1} MB)", after - s0);
            save_soak_samples(ctx, n, "s1", pid)?;
            let mut metrics = Metrics::new();
            metrics.insert("s0_mb".to_owned(), Some(s0));
            metrics.insert("s0_after_mb".to_owned(), Some(after));
            metrics.insert("growth_mb".to_owned(), Some(after - s0));
            // A half soak is told apart by its label; the whole soak keeps the empty label of its first release
            let label = if ctx.phase == SoakPhase::Both {
                String::new()
            } else {
                ctx.phase.name().to_owned()
            };
            Ok(Run { label, metrics })
        })();
        session.close();
        ctx.finish(&mut outcome, result?)?;
    }
    outcome.notes.push("e2e build, fake display 320x200: the pictures are small, so this is the count of captures and editor cycles, not the 1080p / 4K / 5760x2160 mix of plan §1.1 (the release build's real soak is recipe RR-12); the gate T1c is read on the release build".to_owned());
    Ok(outcome)
}

/// Runs `scenario` and returns its runs.
pub(crate) fn run(ctx: &Ctx, scenario: Scenario) -> Result<Outcome, String> {
    match scenario {
        Scenario::StartSilent | Scenario::StartWindow => start(ctx, scenario),
        Scenario::IdleReal | Scenario::IdleFirstRun | Scenario::IdleTray | Scenario::IdleWindow => {
            idle(ctx, scenario)
        }
        Scenario::IdleMatrix => matrix(ctx),
        Scenario::WakeMain => wake_main(ctx),
        Scenario::WakeCapture => wake_capture(ctx),
        Scenario::Soak35 => soak(ctx),
        Scenario::HotkeyReal => hotkey_real(ctx),
        Scenario::SoakReal => soak_real(ctx),
        Scenario::PeakReal => peak_real(ctx),
        Scenario::Size => size(ctx),
    }
}
