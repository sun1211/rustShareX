//! Hash checker: the streaming core (progress throttled to 200 ms, stop gives nothing) and the window's state machine
//! (one file or two files compared). Files and the clock are injected; nothing touches the OS.
//!
//! Original: `ShareX.HelpersLib HashChecker.cs`, `ShareX.Tools HashCheckerViewModel.cs`.
//! Ported from: `$TS packages/core/src/features/tools/hash/hash-checker.ts`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use md5::Md5;
use sha1::Sha1;
use sha2::{Digest as _, Sha256, Sha384, Sha512};
use sx_http_codec::base64::to_hex;
use sx_http_codec::crc32::Crc32;

/// Original: `HashType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashType {
    /// CRC-32.
    Crc32,
    /// MD5.
    Md5,
    /// SHA-1.
    Sha1,
    /// SHA-256.
    Sha256,
    /// SHA-384.
    Sha384,
    /// SHA-512.
    Sha512,
}

/// The algorithms in the order of the window's list, with their display names.
pub const HASH_ALGORITHMS: [(HashType, &str); 6] = [
    (HashType::Crc32, "CRC-32"),
    (HashType::Md5, "MD5"),
    (HashType::Sha1, "SHA-1"),
    (HashType::Sha256, "SHA-256"),
    (HashType::Sha384, "SHA-384"),
    (HashType::Sha512, "SHA-512"),
];

/// The window opens on SHA-256.
pub const DEFAULT_HASH_TYPE: HashType = HashType::Sha256;

/// Original: progress is reported at most every 200 ms while reading.
pub const PROGRESS_INTERVAL_MS: u64 = 200;

/// A digest being fed chunk by chunk.
enum Incremental {
    Crc(Box<Crc32>),
    Md5(Md5),
    Sha1(Sha1),
    Sha256(Sha256),
    Sha384(Sha384),
    Sha512(Sha512),
}

impl Incremental {
    /// A fresh digest of the type.
    fn new(t: HashType) -> Self {
        // One state per algorithm
        match t {
            HashType::Crc32 => Self::Crc(Box::new(Crc32::new())),
            HashType::Md5 => Self::Md5(Md5::new()),
            HashType::Sha1 => Self::Sha1(Sha1::new()),
            HashType::Sha256 => Self::Sha256(Sha256::new()),
            HashType::Sha384 => Self::Sha384(Sha384::new()),
            HashType::Sha512 => Self::Sha512(Sha512::new()),
        }
    }

    /// Feeds one chunk.
    fn update(&mut self, chunk: &[u8]) {
        match self {
            Self::Crc(h) => h.update(chunk),
            Self::Md5(h) => h.update(chunk),
            Self::Sha1(h) => h.update(chunk),
            Self::Sha256(h) => h.update(chunk),
            Self::Sha384(h) => h.update(chunk),
            Self::Sha512(h) => h.update(chunk),
        }
    }

    /// The digest as raw bytes (CRC-32 big-endian, which is its hex form).
    fn finish(self) -> Vec<u8> {
        match self {
            Self::Crc(h) => h.value().to_be_bytes().to_vec(),
            Self::Md5(h) => h.finalize().to_vec(),
            Self::Sha1(h) => h.finalize().to_vec(),
            Self::Sha256(h) => h.finalize().to_vec(),
            Self::Sha384(h) => h.finalize().to_vec(),
            Self::Sha512(h) => h.finalize().to_vec(),
        }
    }
}

/// The digest of one buffer as raw bytes.
pub fn digest_bytes(t: HashType, data: &[u8]) -> Vec<u8> {
    let mut h = Incremental::new(t);
    h.update(data);
    h.finish()
}

/// A shared stop request, read between chunks.
#[derive(Clone, Debug, Default)]
pub struct StopFlag(Arc<AtomicBool>);

impl StopFlag {
    /// A flag that is not set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the running check to stop.
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Clears the request (a new check starts clean).
    pub fn reset(&self) {
        self.0.store(false, Ordering::SeqCst);
    }

