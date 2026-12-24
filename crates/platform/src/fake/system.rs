//! Fakes for the shell and system traits: launcher, process runner, tray, dialogs, sound, printer, integration,
//! policy, permissions, single instance, updater, clock and random.

use super::{MemoryFileSystem, lock};
use crate::dialogs::{Dialogs, FileDialogOptions};
use crate::error::{PlatformError, PlatformResult};
use crate::fs::FileSystem;
use crate::integration::{Integration, IntegrationKind};
use crate::launcher::Launcher;
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use crate::policy::{PolicyMap, PolicySource};
use crate::print::{PrintSettings, Printer};
use crate::process::{
    LineSplitter, OutputLine, OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest,
};
use crate::single_instance::{ArgsSink, InstanceRole, SingleInstance};
use crate::sound::{Sound, SoundPlayer};
use crate::time::{Clock, Random};
use crate::tray::{Tray, TrayEvent, TrayMenuItem, TraySink};
use crate::updater::{StagedUpdate, Updater};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::image::RgbaImage;

/// One call the launcher received.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchCall {
    /// `open_url`.
    Url(String),
    /// `open_path`.
    Path(PathBuf),
    /// `reveal`.
    Reveal(PathBuf),
}

/// Records every launch; `open_path` and `reveal` fail with `NotFound` for paths not marked as existing.
#[derive(Clone, Default)]
pub struct RecordingLauncher {
    calls: Arc<Mutex<Vec<LaunchCall>>>,
    fs: Option<MemoryFileSystem>,
}

impl RecordingLauncher {
    /// Accepts every path.
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks paths against `fs` the way the OS would.
    pub fn with_fs(fs: MemoryFileSystem) -> Self {
        Self {
            calls: Arc::default(),
            fs: Some(fs),
        }
    }

    /// The calls so far, oldest first.
    pub fn calls(&self) -> Vec<LaunchCall> {
        lock(&self.calls).clone()
    }

    /// Forgets the calls so far (shared by clones).
    pub fn clear(&self) {
        lock(&self.calls).clear();
    }

    fn check_path(&self, path: &Path) -> PlatformResult<()> {
        // Without a file system every path is accepted.
        match &self.fs {
            Some(fs) if !fs.exists(path) => Err(PlatformError::NotFound(path.display().to_string())),
            _ => Ok(()),
        }
    }
}

impl Launcher for RecordingLauncher {
    fn open_url(&self, url: &str) -> PlatformResult<()> {
        // A URL needs a scheme; `mailto:` and the macOS settings panes have no `//`.
        if !(url.contains("://")
            || url.starts_with("mailto:")
            || url.starts_with("x-apple.systempreferences:"))
        {
            // Anything else is refused like the real launcher would
            return Err(PlatformError::Invalid(format!("not a URL: {url}")));
        }
        lock(&self.calls).push(LaunchCall::Url(url.to_owned()));
        Ok(())
    }

    fn open_path(&self, path: &Path) -> PlatformResult<()> {
        self.check_path(path)?;
        lock(&self.calls).push(LaunchCall::Path(path.to_path_buf()));
        Ok(())
    }

    fn reveal(&self, path: &Path) -> PlatformResult<()> {
        self.check_path(path)?;
        lock(&self.calls).push(LaunchCall::Reveal(path.to_path_buf()));
        Ok(())
    }
}

/// A row of the behaviour table of `FakeProcessRunner` (`fixtures/fake-ffmpeg/BEHAVIOUR.md`): which spawn it
/// answers and what the process then does.
#[derive(Clone, Debug, Default)]
pub struct ProcessRule {
    /// The program name (last path part) must equal this; `None` matches any.
    pub program: Option<String>,
    /// Some argument must equal this; `None` matches any.
    pub arg: Option<String>,
    /// What the process prints and its exit code.
    pub output: ProcessOutput,
    /// Written to the last argument (the output file) through the runner's file system.
    pub writes_last_arg: Option<Vec<u8>>,
}

#[derive(Default)]
struct RunnerState {
    rules: Vec<ProcessRule>,
    spawned: Vec<SpawnRequest>,
    stdin: Vec<(usize, Vec<u8>)>,
    killed: Vec<usize>,
}

