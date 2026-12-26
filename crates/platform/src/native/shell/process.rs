//! `ProcessRunner`: starts a program from an argument vector (never a shell) and kills its whole tree.
//!
//! Original: `Process.Start` / `ProcessStartInfo` in `ShareX.HelpersLib` and the FFmpeg runner.
//! Ported from: `$TS packages/node/src/node-process-launcher.ts` (`killTree`). On Unix the child leads its own process
//! group and the kill signals the group; on Windows `taskkill /T /F` walks the tree (a Job Object needs `unsafe`, so it
//! stays a follow-up). The trait has no timeout parameter; callers kill the process instead.

use super::io_error;
use crate::error::{PlatformError, PlatformResult};
#[cfg(unix)]
use crate::process::Feed;
use crate::process::{
    LineSplitter, OutputLine, OutputStream, PipedProcess, Process, ProcessControl, ProcessOutput,
    ProcessRunner, SpawnRequest,
};
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// Starts real child processes.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeProcessRunner;

/// Reads a pipe to its end on its own thread so a chatty child never blocks on a full pipe. Every complete line is
/// also sent to `lines` for `next_line`; the whole byte stream is still kept for `wait`.
fn drain<R: Read + Send + 'static>(
    pipe: Option<R>,
    stream: OutputStream,
    lines: Sender<OutputLine>,
) -> Option<JoinHandle<Vec<u8>>> {
    let mut pipe = pipe?;
    Some(std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut splitter = LineSplitter::default();
        // Nobody listens any more once the receiver is dropped (after `wait`): stop splitting then
        let mut listening = true;
        let mut chunk = [0_u8; 4096];
        // A read error or end of file ends the capture; what arrived so far is kept
        while let Ok(read) = pipe.read(&mut chunk) {
            // Zero bytes is the end of the stream
            if read == 0 {
                break;
            }
            let part = &chunk[..read];
            bytes.extend_from_slice(part);
            // Hand the completed lines to the reader
            if listening {
                // A closed receiver stops the sending, but the bytes are still collected for `wait`
                for text in splitter.push(part) {
                    listening = lines.send(OutputLine { stream, text }).is_ok();
                }
            }
        }
        // An unterminated last line is a line too
        if listening && let Some(text) = splitter.finish() {
            let _ = lines.send(OutputLine { stream, text });
        }
        bytes
    }))
}

/// The bytes a drain thread collected (empty when the thread is gone).
fn collect(handle: Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle.and_then(|h| h.join().ok()).unwrap_or_default()
}

/// A running child with its pipes.
struct NativeProcess {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: Option<JoinHandle<Vec<u8>>>,
    stderr: Option<JoinHandle<Vec<u8>>>,
    /// Lines of both streams as the reader threads cut them; dropped by `wait`.
    lines: Option<Receiver<OutputLine>>,
    /// Set once the child has been waited for; a second `wait` repeats it.
    finished: Option<ProcessOutput>,
}