    /// Whether a stop was requested.
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// One open file, read chunk by chunk.
pub trait HashFile {
    /// Total size in bytes.
    fn size(&self) -> u64;
    /// The next chunk, `Ok(None)` at the end, `Err(message)` when the read fails.
    fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, String>;
}

/// Opens files for hashing (supplied by the platform adapter).
pub trait HashFileSource {
    /// `None` when the file does not exist (original: `File.Exists`).
    fn open(&self, path: &str) -> Option<Box<dyn HashFile>>;
}

/// `HashChecker.HashCheckThread` with its read errors visible: `Ok(Some(lower-case hex))`, `Ok(None)` for a missing
/// file or a stop (a stop reports 0 first), `Err` for a failed read.
pub fn try_check_file_hash(
    files: &dyn HashFileSource,
    now: &dyn Fn() -> u64,
    path: &str,
    t: HashType,
    on_progress: &mut dyn FnMut(f64),
    stop: &StopFlag,
) -> Result<Option<String>, String> {
    // 1. Nothing to hash: no path, or the file does not exist
    if path.is_empty() {
        return Ok(None);
    }
    // A missing file has no hash
    let Some(mut file) = files.open(path) else {
        // Nothing to read
        return Ok(None);
    };
    let size = file.size();
    let mut digest = Incremental::new(t);
    let mut total_read: u64 = 0;
    let mut last_report = now();
    // 2. Read chunk by chunk; stop and progress are decided between chunks
    while let Some(chunk) = file.next_chunk()? {
        // A stop request ends the stream; the digest is discarded
        if stop.is_set() {
            on_progress(0.0);
            return Ok(None);
        }
        total_read += chunk.len() as u64;
        digest.update(&chunk);
        let t_now = now();
        // Throttle: report at most every 200 ms so a fast disk does not flood the UI
        if t_now.saturating_sub(last_report) > PROGRESS_INTERVAL_MS {
            // An empty file counts as done
            let percent = if size == 0 {
                100.0
            } else {
                total_read as f64 / size as f64 * 100.0
            };
            on_progress(percent);
            last_report = t_now;
        }
    }
    // 3. A stop that arrived with the last chunk still counts as a stop
    if stop.is_set() {
        on_progress(0.0);
        return Ok(None);
    }
    on_progress(100.0);
    Ok(Some(to_hex(&digest.finish())))
}

/// `try_check_file_hash` where a read failure also gives no hash.
pub fn check_file_hash(
    files: &dyn HashFileSource,
    now: &dyn Fn() -> u64,
    path: &str,
    t: HashType,
    on_progress: &mut dyn FnMut(f64),
    stop: &StopFlag,
) -> Option<String> {
    try_check_file_hash(files, now, path, t, on_progress, stop)
        .ok()
        .flatten()
}

/// The original's localized status strings (`HashCheckerViewModel_*`); the UI looks the key up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashStatusKey {
    /// `HashCheckerViewModel_Calculating_hash`.
    CalculatingHash,
    /// `HashCheckerViewModel_Calculating_second_hash`.
    CalculatingSecondHash,
    /// `HashCheckerViewModel_Files_different_hashes`.
    FilesDifferentHashes,
    /// `HashCheckerViewModel_Files_matching_hashes`.
    FilesMatchingHashes,
    /// `HashCheckerViewModel_Hash_check_stopped`.
    HashCheckStopped,
    /// `HashCheckerViewModel_Hash_complete`.
    HashComplete,
    /// `HashCheckerViewModel_Hash_failed`.
    HashFailed,
    /// `HashCheckerViewModel_Select_existing_file`.
    SelectExistingFile,
    /// `HashCheckerViewModel_Select_two_existing_files`.
    SelectTwoExistingFiles,
    /// `HashCheckerViewModel_Stopping_hash`.
    StoppingHash,
    /// `HashCheckerViewModel_Unable_calculate_file_hash`.
    UnableCalculateFileHash,
    /// `HashCheckerViewModel_Unable_calculate_second_hash`.
    UnableCalculateSecondHash,
}

/// A status line: the string key and an optional argument (the failure message).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HashStatus {
    /// Which string to show.
    pub key: HashStatusKey,
    /// Its argument, if any.
    pub arg: Option<String>,
}

impl HashStatus {
    /// A status without an argument.
    fn of(key: HashStatusKey) -> Self {
        Self { key, arg: None }
    }
}

/// What the hash window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct HashCheckState {
    /// The first file.
    pub first_file_path: String,
    /// The second file (compare mode).
    pub second_file_path: String,
    /// Whether two files are compared.
    pub compare_two_files: bool,
    /// The selected algorithm.
    pub algorithm: HashType,
    /// Upper-case hex of the first file.
    pub result_hash: String,
    /// Upper-case hex of the second file, or the hash the user typed.
    pub target_hash: String,
    /// Whether a check is running.
    pub is_working: bool,
    /// 0..100.
    pub progress: f64,
    /// The latest status line.
    pub status: Option<HashStatus>,
}

