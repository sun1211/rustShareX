//! One app launch per test file (`$TS` `support/session.ts`): the suite starts the app once, and every test begins
//! from `reset()`, which is much faster than a launch per test.
//!
//! A Rust test file cannot run code after its last test, so a session kept in a `static` is never dropped. The app
//! therefore records its pid in `SHAREX_E2E_PID_DIR` (set by `cargo xtask e2e`), and the runner stops what is left
//! when the file ends. A session that is dropped (a local, non-static one) stops its own app.

use crate::client::Client;
use crate::mock_http::MockServer;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// The slot a test file keeps its one session in: `static APP: FileSession = OnceLock::new();`.
pub type FileSession = OnceLock<Mutex<Session>>;

/// Serialises the launches: two apps starting at once fight for the window focus, a blur then closes the popups of the
/// other test and its clicks miss (the flaky navigation tests when the runner uses more than one thread).
static LAUNCH: Mutex<()> = Mutex::new(());

/// The session of the slot, started by the first caller only; callers that arrive meanwhile wait and reuse it.
fn shared<T>(
    slot: &'static OnceLock<Mutex<T>>,
    start: impl FnOnce() -> Result<T, String>,
) -> Result<&'static Mutex<T>, String> {
    // Fast path: already started
    if let Some(mutex) = slot.get() {
        return Ok(mutex);
    }
    let _launching = LAUNCH.lock().unwrap_or_else(PoisonError::into_inner);
    // Another thread may have finished the launch while this one waited for the gate
    if slot.get().is_none() {
        let _ = slot.set(Mutex::new(start()?));
    }
    slot.get().ok_or_else(|| "the session slot is empty".to_owned())
}

/// Runs one test body on the file's session (`$TS` `useSession` plus `beforeEach`): starts the app on first use,
/// resets before the body, and saves the failure evidence (`failure.rs`) when the body fails or panics.
pub fn run_test(
    slot: &'static FileSession,
    options: &SessionOptions,
    file: &str,
    test: &str,
    body: impl FnOnce(&mut Session) -> Result<(), String>,
) -> Result<(), String> {
    // The first test of the file launches the app; the others wait for it and share it
    let mutex = shared(slot, || Session::start(options))?;
    let mut session = mutex.lock().unwrap_or_else(PoisonError::into_inner);
    session.reset()?;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&mut session)));
    // A failed or panicking body leaves its evidence behind
    if !matches!(outcome, Ok(Ok(()))) {
        let root = std::path::Path::new(
            &std::env::var_os("SHAREX_E2E_FAILURES").unwrap_or_else(|| "target/e2e/failures".into()),
        )
        .to_path_buf();
        let _ = crate::failure::save_failure(&root, file, test, &mut session);
    }
    // A panic goes on to fail the test with its own message
    match outcome {
        Ok(result) => result,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// How to launch the app (`$TS` `LaunchOptions`).
#[derive(Clone, Debug, Default)]
pub struct SessionOptions {
    /// The `sharex-desktop` binary built with the e2e feature (tests pass `env!("CARGO_BIN_EXE_sharex-desktop")`).
    pub app: PathBuf,
    /// Extra arguments (`-silent`, …); `-multi` is always added unless `single_instance` is set.
    pub args: Vec<String>,
    /// Extra environment variables (the `SHAREX_E2E_*` switches).
    pub env: Vec<(String, String)>,
    /// Files written into the personal folder before the start (`ApplicationConfig.json`, …): name and content.
    pub seed: Vec<(String, String)>,
    /// Requests to provider hosts go to the mock host (`SHAREX_E2E_UPLOAD_SERVER`).
    pub mock_providers: bool,
    /// No `-multi`, so the single-instance lock applies.
    pub single_instance: bool,
    /// Windows that repaint for ever by design (the mouse highlighter's `mouse-overlay`): a start-up that only these keep
    /// busy counts as ready.
    pub busy_windows: Vec<String>,
}

/// A launched app with its control connection, mock host and personal folder.
pub struct Session {
    child: Child,
    /// The control connection.
    pub client: Client,
    /// The mock HTTP host.
    pub server: MockServer,
    /// The personal folder of this launch.
    pub personal_folder: PathBuf,
    log: PathBuf,
    pid_file: Option<PathBuf>,
}

/// A folder name no other launch of this process or another one uses.
fn unique_folder(prefix: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "{prefix}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ))
}

/// A port that was free a moment ago.
fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    Ok(listener.local_addr().map_err(|e| e.to_string())?.port())
}

