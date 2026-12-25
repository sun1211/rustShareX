//! `SingleInstance`: one running app; later launches forward their argv to it over a local socket.
//!
//! Original: `SingleInstanceManager` / `ApplicationInstanceManager` (a named pipe in the original).
//! Ported from: `$TS apps/desktop/src/main/single-instance.ts` and the RS3 spike (`interprocess` local socket,
//! argv as one JSON line, an `ok` acknowledgement, a stale socket after `kill -9` is recovered). The primary owns a
//! listener; every forward is delivered to the receiver before `forward` returns, so argv arrive in order.

use super::io_error;
use crate::error::{PlatformError, PlatformResult};
use crate::single_instance::{ArgsSink, InstanceRole, SingleInstance};
use interprocess::local_socket::traits::{Listener as _, Stream as _};
use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, Listener, ListenerNonblockingMode, ListenerOptions, Name, Stream,
    ToFsName, ToNsName,
};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

/// The longest forwarded line accepted (a command line, not a file transfer).
const MAX_LINE_BYTES: u64 = 1024 * 1024;
/// How long `forward` waits for the primary's acknowledgement.
const ACK_TIMEOUT: Duration = Duration::from_secs(5);
/// The pause after a failed accept (out of file handles, an aborted connection), so a persistent error is not a busy loop.
/// A healthy primary never reaches it: the accept sleeps in the kernel until a peer connects.
const ACCEPT_ERROR_BACKOFF: Duration = Duration::from_millis(250);

/// How long a connection may wait for a primary that is busy. On Windows the name of a primary that has just ended can outlive it for
/// a moment, and nobody accepts there any more.
#[cfg(windows)]
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
/// How often a name without an owner is tried again: Windows frees it with its last handle.
const TAKE_OVER_TRIES: u32 = 5;
/// The pause between two of these tries.
const TAKE_OVER_PAUSE: Duration = Duration::from_millis(50);

type SharedSink = Arc<Mutex<Option<Arc<dyn Fn(Vec<String>) + Send + Sync>>>>;

/// What the primary keeps while it runs.
struct Primary {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Test only: the OS handle of the accept thread, set by that thread when it starts.
    #[cfg(all(test, target_os = "macos"))]
    accept_port: Arc<std::sync::atomic::AtomicU32>,
}

/// Test only: the CPU time of the accept thread, read from the OS, so a test can tell whether the thread wakes while nothing
/// connects.
#[cfg(all(test, target_os = "macos"))]
#[allow(unsafe_code)]
pub(super) mod accept_cpu {
    /// `time_value_t`: seconds and microseconds.
    #[repr(C)]
    struct TimeValue {
        seconds: i32,
        microseconds: i32,
    }

    /// `thread_basic_info` of `<mach/thread_info.h>` (10 integers, `THREAD_BASIC_INFO_COUNT`).
    #[repr(C)]
    struct ThreadBasicInfo {
        user_time: TimeValue,
        system_time: TimeValue,
        cpu_usage: i32,
        policy: i32,
        run_state: i32,
        flags: i32,
        suspend_count: i32,
        sleep_time: i32,
    }

    /// `THREAD_BASIC_INFO` flavour number.
    const THREAD_BASIC_INFO: i32 = 3;
    /// Size of `ThreadBasicInfo` in integers.
    const THREAD_BASIC_INFO_COUNT: u32 = 10;

    unsafe extern "C" {
        /// The OS handle of the calling thread.
        fn mach_thread_self() -> u32;
        /// Reads `flavor` of `thread` into `info` (`count` integers in, integers written out).
        fn thread_info(thread: u32, flavor: i32, info: *mut i32, count: *mut u32) -> i32;
    }

    /// The OS handle of the calling thread.
    pub fn this_thread() -> u32 {
        // SAFETY: a plain call with no arguments that returns a port name for the calling thread.
        unsafe { mach_thread_self() }
    }