impl HashCheckState {
    /// The window's initial state.
    pub fn new(file_path: &str) -> Self {
        Self {
            first_file_path: file_path.to_owned(),
            second_file_path: String::new(),
            compare_two_files: false,
            algorithm: DEFAULT_HASH_TYPE,
            result_hash: String::new(),
            target_hash: String::new(),
            is_working: false,
            progress: 0.0,
            status: None,
        }
    }
}

/// Original: `HasComparison`: both hashes are filled.
pub fn has_comparison(s: &HashCheckState) -> bool {
    !s.result_hash.trim().is_empty() && !s.target_hash.trim().is_empty()
}

/// Original: `HashesMatch`: trimmed, case-insensitive.
pub fn hashes_match(s: &HashCheckState) -> bool {
    has_comparison(s) && s.result_hash.to_uppercase() == s.target_hash.trim().to_uppercase()
}

/// Original: `HashesDiffer`.
pub fn hashes_differ(s: &HashCheckState) -> bool {
    has_comparison(s) && !hashes_match(s)
}

/// A subscriber of state changes.
pub type HashListener = Box<dyn FnMut(&HashCheckState)>;

/// Original: `HashCheckerViewModel`.
pub struct HashCheckSession {
    files: Box<dyn HashFileSource>,
    now: Box<dyn Fn() -> u64>,
    state: HashCheckState,
    listeners: Vec<HashListener>,
    stop: StopFlag,
}

/// Tells every subscriber the state.
fn notify(state: &HashCheckState, listeners: &mut [HashListener]) {
    for l in listeners.iter_mut() {
        l(state);
    }
}

impl HashCheckSession {
    /// A session over the file source and a millisecond clock.
    pub fn new(files: Box<dyn HashFileSource>, now: Box<dyn Fn() -> u64>, initial_path: &str) -> Self {
        Self {
            files,
            now,
            state: HashCheckState::new(initial_path),
            listeners: Vec::new(),
            stop: StopFlag::new(),
        }
    }

    /// The current state.
    pub fn state(&self) -> &HashCheckState {
        &self.state
    }

    /// Calls `listener` after every state change.
    pub fn subscribe(&mut self, listener: HashListener) {
        self.listeners.push(listener);
    }

    /// The flag `stop` raises, for a caller that stops from another place.
    pub fn stop_flag(&self) -> StopFlag {
        self.stop.clone()
    }

    /// Applies a change and tells the subscribers.
    fn publish(&mut self, change: impl FnOnce(&mut HashCheckState)) {
        change(&mut self.state);
        notify(&self.state, &mut self.listeners);
    }

    /// File edits are ignored while a check runs (original: `IsIdle` gates browse and drop).
    pub fn set_first_file(&mut self, path: &str) {
        if !self.state.is_working {
            self.publish(|s| s.first_file_path = path.to_owned());
        }
    }

    /// The second file; ignored while a check runs.
    pub fn set_second_file(&mut self, path: &str) {
        if !self.state.is_working {
            self.publish(|s| s.second_file_path = path.to_owned());
        }
    }

    /// Switches between one file and two files.
    pub fn set_compare_two_files(&mut self, value: bool) {
        self.publish(|s| s.compare_two_files = value);
    }

    /// Selects the algorithm.
    pub fn set_algorithm(&mut self, t: HashType) {
        self.publish(|s| s.algorithm = t);
    }

    /// The typed hash to compare against.
    pub fn set_target_hash(&mut self, text: &str) {
        self.publish(|s| s.target_hash = text.to_owned());
    }

    /// Whether the needed files exist (the second only when comparing).
    fn files_ready(&self) -> bool {
        let exists = |p: &str| self.files.open(p).is_some();
        exists(&self.state.first_file_path)
            && (!self.state.compare_two_files || exists(&self.state.second_file_path))
    }

    /// Original: `CanCheck`.
    pub fn can_check(&self) -> bool {
        !self.state.is_working && self.files_ready()
    }