/// Checks `request` and starts it with all three pipes open.
fn start(request: &SpawnRequest) -> PlatformResult<Child> {
    // argv-only: no program, or a NUL anywhere, can never be a command (and is never given to a shell)
    let has_nul = |s: &str| s.contains('\0');
    // The program name must exist and be clean
    if request.program.is_empty() || has_nul(&request.program) {
        // Invalid, never started
        return Err(PlatformError::Invalid("program".to_owned()));
    }
    // A NUL in an argument or environment entry would silently truncate it
    if request.args.iter().any(|a| has_nul(a))
        || request
            .env
            .iter()
            .any(|(k, v)| k.is_empty() || k.contains('=') || has_nul(k) || has_nul(v))
    {
        // The same refusal for the other parts of the request
        return Err(PlatformError::Invalid("argument or environment".to_owned()));
    }
    let mut command = Command::new(&request.program);
    command
        .args(&request.args)
        .envs(request.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // A working folder is optional
    if let Some(cwd) = &request.cwd {
        command.current_dir(cwd);
    }
    configure_tree(&mut command);
    command.spawn().map_err(|e| io_error(&e, &request.program))
}

impl ProcessRunner for NativeProcessRunner {
    #[cfg(unix)]
    fn open_feed(&self) -> PlatformResult<Box<dyn Feed>> {
        Ok(Box::new(super::feed::SocketFeed::open()?))
    }

    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        let mut child = start(&request)?;
        // One channel, one sender per stream: it closes when both reader threads end
        let (sender, lines) = mpsc::channel();
        let stdout = drain(child.stdout.take(), OutputStream::Stdout, sender.clone());
        let stderr = drain(child.stderr.take(), OutputStream::Stderr, sender);
        let stdin = child.stdin.take();
        Ok(Box::new(NativeProcess {
            child,
            stdin,
            stdout,
            stderr,
            lines: Some(lines),
            finished: None,
        }))
    }

    fn spawn_piped(&self, request: SpawnRequest) -> PlatformResult<PipedProcess> {
        let mut child = start(&request)?;
        let missing = || PlatformError::Io("process pipe".to_owned());
        let stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        // Nobody listens to the lines; the bytes are kept for `wait`
        let stderr = drain(child.stderr.take(), OutputStream::Stderr, mpsc::channel().0);
        Ok(PipedProcess {
            stdin: Box::new(stdin),
            stdout: Box::new(stdout),
            control: Box::new(NativeControl {
                id: child.id(),
                running: Mutex::new(Running {
                    child,
                    stderr,
                    finished: None,
                }),
                ended: AtomicBool::new(false),
            }),
        })
    }
}

/// The child behind a [`NativeControl`].
struct Running {
    child: Child,
    stderr: Option<JoinHandle<Vec<u8>>>,
    /// Set once the child has been waited for; a second `wait` repeats it.
    finished: Option<ProcessOutput>,
}

/// Ends a child whose pipes belong to someone else.
struct NativeControl {
    /// Kept outside the lock: `wait` holds the lock for as long as the child runs, and a kill must not wait for it.
    id: u32,
    running: Mutex<Running>,
    /// The child was reaped, so its id may belong to another process by now.
    ended: AtomicBool,
}

impl ProcessControl for NativeControl {
    fn wait(&self) -> PlatformResult<ProcessOutput> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        // A second wait repeats the first answer
        if let Some(done) = &running.finished {
            return Ok(done.clone());
        }
        let status = running.child.wait().map_err(|e| io_error(&e, "process wait"))?;
        self.ended.store(true, Ordering::SeqCst);
        let output = ProcessOutput {
            code: status.code(),
            stdout: Vec::new(),
            stderr: collect(running.stderr.take()),
        };
        running.finished = Some(output.clone());
        Ok(output)
    }

    fn kill_tree(&self) -> PlatformResult<()> {
        // Nothing to kill once the child was reaped
        if self.ended.load(Ordering::SeqCst) {
            return Ok(());
        }
        let killed = kill_id(self.id);
        // Windows: `taskkill` also fails for a process that ended on its own, which is the goal reached. A held lock means
        // a `wait` is running, so the child was still alive
        #[cfg(windows)]
        // The kill failed: see whether there was anything left to kill
        if killed.is_err()
            && let Ok(mut running) = self.running.try_lock()
            && matches!(running.child.try_wait(), Ok(Some(_)))
        {
            // It had ended already
            return Ok(());
        }
        killed
    }
}

impl Drop for NativeControl {
    fn drop(&mut self) {
        // No process outlives its owner, and a killed one is reaped
        let _ = self.kill_tree();
        let _ = self.wait();
    }
}