    /// User plus system CPU time of `thread` in microseconds; `None` when the OS refuses.
    pub fn cpu_micros(thread: u32) -> Option<u64> {
        let mut info = ThreadBasicInfo {
            user_time: TimeValue {
                seconds: 0,
                microseconds: 0,
            },
            system_time: TimeValue {
                seconds: 0,
                microseconds: 0,
            },
            cpu_usage: 0,
            policy: 0,
            run_state: 0,
            flags: 0,
            suspend_count: 0,
            sleep_time: 0,
        };
        let mut count = THREAD_BASIC_INFO_COUNT;
        // SAFETY: `info` is a `repr(C)` struct of exactly `THREAD_BASIC_INFO_COUNT` integers, which is what the flavour writes.
        let status = unsafe {
            thread_info(
                thread,
                THREAD_BASIC_INFO,
                (&mut info as *mut ThreadBasicInfo).cast(),
                &mut count,
            )
        };
        // Zero is KERN_SUCCESS
        if status != 0 {
            return None;
        }
        let micros = |t: &TimeValue| {
            u64::try_from(t.seconds).unwrap_or(0) * 1_000_000 + u64::try_from(t.microseconds).unwrap_or(0)
        };
        Some(micros(&info.user_time) + micros(&info.system_time))
    }
}

#[derive(Default)]
struct State {
    /// `Some` while this value is the primary instance.
    primary: Option<Primary>,
    /// True after an `acquire` that lost to a primary.
    secondary: bool,
}

/// The single-instance lock of one app id.
pub struct NativeSingleInstance {
    socket: PathBuf,
    id: String,
    state: Mutex<State>,
    sink: SharedSink,
    /// Argv that arrived before a receiver was set; delivered when it is.
    pending: Arc<Mutex<Vec<Vec<String>>>>,
}

/// A poisoned lock still holds consistent data here (plain assignments), so it is used as is.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the listener failed because the name has an owner. Windows says "access denied" when the first instance of a pipe exists.
fn is_taken(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::AddrInUse
        || (cfg!(windows) && error.kind() == io::ErrorKind::PermissionDenied)
}

impl NativeSingleInstance {
    /// `dir` is a folder only this user can write (the socket file lives there on Unix; Windows uses a pipe name
    /// derived from `id`). `id` names the app (`sharex`).
    pub fn new(dir: &Path, id: &str) -> Self {
        Self {
            socket: dir.join(format!("{id}.sock")),
            id: id.to_owned(),
            state: Mutex::default(),
            sink: Arc::default(),
            pending: Arc::default(),
        }
    }

    /// The local-socket name: a file path on Unix, a named pipe on Windows.
    fn name(&self) -> io::Result<Name<'static>> {
        // Unix sockets are files, so the name is the path
        if cfg!(unix) {
            self.socket.clone().to_fs_name::<GenericFilePath>()
        } else {
            format!("sx-{}", self.id).to_ns_name::<GenericNamespaced>()
        }
    }

    /// Connects to the primary. A Unix socket without a listener refuses at once.
    #[cfg(not(windows))]
    pub(super) fn connect(&self) -> io::Result<Stream> {
        Stream::connect(self.name()?)
    }

    /// Connects to the primary. The plain connect of the library waits for a pipe without any limit.
    #[cfg(windows)]
    pub(super) fn connect(&self) -> io::Result<Stream> {
        use interprocess::ConnectWaitMode;
        use interprocess::os::windows::named_pipe::{DuplexPipeStream, pipe_mode::Bytes};
        // The same name as in `name`, as a full path
        let path = format!(r"\\.\pipe\sx-{}", self.id);
        DuplexPipeStream::<Bytes>::connect_by_path_with_wait_mode(
            path.as_str(),
            ConnectWaitMode::Timeout(CONNECT_TIMEOUT),
        )
        .map(|pipe| {
            Stream::from(interprocess::os::windows::named_pipe::local_socket::Stream::from(
                pipe,
            ))
        })
    }

    /// Makes the socket folder private to this user (Unix) before the socket appears in it.
    fn prepare_dir(&self) -> PlatformResult<()> {
        // Only a Unix socket lives in a folder
        let Some(dir) = self.socket.parent().filter(|_| cfg!(unix)) else {
            return Ok(());
        };
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(dir).map_err(|e| io_error(&e, "socket folder"))
    }

    /// True when a primary answers on the socket.
    fn primary_answers(&self) -> bool {
        // A connection means a live primary
        match self.connect() {
            // The probe connection sends nothing; the primary's handler sees an empty line and ignores it
            Ok(stream) => {
                drop(stream);
                true
            }
            Err(_) => false,
        }
    }

    /// Creates the listener, recovering a stale socket left by a crashed primary.
    fn listen(&self) -> PlatformResult<Option<Listener>> {
        let create = || {
            ListenerOptions::new()
                .name(self.name()?)
                // The accept blocks in the kernel until a peer connects: no polling thread, no wake-ups while idle
                .nonblocking(ListenerNonblockingMode::Neither)
                .create_sync()
        };
        // Free name: this instance is primary; taken name: see below
        match create() {
            Ok(listener) => Ok(Some(listener)),
            Err(e) if is_taken(&e) => {
                // A live primary owns the name: this instance is secondary
                if self.primary_answers() {
                    return Ok(None);
                }
                // Nobody answers: on Unix the file is a leftover of a killed primary; on Windows the pipe is about to go
                let _ = std::fs::remove_file(&self.socket);
                // The last answer counts
                let mut last = create();
                // Once is enough on Unix
                let more_tries = if cfg!(windows) { TAKE_OVER_TRIES } else { 0 };
                // Until the name is free or the tries are used up
                for _ in 0..more_tries {
                    // Free, or another failure
                    if !last.as_ref().is_err_and(is_taken) {
                        break;
                    }
                    // Another starting instance was faster
                    if self.primary_answers() {
                        return Ok(None);
                    }
                    std::thread::sleep(TAKE_OVER_PAUSE);
                    last = create();
                }
                // The name is ours, or somebody else has it
                match last {
                    Ok(listener) => Ok(Some(listener)),
                    // Lost a race against another starting instance
                    Err(e) if e.kind() == io::ErrorKind::AddrInUse => Ok(None),
                    Err(e) => Err(io_error(&e, "single instance socket")),
                }
            }
            Err(e) => Err(io_error(&e, "single instance socket")),
        }
    }
}

