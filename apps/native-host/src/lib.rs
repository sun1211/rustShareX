//! The native messaging host executable's environment (card R9-09, flow 18).
//!
//! Original: `ShareX.NativeMessagingHost`. Ported from: `$TS apps/desktop/src/native-messaging-host/main.ts`.
//! The browser starts the host, writes one framed JSON message to stdin and waits for the echo on stdout; the host
//! stores the message in a private temp file and starts the app with `-NativeMessagingInput <file>`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use sx_native_message::{HostIo, run_host};

/// The app executable: `SHAREX_APP` (development and tests), else the app next to the host.
fn app_path() -> PathBuf {
    // The override wins so tests never start the real app.
    if let Some(path) = std::env::var_os("SHAREX_APP") {
        return PathBuf::from(path);
    }
    // Next to the host (Original: ShareX.exe in the host's folder); a bare name falls back to the search path.
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(app_beside))
        .unwrap_or_else(|| app_beside(Path::new("")))
}

/// The app executable in `folder`, the folder of the host.
fn app_beside(folder: &Path) -> PathBuf {
    // The other systems have a bare name
    // They are done with that name
    if !cfg!(windows) {
        return folder.join("sharex");
    }
    let built = folder.join("sharex-desktop.exe");
    // A package may rename the app as the original calls it; it counts only when the built name is not there
    let packaged = folder.join("ShareX.exe");
    if !built.is_file() && packaged.is_file() {
        // The renamed app is the only one there
        return packaged;
    }
    built
}

#[cfg(all(test, windows))]
mod tests {
    use super::app_beside;

    #[test]
    fn the_host_starts_the_built_app_and_else_a_packaged_one() {
        let folder = std::env::temp_dir().join(format!("sx-host-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(std::fs::create_dir_all(&folder).is_ok());
        // Nothing there yet: the name the build writes
        assert_eq!(app_beside(&folder), folder.join("sharex-desktop.exe"));
        // A package may rename the app as the original calls it
        assert!(std::fs::write(folder.join("ShareX.exe"), b"").is_ok());
        assert_eq!(app_beside(&folder), folder.join("ShareX.exe"));
        // With both, the built name wins
        assert!(std::fs::write(folder.join("sharex-desktop.exe"), b"").is_ok());
        assert_eq!(app_beside(&folder), folder.join("sharex-desktop.exe"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}

/// A private folder name per message: the process id and the clock make it unique.
fn private_folder_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    format!("sharex-nm-{}-{nanos}", std::process::id())
}

/// The real stdout, temp folder and app launcher behind the host loop.
struct StdHost {
    /// The app to start.
    app: PathBuf,
}

impl HostIo for StdHost {
    fn write(&mut self, bytes: &[u8]) {
        let mut out = std::io::stdout();
        // The browser may have closed the pipe already; the message is still handed to the app.
        let _ = out.write_all(bytes).and_then(|()| out.flush());
    }

    fn write_temp_file(&mut self, text: &str) -> String {
        let dir = std::env::temp_dir().join(private_folder_name());
        let file = dir.join("message.json");
        // A failed write still returns the path; the app then reports the missing file.
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(&file, text);
        }
        file.to_string_lossy().into_owned()
    }

    fn launch(&mut self, args: &[String]) {
        // No shell, no inherited streams: the app outlives the host and must not hold the browser's pipes.
        let _ = Command::new(&self.app)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Reads stdin in chunks until the host loop has a message or stdin closes.
fn stdin_chunks() -> impl Iterator<Item = Vec<u8>> {
    let mut stdin = std::io::stdin();
    // Each read is one chunk, like a pipe delivering partial reads.
    std::iter::from_fn(move || {
        let mut buffer = vec![0u8; 8192];
        // End of input or a read error ends the stream.
        match stdin.read(&mut buffer) {
            Ok(0) | Err(_) => None,
            Ok(n) => {
                buffer.truncate(n);
                Some(buffer)
            }
        }
    })
}

/// Runs the host once: one message in, one echo out, the app started.
pub fn run() {
    let mut host = StdHost { app: app_path() };
    // The result only matters to tests of the loop; the process exits either way.
    let _ = run_host(stdin_chunks(), &mut host);
}