impl Session {
    /// Launches the app with a fresh personal folder, a random port and token, and the mock host; waits until it is ready.
    pub fn start(options: &SessionOptions) -> Result<Self, String> {
        let server = MockServer::start()?;
        let personal_folder = unique_folder("sharex-e2e");
        std::fs::create_dir_all(&personal_folder).map_err(|e| e.to_string())?;
        // The settings the scenario needs are on disk before the app reads them
        for (name, content) in &options.seed {
            let path = personal_folder.join(name);
            // A seeded file may sit in a sub-folder (`Backup/…`), which is created on the way
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(path, content).map_err(|e| e.to_string())?;
        }
        let (port, token) = (free_port()?, format!("t{}", std::process::id()));
        let log = personal_folder.join("app.log");
        let log_file = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let mut command = Command::new(&options.app);
        command
            .args(&options.args)
            .env("SHAREX_PERSONAL_FOLDER", &personal_folder)
            .env("SHAREX_CONTROL_PORT", port.to_string())
            .env("SHAREX_CONTROL_TOKEN", &token)
            .env("SHAREX_E2E_SHELL_STUB", "1")
            .env("SHAREX_DOCUMENTS_FOLDER", personal_folder.join("Documents"))
            // The app ends itself when this test process exits without closing it.
            .env("SHAREX_E2E_PARENT_PID", std::process::id().to_string())
            .stdout(Stdio::from(log_file.try_clone().map_err(|e| e.to_string())?))
            .stderr(Stdio::from(log_file));
        // Tests may run in parallel, so there is no single-instance forwarding unless asked for
        if !options.single_instance {
            command.arg("-multi");
        }
        // WORKAROUND: macOS App Nap throttles an app whose windows another app covers. After about 30 s the UI thread
        // wakes up in ~170 ms instead of ~26 ms and `app.settle` never finds the UI idle. The `NSUserDefaults` argument
        // domain (`-key value`) switches App Nap off for this launch only; the app ignores the pair as an unknown flag.
        #[cfg(target_os = "macos")]
        command.args(["-NSAppSleepDisabled", "YES"]);
        // Provider hosts are rewritten to the mock host
        if options.mock_providers {
            command.env("SHAREX_E2E_UPLOAD_SERVER", server.url());
        }
        command.envs(options.env.iter().map(|(k, v)| (k, v)));
        let mut child = command.spawn().map_err(|e| format!("start the app: {e}"))?;
        let pid_file = record_pid(child.id());
        // A launch that never listens is killed, and the error carries what the app wrote
        let client = match Client::connect(port, &token, Duration::from_secs(30)) {
            Ok(client) => client,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                // The connection failed: nothing else can be done with this launch
                return Err(format!("{error}\n--- app log ---\n{}", tail(&log, 40)));
            }
        };
        let mut session = Self {
            child,
            client,
            server,
            personal_folder,
            log,
            pid_file,
        };
        // The app is ready when the first frame has been drawn and the engine is idle
        match session.client.settle(Duration::from_secs(30)) {
            Ok(_) => {}
            // Windows named in the options repaint for ever: nothing else is busy, so the app is ready
            Err(e) if only_windows_busy(&e, &options.busy_windows) => {}
            // Anything else is a real failure to become ready
            Err(e) => return Err(e),
        }
        Ok(session)
    }

    /// Runs before each test: the mock host forgets its requests, earlier captures are removed, the app is reset.
    pub fn reset(&mut self) -> Result<(), String> {
        // 1. The mock host forgets requests and scripts
        self.server.reset();
        // 2. Earlier captures go; the folder stays so settings written by the file's setup survive
        for file in crate::harness::screenshot_files(&self.personal_folder) {
            let _ = std::fs::remove_file(file);
        }
        // 3. The app forgets windows, clipboard, logs and queued answers; the fakes behind this are not built yet
        match self.client.call("app.reset", serde_json::json!({})) {
            Ok(_) => Ok(()),
            // Until the cards that build the fakes land, a reset that is unsupported is not a failure of the test
            Err(error) if error.starts_with("unsupported") => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// The process id of the app.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Waits up to `within` for the app to end on its own; its exit code, or `None` while it still runs.
    pub fn wait_exit(&mut self, within: Duration) -> Option<i32> {
        let deadline = std::time::Instant::now() + within;
        // Poll until the process ended or the time is up
        loop {
            // One arm per answer of the OS: ended, still running, or unknown
            match self.child.try_wait() {
                // Ended: the code (a process killed by a signal has none)
                Ok(Some(status)) => return status.code(),
                // Still running before the deadline: look again soon
                Ok(None) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                // Out of time, or the OS could not tell
                _ => return None,
            }
        }
    }

    /// The last `lines` lines the app wrote.
    pub fn log_tail(&self, lines: usize) -> String {
        tail(&self.log, lines)
    }

    /// Quits the app and waits for it; kills it after 15 s so the next launch starts clean.
    pub fn close(&mut self) {
        let _ = self.client.call("app.quit", serde_json::json!({}));
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        // Wait for the exit; a quit the app never completes is killed
        loop {
            // Still running before the deadline: keep waiting; past it: kill; exited: done
            match self.child.try_wait() {
                Ok(None) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Ok(None) => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    break;
                }
                _ => break,
            }
        }
        // The pid file is only for sessions that are never dropped
        if let Some(file) = self.pid_file.take() {
            let _ = std::fs::remove_file(file);
        }
        let _ = std::fs::remove_dir_all(&self.personal_folder);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

/// Whether a `settle timed out; still busy: ui (a b)` report names no job and only windows from `allowed`.
fn only_windows_busy(error: &str, allowed: &[String]) -> bool {
    // The report lists `jobs` and `ui (<windows>)`; anything but the second kind is a real busy state
    let Some(windows) = error
        .split_once("still busy: ui (")
        .and_then(|(_, rest)| rest.strip_suffix(')'))
    else {
        // Any other kind of busy state is real
        return false;
    };
    // Every window named must be one the caller excused
    windows.split(' ').all(|w| allowed.iter().any(|a| a == w))
}

/// Writes the app pid into `SHAREX_E2E_PID_DIR` (when set) for the runner to clean up.
fn record_pid(pid: u32) -> Option<PathBuf> {
    let dir = std::env::var_os("SHAREX_E2E_PID_DIR")?;
    // One file per app, named after its pid
    let file = Path::new(&dir).join(format!("{pid}.pid"));
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::write(&file, pid.to_string()).ok()?;
    Some(file)
}

/// The last `lines` lines of a text file ("" when it cannot be read).
pub(crate) fn tail(file: &Path, lines: usize) -> String {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SLOT: OnceLock<Mutex<u32>> = OnceLock::new();
    static LAUNCHES: AtomicUsize = AtomicUsize::new(0);

    /// A start-up that only a named window keeps busy is ready: those windows repaint for ever by design (the mouse
    /// highlighter's overlay), and any other busy state still fails.
    #[test]
    fn only_the_named_windows_may_keep_the_start_busy() {
        let only = ["mouse-overlay".to_owned()];
        // The named window alone
        assert!(only_windows_busy(
            "settle timed out; still busy: ui (mouse-overlay)",
            &only
        ));
        // Another window, a job, or the root UI is a real busy state
        assert!(!only_windows_busy(
            "settle timed out; still busy: ui (mouse-overlay editor)",
            &only
        ));
        assert!(!only_windows_busy(
            "settle timed out; still busy: jobs, ui (mouse-overlay)",
            &only
        ));
        assert!(!only_windows_busy("settle timed out; still busy: ui", &only));
        // Nothing named: nothing is excused
        assert!(!only_windows_busy(
            "settle timed out; still busy: ui (mouse-overlay)",
            &[]
        ));
        // Not a busy report at all
        assert!(!only_windows_busy("connection refused", &only));
    }

    /// Parallel first uses start exactly one session (two launches were the cause of the flaky navigation e2e tests).
    #[test]
    fn parallel_first_uses_launch_one_session() {
        let threads: Vec<_> = (0..8)
            .map(|_| {
                std::thread::spawn(|| {
                    // Every thread asks at once; the launch is slow enough for the others to arrive meanwhile
                    shared(&SLOT, || {
                        LAUNCHES.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(100));
                        Ok(7)
                    })
                    .map(|m| *m.lock().unwrap_or_else(PoisonError::into_inner))
                })
            })
            .collect();
        // Each caller gets the shared value
        for t in threads {
            assert_eq!(t.join().expect("thread"), Ok(7));
        }
        assert_eq!(LAUNCHES.load(Ordering::SeqCst), 1);
    }
}