/// Reads one JSON line of argv from `stream`, hands it to the receiver (or keeps it), and acknowledges.
fn serve(stream: Stream, sink: SharedSink, pending: Arc<Mutex<Vec<Vec<String>>>>) {
    // macOS and BSD hand the listener's non-blocking flag to accepted sockets: a read before the peer wrote would fail at
    // once and the handler would hang up on a peer that is only slow (the flaky "Broken pipe" of `forward`)
    if stream.set_nonblocking(false).is_err() {
        // A socket that cannot be made blocking cannot be served reliably
        return;
    }
    let mut line = String::new();
    // The read is capped so a peer cannot make the primary buffer without limit
    let read = BufReader::new((&stream).take(MAX_LINE_BYTES)).read_line(&mut line);
    // A probe (empty read) or a broken peer carries no argv
    if !matches!(read, Ok(n) if n > 0) {
        return;
    }
    // Anything that is not a JSON array of strings is refused without an acknowledgement
    let Ok(args) = serde_json::from_str::<Vec<String>>(line.trim_end()) else {
        return;
    };
    // The sink is cloned out of the lock so it may call back into this type
    let receiver = lock(&sink).clone();
    // Delivered now, or kept until a receiver is set
    match receiver {
        Some(receive) => receive(args),
        None => lock(&pending).push(args),
    }
    let _ = (&stream).write_all(b"ok\n");
}

impl NativeSingleInstance {
    /// Test only: the CPU time the accept thread has used so far, in microseconds.
    #[cfg(all(test, target_os = "macos"))]
    pub(super) fn accept_thread_cpu_micros(&self) -> Option<u64> {
        let port = lock(&self.state)
            .primary
            .as_ref()?
            .accept_port
            .load(Ordering::SeqCst);
        // The thread stores its handle when it starts; before that there is nothing to read
        if port == 0 {
            return None;
        }
        accept_cpu::cpu_micros(port)
    }
}