/// A process runner that answers from a behaviour table and records every spawn.
#[derive(Clone, Default)]
pub struct FakeProcessRunner {
    state: Arc<Mutex<RunnerState>>,
    fs: Option<MemoryFileSystem>,
}

impl FakeProcessRunner {
    /// A runner with no rules: every program is `NotFound`.
    pub fn new() -> Self {
        Self::default()
    }

    /// A runner whose `writes_last_arg` rules write into `fs`.
    pub fn with_fs(fs: MemoryFileSystem) -> Self {
        Self {
            state: Arc::default(),
            fs: Some(fs),
        }
    }

    /// Adds a rule; the first matching rule answers.
    pub fn rule(&self, rule: ProcessRule) {
        lock(&self.state).rules.push(rule);
    }

    /// Every spawn request, oldest first.
    pub fn spawned(&self) -> Vec<SpawnRequest> {
        lock(&self.state).spawned.clone()
    }

    /// Bytes written to the standard input of the process with this spawn index.
    pub fn stdin_of(&self, index: usize) -> Vec<u8> {
        let s = lock(&self.state);
        s.stdin
            .iter()
            .filter(|(i, _)| *i == index)
            .flat_map(|(_, b)| b.clone())
            .collect()
    }

    /// Spawn indexes that were killed.
    pub fn killed(&self) -> Vec<usize> {
        lock(&self.state).killed.clone()
    }
}

struct FakeProcess {
    index: usize,
    output: ProcessOutput,
    /// Lines `next_line` has not handed out yet (stdout first, then stderr).
    lines: VecDeque<OutputLine>,
    state: Arc<Mutex<RunnerState>>,
    killed: bool,
}

impl Process for FakeProcess {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        lock(&self.state).stdin.push((self.index, bytes.to_vec()));
        Ok(())
    }

    fn next_line(&mut self, _timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        // A killed process prints nothing more
        if self.killed {
            self.lines.clear();
        }
        // The scripted output is already complete, so a wait never times out: a line or the end
        Ok(self.lines.pop_front())
    }

    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        // A killed process has no exit code.
        let mut out = self.output.clone();
        // A killed process has no exit code.
        if self.killed {
            out.code = None;
        }
        Ok(out)
    }

    fn kill_tree(&mut self) -> PlatformResult<()> {
        self.killed = true;
        lock(&self.state).killed.push(self.index);
        Ok(())
    }
}

impl ProcessRunner for FakeProcessRunner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        // Argv-only: an empty program or one with NUL cannot be started.
        if request.program.is_empty() || request.program.contains('\0') {
            return Err(PlatformError::Invalid("bad program".into()));
        }
        let name = request
            .program
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_owned();
        let mut s = lock(&self.state);
        let rule = s
            .rules
            .iter()
            .find(|r| {
                r.program.as_ref().is_none_or(|p| *p == name)
                    && r.arg.as_ref().is_none_or(|a| request.args.contains(a))
            })
            .cloned()
            .ok_or_else(|| PlatformError::NotFound(request.program.clone()))?;
        // The rule may produce the output file named by the last argument.
        if let (Some(bytes), Some(fs), Some(last)) = (&rule.writes_last_arg, &self.fs, request.args.last()) {
            fs.write_atomic(Path::new(last), bytes, false)?;
        }
        let index = s.spawned.len();
        s.spawned.push(request);
        // The lines of both scripted streams, in the order a reader would see them here
        let mut lines = VecDeque::new();
        // Stdout is queued before stderr; each stream is split on its own
        for (stream, bytes) in [
            (OutputStream::Stdout, &rule.output.stdout),
            (OutputStream::Stderr, &rule.output.stderr),
        ] {
            let mut splitter = LineSplitter::default();
            // Every completed line, then the unterminated tail
            for text in splitter.push(bytes).into_iter().chain(splitter.finish()) {
                lines.push_back(OutputLine { stream, text });
            }
        }
        Ok(Box::new(FakeProcess {
            index,
            output: rule.output,
            lines,
            state: self.state.clone(),
            killed: false,
        }))
    }
}

