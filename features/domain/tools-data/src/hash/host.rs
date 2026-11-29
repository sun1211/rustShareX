//! The hash checker host (original `HashCheckerViewModel`, run off the UI thread): a session lives on a worker
//! thread, the window edits it through short calls and reads the state it publishes. A long file never blocks a frame.
//! Ported from: `$TS apps/desktop/src/main/hash-checker-host.ts`.

use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_tools_data::hash::{HashCheckSession, HashCheckState, HashStatus, HashStatusKey, HashType, StopFlag};

/// Builds a session for an initial path; called on the worker thread (a session is not `Send`).
pub type SessionFactory = Arc<dyn Fn(&str) -> HashCheckSession + Send + Sync>;

/// What wakes the UI after a change.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// One job of the worker: a change of the session, and a signal when it is applied.
type Job = (Box<dyn FnOnce(&mut Session) + Send>, Option<Sender<()>>);

/// The session and what the worker needs to rebuild it.
struct Session {
    session: HashCheckSession,
    factory: SessionFactory,
    shared: Arc<Shared>,
}

/// State the window reads and the host writes.
struct Shared {
    state: Mutex<HashCheckState>,
    stop: Mutex<StopFlag>,
    waker: Mutex<Option<Waker>>,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// Wakes the UI, when it is attached.
    fn wake(&self) {
        let waker = lock(&self.waker).clone();
        // A detached host (tests) has nobody to wake
        if let Some(wake) = waker {
            wake();
        }
    }
}

/// Builds a session whose every change is copied into the shared state.
fn build(factory: &SessionFactory, path: &str, shared: &Arc<Shared>) -> HashCheckSession {
    // The steps below run in order in `build`
    let mut session = factory(path);
    let target = shared.clone();
    session.subscribe(Box::new(move |s| {
        *lock(&target.state) = s.clone();
        target.wake();
    }));
    *lock(&shared.state) = session.state().clone();
    *lock(&shared.stop) = session.stop_flag();
    session
}

/// The hash checker of the host.
#[derive(Clone)]
pub struct HashHost {
    shared: Arc<Shared>,
    jobs: Sender<Job>,
}

impl HashHost {
    /// A host whose sessions come from `factory`, opened on `initial` (an empty path is a blank window).
    pub fn new(factory: SessionFactory, initial: &str) -> Self {
        let (jobs, queue) = channel::<Job>();
        let shared = Arc::new(Shared {
            state: Mutex::new(HashCheckState::new(initial)),
            stop: Mutex::new(StopFlag::new()),
            waker: Mutex::new(None),
        });
        let worker = shared.clone();
        let (ready, started) = channel();
        let initial = initial.to_owned();
        // The worker owns the session until the host and its clones are gone
        std::thread::spawn(move || {
            let session = build(&factory, &initial, &worker);
            let mut owner = Session {
                session,
                factory,
                shared: worker,
            };
            // The window may use the host from now on
            ready.send(()).ok();
            // Jobs run in order; a closed queue ends the thread
            for (job, done) in queue {
                job(&mut owner);
                // A blocking caller waits for this signal
                if let Some(done) = done {
                    done.send(()).ok();
                }
            }
        });
        started.recv().ok();
        Self { shared, jobs }
    }

    /// Sets what wakes the UI after a change.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.shared.waker) = Some(waker);
    }

    /// The state to draw.
    pub fn state(&self) -> HashCheckState {
        lock(&self.shared.state).clone()
    }

    /// Runs `job` on the worker and waits until it is applied (edits are short).
    fn call(&self, job: impl FnOnce(&mut Session) + Send + 'static) {
        let (done, wait) = channel();
        // A gone worker has nothing to apply
        if self.jobs.send((Box::new(job), Some(done))).is_ok() {
            wait.recv().ok();
        }
    }

    /// Runs `job` on the worker without waiting (a long check).
    fn post(&self, job: impl FnOnce(&mut Session) + Send + 'static) {
        self.jobs.send((Box::new(job), None)).ok();
    }

    /// Opens a fresh session on `path`; an existing file starts at once when `auto` is set.
    pub fn reset(&self, path: &str, auto: bool) {
        let path = path.to_owned();
        let job = move |s: &mut Session| {
            s.session = build(&s.factory, &path, &s.shared);
            // A file from the shell is checked on arrival
            if auto {
                s.session.start_automatically();
            }
        };
        // Starting on arrival can take long; a plain reset is awaited
        if auto {
            self.post(job);
        } else {
            self.call(job);
        }
    }

    /// The first file.
    pub fn set_first_file(&self, path: &str) {
        let path = path.to_owned();
        self.call(move |s| s.session.set_first_file(&path));
    }

    /// The second file.
    pub fn set_second_file(&self, path: &str) {
        let path = path.to_owned();
        self.call(move |s| s.session.set_second_file(&path));
    }

    /// Compare two files instead of one file and a typed hash.
    pub fn set_compare_two_files(&self, value: bool) {
        self.call(move |s| s.session.set_compare_two_files(value));
    }

    /// The algorithm.
    pub fn set_algorithm(&self, algorithm: HashType) {
        self.call(move |s| s.session.set_algorithm(algorithm));
    }

    /// The typed hash to compare against.
    pub fn set_target_hash(&self, text: &str) {
        let text = text.to_owned();
        self.call(move |s| s.session.set_target_hash(&text));
    }

    /// Starts the check on the worker; the window sees the working state at once.
    pub fn check(&self) {
        // The window locks its inputs before the worker publishes the first progress
        lock(&self.shared.state).is_working = true;
        self.post(|s| s.session.check());
    }

    /// Stops a running check.
    pub fn stop(&self) {
        let mut state = lock(&self.shared.state);
        // Only a running check can be stopped
        if !state.is_working {
            return;
        }
        state.status = Some(HashStatus {
            key: HashStatusKey::StoppingHash,
            arg: None,
        });
        drop(state);
        lock(&self.shared.stop).request();
        self.shared.wake();
    }
}
