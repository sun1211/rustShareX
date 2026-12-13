//! Shared rig of the settings tests: the in-memory platform with a flaky file system, a fixed clock and fake
//! ciphers. Not a test file itself.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use sx_contracts::origin::Origin;
use sx_feature_settings::{
    LegacySecretDecryptor, SecretsCipher, Settings, SettingsDeps, SettingsDocs, SettingsState,
};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fs::{DirEntry, FileStat, FileSystem};
use sx_platform::time::Clock;

/// The personal folder of the tests.
pub const PERSONAL: &str = "/test/ShareX";
/// 2024-03-06 00:00 UTC: ISO-style week 10 of the original's naming.
pub const NOW_MS: u64 = 1_709_683_200_000;
/// The parity version the tests run as.
pub const VERSION: &str = "21.0.0";

/// A clock that never moves.
pub struct FixedClock;

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        NOW_MS
    }
    fn utc_offset_minutes(&self) -> i32 {
        0
    }
}

/// A reversible fake: header = password, body = XOR. A wrong password fails like a real AEAD would.
pub struct FakeCipher;

impl SecretsCipher for FakeCipher {
    fn encrypt(&self, password: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = format!("{password}\n").into_bytes();
        out.extend(plain.iter().map(|b| b ^ 0x5a));
        Ok(out)
    }
    fn decrypt(&self, password: &str, blob: &[u8]) -> Result<Vec<u8>, String> {
        let header = format!("{password}\n").into_bytes();
        let body = blob.strip_prefix(header.as_slice()).ok_or("wrong password")?;
        Ok(body.iter().map(|b| b ^ 0x5a).collect())
    }
}

/// Opens the blob `BLOB` as `plain-from-dpapi`; anything else fails.
pub struct FakeDpapi;

impl LegacySecretDecryptor for FakeDpapi {
    fn decrypt(&self, blob: &str) -> Option<String> {
        (blob == "BLOB").then(|| "plain-from-dpapi".to_owned())
    }
}

/// The in-memory file system with switchable failures.
pub struct Flaky {
    inner: Arc<dyn FileSystem>,
    /// `rename` fails (a crash between the temp write and the replace).
    pub fail_rename: AtomicBool,
    /// Every write is refused as a permission error.
    pub deny_write: AtomicBool,
}

impl FileSystem for Flaky {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        self.inner.read(path)
    }
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()> {
        // A switched-on denial turns every write into a permission error.
        if self.deny_write.load(Ordering::SeqCst) {
            // The same error a locked folder gives.
            return Err(PlatformError::Permission("EACCES".into()));
        }
        self.inner.write_atomic(path, bytes, keep_backup)
    }
    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool> {
        self.inner.write_if_absent(path, bytes)
    }
    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        self.inner.append(path, bytes)
    }
    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        self.inner.copy(from, to)
    }
    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        self.inner.list(path)
    }
    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        self.inner.stat(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        // A switched-on failure stops the replace step, like a crash before it.
        if self.fail_rename.load(Ordering::SeqCst) {
            // The temp file stays behind.
            return Err(PlatformError::Io("rename failed".into()));
        }
        self.inner.rename(from, to)
    }
    fn delete(&self, path: &Path) -> PlatformResult<()> {
        self.inner.delete(path)
    }
    fn trash(&self, path: &Path) -> PlatformResult<()> {
        self.inner.trash(path)
    }
    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        self.inner.create_dir_all(path)
    }
    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        self.inner.free_space(path)
    }
}

/// What a test can vary.
#[derive(Clone)]
pub struct Options {
    pub sandbox: bool,
    pub cipher: bool,
    pub dpapi: bool,
    pub candidates: Vec<String>,
    pub personal_config: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            sandbox: false,
            cipher: true,
            dpapi: false,
            candidates: vec!["/home/Documents/ShareX".to_owned()],
            personal_config: Some("/home/Documents/ShareX/PersonalPath.cfg".to_owned()),
        }
    }
}