#[derive(Default)]
struct TrayState {
    visible: bool,
    tooltip: String,
    menu: Vec<TrayMenuItem>,
    menu_shown: u32,
}

/// A tray that remembers its state and lets a test click it.
#[derive(Clone, Default)]
pub struct RecordingTray {
    state: Arc<Mutex<TrayState>>,
    sink: Arc<Mutex<Option<TraySink>>>,
}

impl RecordingTray {
    /// A hidden tray with no menu.
    pub fn new() -> Self {
        Self::default()
    }

    /// True while the icon is shown.
    pub fn visible(&self) -> bool {
        lock(&self.state).visible
    }

    /// The hover text.
    pub fn tooltip(&self) -> String {
        lock(&self.state).tooltip.clone()
    }

    /// The current menu.
    pub fn menu(&self) -> Vec<TrayMenuItem> {
        lock(&self.state).menu.clone()
    }

    /// How many times the app asked to pop the menu up.
    pub fn menu_shown(&self) -> u32 {
        lock(&self.state).menu_shown
    }

    /// Simulates a user action; false when nobody listens.
    pub fn send(&self, event: TrayEvent) -> bool {
        // No sink means nobody saw the click.
        match lock(&self.sink).as_ref() {
            Some(sink) => {
                sink(event);
                true
            }
            None => false,
        }
    }
}

impl Tray for RecordingTray {
    fn set_visible(&self, visible: bool) -> PlatformResult<()> {
        lock(&self.state).visible = visible;
        Ok(())
    }

    fn set_tooltip(&self, text: &str) -> PlatformResult<()> {
        lock(&self.state).tooltip = text.to_owned();
        Ok(())
    }

    fn set_menu(&self, items: Vec<TrayMenuItem>) -> PlatformResult<()> {
        lock(&self.state).menu = items;
        Ok(())
    }

    fn set_sink(&self, sink: TraySink) -> PlatformResult<()> {
        *lock(&self.sink) = Some(sink);
        Ok(())
    }

    fn show_menu(&self) -> PlatformResult<()> {
        // Counted, so a test sees how many times the app asked
        lock(&self.state).menu_shown += 1;
        Ok(())
    }
}

#[derive(Default)]
struct DialogState {
    files: VecDeque<Vec<PathBuf>>,
    saves: VecDeque<Option<PathBuf>>,
    folders: VecDeque<Option<PathBuf>>,
    colors: VecDeque<Option<[u8; 4]>>,
    shown: Vec<FileDialogOptions>,
}

/// Dialogs that answer from scripts. An empty script means the user cancelled.
#[derive(Clone, Default)]
pub struct ScriptedDialogs {
    state: Arc<Mutex<DialogState>>,
}

impl ScriptedDialogs {
    /// No answers scripted.
    pub fn new() -> Self {
        Self::default()
    }

    /// The next `open_files` answer.
    pub fn answer_open(&self, files: Vec<PathBuf>) {
        lock(&self.state).files.push_back(files);
    }

    /// The next `save_file` answer.
    pub fn answer_save(&self, path: Option<PathBuf>) {
        lock(&self.state).saves.push_back(path);
    }

    /// The next `pick_folder` answer.
    pub fn answer_folder(&self, path: Option<PathBuf>) {
        lock(&self.state).folders.push_back(path);
    }

    /// The next `pick_color` answer.
    pub fn answer_color(&self, color: Option<[u8; 4]>) {
        lock(&self.state).colors.push_back(color);
    }

    /// The options of every dialog shown, oldest first.
    pub fn shown(&self) -> Vec<FileDialogOptions> {
        lock(&self.state).shown.clone()
    }

    /// Forgets every scripted answer and every shown dialog (a test reset).
    pub fn clear(&self) {
        *lock(&self.state) = DialogState::default();
    }
}

impl Dialogs for ScriptedDialogs {
    fn open_files(&self, options: &FileDialogOptions) -> PlatformResult<Vec<PathBuf>> {
        let mut s = lock(&self.state);
        s.shown.push(options.clone());
        Ok(s.files.pop_front().unwrap_or_default())
    }

