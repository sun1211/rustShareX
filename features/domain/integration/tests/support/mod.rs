//! Shared fakes of the integration tests: a stateful `reg.exe`, a login item and a shortcut writer.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use sx_feature_integration::{
    Adapter, IntegrationState, LoginItem, Os, OsEnv, RegistryRunner, ShortcutWriter,
};
use sx_platform::fake::MemoryFileSystem;

/// A `reg.exe` that keeps its keys: add creates, delete removes, query fails for a missing key.
#[derive(Default)]
pub struct FakeReg {
    pub keys: Mutex<BTreeSet<String>>,
    pub calls: Mutex<Vec<String>>,
}

impl RegistryRunner for FakeReg {
    fn run(&self, args: &[String]) -> i32 {
        self.calls.lock().unwrap().push(args.join(" "));
        let verb = args.first().map(String::as_str);
        let key = args.get(1).cloned().unwrap_or_default();
        let mut keys = self.keys.lock().unwrap();
        // Add creates the key, delete removes it, query fails for a missing key.
        match verb {
            Some("add") => {
                keys.insert(key);
                0
            }
            Some("delete") => {
                keys.remove(&key);
                0
            }
            Some("query") => i32::from(!keys.contains(&key)),
            _ => 2,
        }
    }
}

/// A login item with a settable state.
pub struct FakeLogin(pub Mutex<IntegrationState>);

impl LoginItem for FakeLogin {
    fn state(&self) -> IntegrationState {
        *self.0.lock().unwrap()
    }
    fn set(&self, on: bool) {
        // The state follows the switch.
        *self.0.lock().unwrap() = if on {
            IntegrationState::Enabled
        } else {
            IntegrationState::Disabled
        };
    }
}

/// A shortcut writer that writes a `.lnk` stand-in into the memory files, or refuses.
pub struct FakeShortcut {
    pub fs: MemoryFileSystem,
    pub works: bool,
}

impl ShortcutWriter for FakeShortcut {
    fn write(&self, path: &str, _target: &str) -> bool {
        // A refusing writer leaves no file behind.
        if self.works {
            self.fs.seed(std::path::Path::new(path), b"lnk");
        }
        self.works
    }
}

/// Everything one OS test needs.
pub struct Setup {
    pub adapters: std::collections::BTreeMap<sx_feature_integration::IntegrationId, Box<dyn Adapter>>,
    pub fs: MemoryFileSystem,
    pub reg: Arc<FakeReg>,
}

/// The Windows or the Unix flavour of a path.
fn pick(windows: bool, win: &str, unix: &str) -> String {
    // One of the two spellings.
    if windows { win } else { unix }.to_owned()
}

/// The adapters of `os` over memory files and the fakes above.
pub fn setup(os: Os, shortcuts: bool) -> Setup {
    let fs = MemoryFileSystem::new();
    let reg = Arc::new(FakeReg::default());
    // Windows paths use drive letters and backslashes, the others a Unix layout.
    let windows = os == Os::Windows;
    let env = OsEnv {
        os,
        // Each path below follows the same split.
        exe: pick(windows, "C:\\ShareX\\ShareX.exe", "/opt/sharex/sharex"),
        host_exe: pick(windows, "C:\\ShareX\\host.exe", "/opt/sharex/host"),
        home: pick(windows, "C:\\Users\\u", "/home/u"),
        data_folder: pick(windows, "C:\\Data", "/data"),
        fs: Arc::new(fs.clone()),
        registry: reg.clone(),
        login: Arc::new(FakeLogin(Mutex::new(IntegrationState::Disabled))),
        send_to_folder: windows.then(|| "C:\\SendTo".to_owned()),
        shortcut: Some(Arc::new(FakeShortcut {
            fs: fs.clone(),
            works: shortcuts,
        })),
    };
    Setup {
        adapters: sx_feature_integration::create_os_adapters(&env),
        fs,
        reg,
    }
}

/// Reads a memory file as text.
pub fn text(fs: &MemoryFileSystem, path: &str) -> String {
    use sx_platform::fs::FileSystem;
    String::from_utf8(fs.read(std::path::Path::new(path)).unwrap()).unwrap()
}