impl SingleInstance for NativeSingleInstance {
    fn acquire(&self) -> PlatformResult<InstanceRole> {
        let mut state = lock(&self.state);
        // Acquiring twice keeps the role
        if state.primary.is_some() {
            return Ok(InstanceRole::Primary);
        }
        self.prepare_dir()?;
        // No listener means a live primary exists
        let Some(listener) = self.listen()? else {
            state.secondary = true;
            // The caller forwards its argv to the primary
            return Ok(InstanceRole::Secondary);
        };
        state.secondary = false;
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, sink, pending) = (stop.clone(), self.sink.clone(), self.pending.clone());
        #[cfg(all(test, target_os = "macos"))]
        let accept_port = Arc::new(std::sync::atomic::AtomicU32::new(0));
        #[cfg(all(test, target_os = "macos"))]
        let thread_port = accept_port.clone();
        // The accept loop blocks until a peer connects; `release` sets the flag and then connects once itself to wake it. Each
        // peer is served on its own thread
        let thread = std::thread::spawn(move || {
            // The test reads this thread's CPU time through its OS handle
            #[cfg(all(test, target_os = "macos"))]
            thread_port.store(accept_cpu::this_thread(), Ordering::SeqCst);
            // Runs until the stop flag is set; the listener (and its socket file) drops with the loop
            loop {
                // A peer is served; a failed accept waits a moment and tries again
                match listener.accept() {
                    Ok(stream) => {
                        // The flag is set before `release` connects, so this connection is the stop, not a launch
                        if flag.load(Ordering::SeqCst) {
                            break;
                        }
                        let (sink, pending) = (sink.clone(), pending.clone());
                        std::thread::spawn(move || serve(stream, sink, pending));
                    }
                    Err(_) => {
                        // A stop while the accept was failing ends the loop too
                        if flag.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(ACCEPT_ERROR_BACKOFF);
                    }
                }
            }
        });
        state.primary = Some(Primary {
            stop,
            thread: Some(thread),
            #[cfg(all(test, target_os = "macos"))]
            accept_port,
        });
        Ok(InstanceRole::Primary)
    }

    fn forward(&self, args: Vec<String>) -> PlatformResult<()> {
        // The primary itself never forwards to itself through the socket
        if lock(&self.state).primary.is_some() {
            return Err(PlatformError::Invalid("this instance is the primary".to_owned()));
        }
        let stream = self
            .connect()
            .map_err(|_| PlatformError::NotFound("primary instance".to_owned()))?;
        let mut line = serde_json::to_string(&args).map_err(|e| PlatformError::Invalid(e.to_string()))?;
        line.push('\n');
        (&stream)
            .write_all(line.as_bytes())
            .map_err(|e| io_error(&e, "forward"))?;
        // The acknowledgement is read on a helper thread so a stuck primary cannot hang the caller
        let (done, answer) = mpsc::channel();
        std::thread::spawn(move || {
            let mut ack = String::new();
            let read = BufReader::new(&stream).read_line(&mut ack);
            let _ = done.send(read.map(|_| ack));
        });
        // Only an `ok` line is success
        match answer.recv_timeout(ACK_TIMEOUT) {
            Ok(Ok(ack)) if ack.trim_end() == "ok" => Ok(()),
            Ok(_) => Err(PlatformError::Io(
                "the primary instance did not accept the arguments".to_owned(),
            )),
            Err(_) => Err(PlatformError::Io(
                "the primary instance did not answer".to_owned(),
            )),
        }
    }

    fn set_receiver(&self, sink: ArgsSink) -> PlatformResult<()> {
        // Only the primary receives
        if lock(&self.state).primary.is_none() {
            return Err(PlatformError::Invalid(
                "only the primary instance receives".to_owned(),
            ));
        }
        let sink: Arc<dyn Fn(Vec<String>) + Send + Sync> = Arc::from(sink);
        *lock(&self.sink) = Some(sink.clone());
        // Argv that came in before the receiver existed are delivered now, in order
        let waiting: Vec<Vec<String>> = std::mem::take(&mut *lock(&self.pending));
        // Delivery order is arrival order
        for args in waiting {
            sink(args);
        }
        Ok(())
    }

    fn release(&self) -> PlatformResult<()> {
        let mut state = lock(&self.state);
        state.secondary = false;
        // Releasing twice (or without having acquired) is fine
        let Some(mut primary) = state.primary.take() else {
            return Ok(());
        };
        primary.stop.store(true, Ordering::SeqCst);
        // The accept is blocked in the kernel: one connection of our own wakes it, and the loop sees the flag and ends
        // The connection stays open until the loop has seen it: Windows does not hand out one that is already closed
        let wake = self.connect();
        // Joining makes the socket file gone when this returns; a thread that could not be woken is left to end with the process
        if let Some(thread) = primary.thread.take().filter(|_| wake.is_ok()) {
            let _ = thread.join();
        }
        *lock(&self.sink) = None;
        Ok(())
    }
}

impl Drop for NativeSingleInstance {
    fn drop(&mut self) {
        // A dropped primary frees the name like an explicit release
        let _ = self.release();
    }
}