    fn save_file(&self, options: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        let mut s = lock(&self.state);
        s.shown.push(options.clone());
        Ok(s.saves.pop_front().flatten())
    }

    fn pick_folder(&self, options: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        let mut s = lock(&self.state);
        s.shown.push(options.clone());
        Ok(s.folders.pop_front().flatten())
    }

    fn pick_color(&self, _initial: [u8; 4]) -> PlatformResult<Option<[u8; 4]>> {
        Ok(lock(&self.state).colors.pop_front().flatten())
    }
}

/// Records every sound; built-ins other than the shipped names are `NotFound`.
#[derive(Clone, Default)]
pub struct RecordingSoundPlayer {
    played: Arc<Mutex<Vec<Sound>>>,
    fs: Option<MemoryFileSystem>,
}

impl RecordingSoundPlayer {
    /// Nothing played yet; custom files are accepted without a check.
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks custom sound files against `fs`.
    pub fn with_fs(fs: MemoryFileSystem) -> Self {
        Self {
            played: Arc::default(),
            fs: Some(fs),
        }
    }

    /// The sounds played, oldest first.
    pub fn played(&self) -> Vec<Sound> {
        lock(&self.played).clone()
    }

    /// Forgets the sounds played so far (shared by clones).
    pub fn clear(&self) {
        lock(&self.played).clear();
    }
}

impl SoundPlayer for RecordingSoundPlayer {
    fn play(&self, sound: &Sound) -> PlatformResult<()> {
        // Only the shipped built-in names exist.
        if let Sound::Builtin(name) = sound
            && !["capture", "taskCompleted", "actionCompleted", "error"].contains(&name.as_str())
        {
            // An unknown built-in sound.
            return Err(PlatformError::NotFound(name.clone()));
        }
        // A custom file must exist when a file system is attached.
        if let (Sound::File(path), Some(fs)) = (sound, &self.fs)
            && !fs.exists(path)
        {
            // A missing custom sound file.
            return Err(PlatformError::NotFound(path.display().to_string()));
        }
        lock(&self.played).push(sound.clone());
        Ok(())
    }
}

/// Records print jobs.
#[derive(Clone, Default)]
pub struct RecordingPrinter {
    jobs: Arc<Mutex<Vec<(u32, u32, PrintSettings)>>>,
}

impl RecordingPrinter {
    /// Nothing printed yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// `(width, height, settings)` of each job.
    pub fn jobs(&self) -> Vec<(u32, u32, PrintSettings)> {
        lock(&self.jobs).clone()
    }

    /// Forgets every recorded job (a test reset).
    pub fn clear(&self) {
        lock(&self.jobs).clear();
    }
}

impl Printer for RecordingPrinter {
    fn print(&self, image: &RgbaImage, settings: &PrintSettings) -> PlatformResult<()> {
        // Nothing to print, or nothing to print it on.
        if settings.copies == 0 || image.width == 0 || image.height == 0 {
            return Err(PlatformError::Invalid("empty print job".into()));
        }
        lock(&self.jobs).push((image.width, image.height, settings.clone()));
        Ok(())
    }
}

/// Integration switches kept in memory.
#[derive(Clone, Default)]
pub struct FakeIntegration {
    on: Arc<Mutex<BTreeMap<IntegrationKind, bool>>>,
}

impl FakeIntegration {
    /// Everything off.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Integration for FakeIntegration {
    fn set_enabled(&self, kind: IntegrationKind, enabled: bool) -> PlatformResult<()> {
        lock(&self.on).insert(kind, enabled);
        Ok(())
    }

    fn is_enabled(&self, kind: IntegrationKind) -> PlatformResult<bool> {
        Ok(lock(&self.on).get(&kind).copied().unwrap_or(false))
    }
}

/// Policies a test sets.
#[derive(Clone, Default)]
pub struct FakePolicySource {
    policies: Arc<Mutex<PolicyMap>>,
}

impl FakePolicySource {
    /// No policies.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets one policy.
    pub fn set(&self, name: &str, value: serde_json::Value) {
        lock(&self.policies).insert(name.to_owned(), value);
    }
}

impl PolicySource for FakePolicySource {
    fn read(&self) -> PlatformResult<PolicyMap> {
        Ok(lock(&self.policies).clone())
    }
}