/// Unix: the child leads a new process group, so its descendants can be signalled together.
#[cfg(unix)]
fn configure_tree(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

/// Windows: no console window for the child.
#[cfg(windows)]
fn configure_tree(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW
    command.creation_flags(0x0800_0000);
}

/// Other targets have no process groups to set up.
#[cfg(not(any(unix, windows)))]
fn configure_tree(_command: &mut Command) {}

impl Process for NativeProcess {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        // Stdin is closed once `wait` has run
        let Some(stdin) = self.stdin.as_mut() else {
            return Err(PlatformError::Invalid("stdin is closed".to_owned()));
        };
        stdin
            .write_all(bytes)
            .and_then(|()| stdin.flush())
            .map_err(|e| io_error(&e, "process stdin"))
    }

    fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        // After `wait` the lines are gone: both streams are closed for the reader
        let Some(lines) = self.lines.as_ref() else {
            return Ok(None);
        };
        // Wait up to `timeout` for the next line of either stream
        match lines.recv_timeout(timeout) {
            Ok(line) => Ok(Some(line)),
            // Still running and quiet
            Err(RecvTimeoutError::Timeout) => Err(PlatformError::TimedOut),
            // Both reader threads ended: the streams are closed
            Err(RecvTimeoutError::Disconnected) => Ok(None),
        }
    }

    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        // A second wait repeats the first answer
        if let Some(done) = &self.finished {
            return Ok(done.clone());
        }
        // Closing stdin lets a child that reads until end of input finish
        self.stdin = None;
        // The reader threads stop splitting lines nobody will read
        self.lines = None;
        let status = self.child.wait().map_err(|e| io_error(&e, "process wait"))?;
        let output = ProcessOutput {
            // A child ended by a signal has no exit code
            code: status.code(),
            stdout: collect(self.stdout.take()),
            stderr: collect(self.stderr.take()),
        };
        self.finished = Some(output.clone());
        Ok(output)
    }

    fn kill_tree(&mut self) -> PlatformResult<()> {
        // Nothing to kill once the child was waited for (its pid may belong to someone else by now)
        if self.finished.is_some() {
            return Ok(());
        }
        kill_group(&mut self.child)
    }
}

/// Unix: SIGKILL to the child's process group; a group that is already gone is fine.
#[cfg(unix)]
fn kill_group(child: &mut Child) -> PlatformResult<()> {
    kill_id(child.id())
}

/// Unix: SIGKILL to the process group led by `id`.
#[cfg(unix)]
pub(super) fn kill_id(id: u32) -> PlatformResult<()> {
    use rustix::io::Errno;
    use rustix::process::{Pid, Signal, kill_process_group};
    // The group id is the child's pid (it leads the group)
    let Some(pid) = i32::try_from(id).ok().and_then(Pid::from_raw) else {
        return Err(PlatformError::Io(format!("kill: {id} is not a process id")));
    };
    // Signal the whole group; the answer says whether anything was left to kill
    match kill_process_group(pid, Signal::KILL) {
        Ok(()) => Ok(()),
        // The group ended in the meantime
        Err(Errno::SRCH) => Ok(()),
        Err(e) => Err(PlatformError::Io(format!("kill: {e}"))),
    }
}

/// Windows: `taskkill /T /F` ends the child and everything it started.
#[cfg(windows)]
fn kill_group(child: &mut Child) -> PlatformResult<()> {
    // taskkill failing (process gone) is fine as long as the child itself is dead after a plain kill
    kill_id(child.id()).or_else(|_| {
        child
            .kill()
            .or_else(ignore_gone)
            .map_err(|e| io_error(&e, "kill"))
    })
}

/// Windows: `taskkill` on the process `id` and everything it started.
#[cfg(windows)]
pub(super) fn kill_id(id: u32) -> PlatformResult<()> {
    let status = Command::new("taskkill")
        .args(["/pid", &id.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| io_error(&e, "taskkill"))?;
    // The exit code says whether the process was found
    if status.success() {
        Ok(())
    } else {
        Err(PlatformError::Io(format!("taskkill: {status}")))
    }
}

/// Other targets: kill the child only.
#[cfg(not(any(unix, windows)))]
fn kill_group(child: &mut Child) -> PlatformResult<()> {
    child
        .kill()
        .or_else(ignore_gone)
        .map_err(|e| io_error(&e, "kill"))
}

/// Other targets cannot kill by id.
#[cfg(not(any(unix, windows)))]
pub(super) fn kill_id(_id: u32) -> PlatformResult<()> {
    Err(PlatformError::Unsupported("process.kill"))
}

/// A child that already ended makes `kill` fail with `InvalidInput`; that is the goal reached.
#[cfg(not(unix))]
fn ignore_gone(error: std::io::Error) -> std::io::Result<()> {
    // `InvalidInput` is what `Child::kill` reports for an exited child
    if error.kind() == std::io::ErrorKind::InvalidInput {
        Ok(())
    } else {
        Err(error)
    }
}