    /// Hashes one file with the selected algorithm, publishing progress. `Ok(None)` is a stop or an unreadable file.
    fn run(&mut self, second: bool) -> Result<Option<String>, String> {
        let Self {
            files,
            now,
            state,
            listeners,
            stop,
        } = self;
        // The file to hash depends on which of the two is meant
        let path = if second {
            state.second_file_path.clone()
        } else {
            state.first_file_path.clone()
        };
        let algorithm = state.algorithm;
        let mut on_progress = |p: f64| {
            state.progress = p.clamp(0.0, 100.0);
            notify(state, listeners);
        };
        let hash = try_check_file_hash(
            files.as_ref(),
            now.as_ref(),
            &path,
            algorithm,
            &mut on_progress,
            stop,
        )?;
        // An empty hash counts as a failure
        Ok(hash.filter(|h| !h.trim().is_empty()))
    }

    /// Original: `CheckAsync`. Runs to the end; a stop comes from the `stop_flag`.
    pub fn check(&mut self) {
        // 1. Ignore a second click while a check is running
        if self.state.is_working {
            return;
        }
        // 2. Both files must exist; otherwise say which are needed
        if !self.files_ready() {
            let key = if self.state.compare_two_files {
                HashStatusKey::SelectTwoExistingFiles
            } else {
                HashStatusKey::SelectExistingFile
            };
            self.publish(|s| s.status = Some(HashStatus::of(key)));
            // Nothing is hashed
            return;
        }
        // 3. Enter the working state and clear the previous result
        self.stop.reset();
        self.publish(|s| {
            s.is_working = true;
            s.progress = 0.0;
            s.result_hash.clear();
            // Only compare mode owns the target box
            if s.compare_two_files {
                s.target_hash.clear();
            }
            s.status = Some(HashStatus::of(HashStatusKey::CalculatingHash));
        });
        // 4. Hash both files; any read error ends in the failed state
        let outcome = self.check_files();
        // A read failure ends in the failed state
        if let Err(message) = outcome {
            self.publish(|s| {
                s.progress = 0.0;
                s.status = Some(HashStatus {
                    key: HashStatusKey::HashFailed,
                    arg: Some(message),
                });
            });
        }
        // 5. Always leave the working state
        self.publish(|s| s.is_working = false);
    }

    /// The hashing steps of `check`; the error is a read failure message.
    fn check_files(&mut self) -> Result<(), String> {
        // 1. The first file; no hash means stopped or unreadable
        // No hash: stopped by the user, or unreadable
        let Some(first) = self.run(false)? else {
            // The stop flag tells the two apart
            let key = if self.stop.is_set() {
                HashStatusKey::HashCheckStopped
            } else {
                HashStatusKey::UnableCalculateFileHash
            };
            self.publish(|s| s.status = Some(HashStatus::of(key)));
            // Nothing more to do
            return Ok(());
        };
        self.publish(|s| s.result_hash = first.to_uppercase());
        // 2. Compare mode: the second file with the same algorithm, progress restarts
        if self.state.compare_two_files {
            self.publish(|s| {
                s.progress = 0.0;
                s.status = Some(HashStatus::of(HashStatusKey::CalculatingSecondHash));
            });
            // Same for the second file
            let Some(second) = self.run(true)? else {
                // Stopped or unreadable
                let key = if self.stop.is_set() {
                    HashStatusKey::HashCheckStopped
                } else {
                    HashStatusKey::UnableCalculateSecondHash
                };
                self.publish(|s| s.status = Some(HashStatus::of(key)));
                // Nothing more to do
                return Ok(());
            };
            self.publish(|s| s.target_hash = second.to_uppercase());
        }
        // 3. Finished without a stop: match/mismatch in compare mode, plain completion otherwise
        if !self.stop.is_set() {
            let key = if !self.state.compare_two_files {
                HashStatusKey::HashComplete
            } else if hashes_match(&self.state) {
                HashStatusKey::FilesMatchingHashes
            } else {
                HashStatusKey::FilesDifferentHashes
            };
            self.publish(|s| {
                s.progress = 100.0;
                s.status = Some(HashStatus::of(key));
            });
        }
        Ok(())
    }

    /// Original: stop button. Only a running check can be stopped.
    pub fn stop(&mut self) {
        // Only a running check can be stopped
        if !self.state.is_working {
            // Idle: nothing to stop
            return;
        }
        self.publish(|s| s.status = Some(HashStatus::of(HashStatusKey::StoppingHash)));
        self.stop.request();
    }

    /// Original: `StartAutomaticallyAsync` (opened from the shell with a file path).
    pub fn start_automatically(&mut self) {
        // Only an existing file starts on its own
        if self.files.open(&self.state.first_file_path).is_some() {
            self.check();
        }
    }
}