/// Permissions a test sets; `request` turns `NotDetermined` into the scripted answer.
#[derive(Clone, Default)]
pub struct FakePermissions {
    status: Arc<Mutex<BTreeMap<PermissionKind, PermissionStatus>>>,
    on_request: Arc<Mutex<BTreeMap<PermissionKind, PermissionStatus>>>,
    unreadable: Arc<Mutex<BTreeSet<PermissionKind>>>,
}

impl FakePermissions {
    /// Every permission `NotDetermined`, and a request grants it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the current status.
    pub fn set(&self, kind: PermissionKind, status: PermissionStatus) {
        lock(&self.unreadable).remove(&kind);
        lock(&self.status).insert(kind, status);
    }

    /// Makes reading `kind` fail, as an OS that cannot tell (the checklist then says "unknown"), until it is set again.
    pub fn fail_reads(&self, kind: PermissionKind) {
        lock(&self.unreadable).insert(kind);
    }

    /// Neither of the permissions that let an app listen to the mouse is granted.
    pub fn hides_clicks(&self) -> bool {
        let status = lock(&self.status);
        [PermissionKind::Accessibility, PermissionKind::InputMonitoring]
            .iter()
            .all(|kind| status.get(kind) != Some(&PermissionStatus::Granted))
    }

    /// Sets what the user answers when asked.
    pub fn answer_request(&self, kind: PermissionKind, status: PermissionStatus) {
        lock(&self.on_request).insert(kind, status);
    }
}

impl PermissionInspector for FakePermissions {
    fn status(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        // A permission the test made unreadable has no answer
        if lock(&self.unreadable).contains(&kind) {
            return Err(PlatformError::Unsupported("reading this permission"));
        }
        Ok(lock(&self.status)
            .get(&kind)
            .copied()
            .unwrap_or(PermissionStatus::NotDetermined))
    }

    fn request(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        let current = self.status(kind)?;
        // Only an undecided permission prompts.
        if current != PermissionStatus::NotDetermined {
            return Ok(current);
        }
        let answer = lock(&self.on_request)
            .get(&kind)
            .copied()
            .unwrap_or(PermissionStatus::Granted);
        lock(&self.status).insert(kind, answer);
        Ok(answer)
    }
}

#[derive(Default)]
struct InstanceShared {
    primary_held: bool,
    receiver: Option<ArgsSink>,
}

/// One "machine": clones are different processes sharing the lock. Use [`FakeSingleInstance::process`] to make
/// another process.
#[derive(Clone, Default)]
pub struct FakeSingleInstance {
    shared: Arc<Mutex<InstanceShared>>,
    holds: Arc<Mutex<bool>>,
}

impl FakeSingleInstance {
    /// A machine with no instance running.
    pub fn new() -> Self {
        Self::default()
    }

    /// Another process on the same machine.
    pub fn process(&self) -> Self {
        Self {
            shared: self.shared.clone(),
            holds: Arc::default(),
        }
    }
}

impl SingleInstance for FakeSingleInstance {
    fn acquire(&self) -> PlatformResult<InstanceRole> {
        let mut shared = lock(&self.shared);
        // The first caller owns the lock; everyone after is secondary.
        if shared.primary_held {
            return Ok(InstanceRole::Secondary);
        }
        shared.primary_held = true;
        *lock(&self.holds) = true;
        Ok(InstanceRole::Primary)
    }

    fn forward(&self, args: Vec<String>) -> PlatformResult<()> {
        let shared = lock(&self.shared);
        // With no primary or no receiver there is nobody to tell.
        match (&shared.receiver, shared.primary_held) {
            (Some(sink), true) => {
                sink(args);
                Ok(())
            }
            _ => Err(PlatformError::NotFound("primary instance".into())),
        }
    }

    fn set_receiver(&self, sink: ArgsSink) -> PlatformResult<()> {
        // Only the lock holder may receive.
        if !*lock(&self.holds) {
            return Err(PlatformError::Invalid("not the primary instance".into()));
        }
        lock(&self.shared).receiver = Some(sink);
        Ok(())
    }

