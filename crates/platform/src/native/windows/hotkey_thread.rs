//! The hotkey manager of Windows on a thread of its own.
//!
//! `RegisterHotKey` belongs to the thread of the window it names, and the presses arrive as messages of that thread. The rest of the
//! app calls from any thread, so one thread owns the manager, runs the message loop and does what the others ask.

use super::support::os_error;
use global_hotkey::GlobalHotKeyManager;
use global_hotkey::hotkey::HotKey;
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP,
};

/// What a call answers.
type Answer = Result<(), global_hotkey::Error>;

/// Something to do with the manager on its thread.
type Job = Box<dyn FnOnce(&GlobalHotKeyManager) + Send>;

thread_local! {
    /// The manager, on the thread that owns it.
    static MANAGER: RefCell<Option<GlobalHotKeyManager>> = const { RefCell::new(None) };
}

/// The manager for the rest of the app: the same calls, from any thread.
pub struct HotKeyThread {
    /// The way to the thread; `None` ends it.
    jobs: Mutex<Option<Sender<Job>>>,
    /// The number of the thread, to wake it.
    id: u32,
    thread: Option<JoinHandle<()>>,
}

/// The error for a thread that is not there.
fn gone(what: &str) -> global_hotkey::Error {
    global_hotkey::Error::FailedToRegister(what.to_owned())
}

/// Does every job that waits; `false` when the app has let go of the thread.
fn do_jobs(jobs: &Receiver<Job>) -> bool {
    // Until none is left
    loop {
        // Run what waits, then tell whether the owner still exists
        match jobs.try_recv() {
            Ok(job) => MANAGER.with_borrow(|manager| {
                // Always there while the thread runs
                if let Some(manager) = manager {
                    job(manager);
                }
            }),
            // All done, back to the message loop
            Err(TryRecvError::Empty) => return true,
            // The owner is gone, the thread ends
            Err(TryRecvError::Disconnected) => return false,
        }
    }
}

/// The body of the thread: creates the manager, says how that went, then serves messages and jobs.
fn run(ready: &Sender<Result<u32, global_hotkey::Error>>, jobs: &Receiver<Job>) {
    let mut message = MSG::default();
    // SAFETY: `message` is valid; the call creates the queue the wake-up is posted to
    let _ = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
    // Windows refused the window of the manager
    match GlobalHotKeyManager::new() {
        Ok(manager) => MANAGER.set(Some(manager)),
        Err(error) => {
            let _ = ready.send(Err(error));
            // The caller reports why
            return;
        }
    }
    // SAFETY: the call has no arguments
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    // WM_QUIT (0) and an error (-1) end the wait
    // SAFETY: `message` is valid for the call
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: `message` was filled above; a press goes to the window of the manager
        unsafe { DispatchMessageW(&raw const message) };
        // Any message may be the wake-up: one posted while a dialog ran its own loop is lost, its job is not
        if !do_jobs(jobs) {
            break;
        }
    }
    // The window goes with its thread
    MANAGER.set(None);
}

impl HotKeyThread {
    /// Starts the thread and waits for its manager.
    pub fn new() -> Result<Self, global_hotkey::Error> {
        let (sender, jobs) = channel();
        let (ready, answer) = channel();
        let thread = std::thread::Builder::new()
            .name("sx-hotkeys".to_owned())
            .spawn(move || run(&ready, &jobs))
            .map_err(global_hotkey::Error::OsError)?;
        // No answer means the thread died first
        let id = answer
            .recv()
            .map_err(|_| gone("the hotkey thread ended before it was ready"))??;
        Ok(Self {
            jobs: Mutex::new(Some(sender)),
            id,
            thread: Some(thread),
        })
    }

    /// Wakes the thread to look at its jobs.
    fn wake(&self) -> windows::core::Result<()> {
        // SAFETY: the message carries nothing; a number that is no thread any more is refused
        unsafe { PostThreadMessageW(self.id, WM_APP, WPARAM(0), LPARAM(0)) }
    }

    /// Does `call` on the thread and waits for its answer.
    fn ask(&self, call: impl FnOnce(&GlobalHotKeyManager) -> Answer + Send + 'static) -> Answer {
        // SAFETY: the call has no arguments
        let own = unsafe { GetCurrentThreadId() } == self.id;
        // A press may call back into the hotkeys: waiting for oneself would never end
        if own {
            return MANAGER.with_borrow(|manager| {
                manager
                    .as_ref()
                    .map_or_else(|| Err(gone("the hotkeys are gone")), call)
            });
        }
        let (reply, answer) = channel();
        let job: Job = Box::new(move |manager| {
            let _ = reply.send(call(manager));
        });
        let sent = self
            .jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok());
        // The thread has ended
        if !sent {
            return Err(gone("the hotkey thread has ended"));
        }
        self.wake()
            .map_err(|e| gone(&os_error("the hotkey thread", &e).to_string()))?;
        answer.recv().map_err(|_| gone("the hotkey thread has ended"))?
    }

    /// Registers `hotkey`.
    pub fn register(&self, hotkey: HotKey) -> Answer {
        self.ask(move |manager| manager.register(hotkey))
    }

    /// Gives `hotkey` back.
    pub fn unregister(&self, hotkey: HotKey) -> Answer {
        self.ask(move |manager| manager.unregister(hotkey))
    }
}

impl Drop for HotKeyThread {
    fn drop(&mut self) {
        // Without a sender the next message ends the loop
        *self.jobs.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let _ = self.wake();
        // The hotkeys are free again once the window is gone
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