/// A started kernel with the settings feature.
pub struct Rig {
    pub k: TestKernel,
    pub p: Platform,
    pub flaky: Arc<Flaky>,
}

impl Rig {
    pub fn new() -> Self {
        Self::with(Options::default(), |_| {})
    }

    /// Seeds files through `seed` before the kernel starts.
    pub fn with(options: Options, seed: impl FnOnce(&Platform)) -> Self {
        // The flaky layer wraps the in-memory file system the seed writes to.
        let mut p = fake_platform();
        let flaky = Arc::new(Flaky {
            inner: Arc::clone(&p.fs),
            fail_rename: AtomicBool::new(false),
            deny_write: AtomicBool::new(false),
        });
        seed(&p);
        p.fs = flaky.clone();
        let deps = SettingsDeps {
            fs: Arc::clone(&p.fs),
            secrets: Arc::clone(&p.secure_store),
            policy: Arc::clone(&p.policy),
            clock: Arc::new(FixedClock),
            personal: (!options.sandbox).then(|| PERSONAL.to_owned()),
            os: sx_config::platform::Platform::Macos,
            application_version: VERSION.to_owned(),
            machine_name: "MYPC".to_owned(),
            is_64_bit: true,
            cipher: options
                .cipher
                .then(|| Arc::new(FakeCipher) as Arc<dyn SecretsCipher>),
            legacy_decryptor: options
                .dpapi
                .then(|| Arc::new(FakeDpapi) as Arc<dyn LegacySecretDecryptor>),
            install_candidates: options.candidates,
            personal_config: options.personal_config,
        };
        let k = TestKernel::with(KernelBuilder::new().add(Settings::new(deps)).add(Probe))
            .platform(p.clone())
            .start()
            .unwrap();
        Rig { k, p, flaky }
    }

    /// Dispatches as the UI and waits for everything that follows.
    pub fn ui(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self.k.dispatch_as(Origin::Ui, id, params)?.output;
        self.k.settle().unwrap();
        Ok(out)
    }

    /// Loads and returns the answer.
    pub fn load(&mut self) -> Value {
        self.ui("settings.load", json!({})).unwrap()
    }

    pub fn state(&self) -> SettingsState {
        self.k.view().get::<SettingsState>().unwrap().clone()
    }

    pub fn docs(&self) -> SettingsDocs {
        self.k.view().get::<SettingsDocs>().unwrap().clone()
    }

    /// A member of the in-memory application document, as plain JSON.
    pub fn app_member(&self, key: &str) -> Value {
        let plain = serde_json::to_value(self.docs().application.to_plain()).unwrap();
        plain[key].clone()
    }

    pub fn put(&self, path: &str, text: &str) {
        self.p
            .fs
            .write_atomic(Path::new(path), text.as_bytes(), false)
            .unwrap();
    }

    pub fn read(&self, path: &str) -> Option<String> {
        self.p
            .fs
            .read(Path::new(path))
            .ok()
            .map(|b| String::from_utf8(b).unwrap())
    }

    pub fn exists(&self, path: &str) -> bool {
        self.p.fs.stat(Path::new(path)).is_ok()
    }

    pub fn secret(&self, key: &str) -> Option<String> {
        self.p.secure_store.get(key).unwrap()
    }

    /// Path inside the personal folder.
    pub fn at(name: &str) -> String {
        format!("{PERSONAL}/{name}")
    }
}

/// Stands in for the tasks feature: ends a task, which emits `TaskCompleted`.
struct TaskDone;

impl Command for TaskDone {
    const ID: &'static str = "probe.task_done";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.probe.task_done")
    }
    fn run(ctx: &mut Ctx, _p: Value) -> Result<(), CommandError> {
        ctx.emit(sx_contracts::events::tasks::TaskCompleted {
            task: sx_contracts::ids::TaskId(1),
            ok: true,
        });
        Ok(())
    }
}

struct Probe;

impl Feature for Probe {
    fn id(&self) -> &'static str {
        "probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.command::<TaskDone>()
    }
}