    fn release(&self) -> PlatformResult<()> {
        let mut holds = lock(&self.holds);
        // Releasing without holding is a no-op, so callers can release unconditionally.
        if *holds {
            let mut shared = lock(&self.shared);
            shared.primary_held = false;
            shared.receiver = None;
            *holds = false;
        }
        Ok(())
    }
}

/// An updater whose "download" is the content a test sets for each URL.
#[derive(Clone, Default)]
pub struct FakeUpdater {
    downloads: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    staged: Arc<Mutex<Option<StagedUpdate>>>,
    applied: Arc<Mutex<bool>>,
}

impl FakeUpdater {
    /// No downloads known.
    pub fn new() -> Self {
        Self::default()
    }

    /// What `url` downloads as.
    pub fn serve(&self, url: &str, bytes: &[u8]) {
        lock(&self.downloads).insert(url.to_owned(), bytes.to_vec());
    }

    /// True once `apply_on_quit` was called with something staged.
    pub fn apply_requested(&self) -> bool {
        *lock(&self.applied)
    }
}

/// A small, dependency-free stand-in digest for the fake: the hex of the byte sum and length. Real SHA-256 is the
/// hasher library's job; the fake only needs mismatches to be detected.
pub fn fake_digest(bytes: &[u8]) -> String {
    let sum: u64 = bytes.iter().map(|b| u64::from(*b)).sum();
    format!("{sum:016x}{:016x}", bytes.len())
}

impl Updater for FakeUpdater {
    fn stage(&self, version: &str, url: &str, sha256: &str) -> PlatformResult<StagedUpdate> {
        let bytes = lock(&self.downloads)
            .get(url)
            .cloned()
            .ok_or_else(|| PlatformError::NotFound(url.to_owned()))?;
        // A wrong digest stages nothing.
        if fake_digest(&bytes) != sha256 {
            return Err(PlatformError::Invalid("digest mismatch".into()));
        }
        let update = StagedUpdate {
            version: version.to_owned(),
            path: PathBuf::from(format!("/staged/{version}.pkg")),
        };
        *lock(&self.staged) = Some(update.clone());
        Ok(update)
    }

    fn pending(&self) -> PlatformResult<Option<StagedUpdate>> {
        Ok(lock(&self.staged).clone())
    }

    fn apply_on_quit(&self) -> PlatformResult<()> {
        // Nothing staged, nothing to apply.
        if lock(&self.staged).is_none() {
            return Err(PlatformError::NotFound("staged update".into()));
        }
        *lock(&self.applied) = true;
        Ok(())
    }
}

/// A clock a test sets and advances.
#[derive(Clone, Debug, Default)]
pub struct FakeClock {
    ms: Arc<AtomicU64>,
    offset: i32,
}

impl FakeClock {
    /// A clock at `ms` since the epoch with a UTC offset in minutes.
    pub fn new(ms: u64, offset_minutes: i32) -> Self {
        Self {
            ms: Arc::new(AtomicU64::new(ms)),
            offset: offset_minutes,
        }
    }

    /// Moves time forward.
    pub fn advance_ms(&self, by: u64) {
        self.ms.fetch_add(by, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.ms.load(Ordering::SeqCst)
    }

    fn utc_offset_minutes(&self) -> i32 {
        self.offset
    }
}

/// A repeatable byte stream (xorshift64*), so tests that need "random" names are deterministic.
#[derive(Clone, Debug)]
pub struct SeededRandom {
    state: Arc<AtomicU64>,
}

impl SeededRandom {
    /// A stream from `seed`; the same seed gives the same bytes.
    pub fn new(seed: u64) -> Self {
        // A zero state would stay zero.
        Self {
            state: Arc::new(AtomicU64::new(seed.max(1))),
        }
    }

    fn next(&self) -> u64 {
        // xorshift64* step on the shared state.
        let mut x = self.state.load(Ordering::SeqCst);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state.store(x, Ordering::SeqCst);
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

impl Random for SeededRandom {
    fn fill(&self, buf: &mut [u8]) {
        // Eight bytes per step.
        for chunk in buf.chunks_mut(8) {
            let word = self.next().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
    }
}
