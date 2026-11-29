//! The macOS adapters that need only files: the LaunchAgent login item (Original: `StartupManager`; F-INT-08, MAC-24).
//!
//! Ported from: `$TS apps/desktop/src/main/login-item.ts`, macOS branch. The login item is a per-user LaunchAgent
//! plist in `~/Library/LaunchAgents`, written through the `FileSystem` trait, so it runs the same over memory files
//! (unit tests) and the real ones. `launchd` reads the folder at the next login; no `launchctl` call is made here.

use crate::adapters::{LoginItem, RegistryRunner};
use crate::model::{IntegrationState, Os, STARTUP_ARGUMENTS};
use crate::os::OsEnv;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_platform::fs::FileSystem;

/// The agent label, also the file stem.
pub const LOGIN_LABEL: &str = "com.getsharex.sharex";

/// Escapes the characters XML text cannot hold.
fn xml_escape(text: &str) -> String {
    // `&` first so the other replacements are not escaped twice.
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The agent plist that starts `exe` with `-silent` at login.
pub fn launch_agent_plist(exe: &str) -> String {
    // One `<string>` per argument, the executable first.
    let mut args = format!("\t\t<string>{}</string>\n", xml_escape(exe));
    // The silent flags follow.
    for arg in STARTUP_ARGUMENTS {
        args.push_str(&format!("\t\t<string>{}</string>\n", xml_escape(arg)));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\t<key>Label</key>\n\t<string>{LOGIN_LABEL}</string>\n\
         \t<key>ProgramArguments</key>\n\t<array>\n{args}\t</array>\n\
         \t<key>RunAtLoad</key>\n\t<true/>\n</dict>\n</plist>\n"
    )
}

/// The login item as a LaunchAgent file in the user's home folder.
pub struct LaunchAgentLoginItem {
    fs: Arc<dyn FileSystem>,
    path: PathBuf,
    exe: String,
}

impl LaunchAgentLoginItem {
    /// A login item that starts `exe`, with its agent under `home`.
    pub fn new(fs: Arc<dyn FileSystem>, home: &str, exe: &str) -> Self {
        Self {
            fs,
            path: Path::new(home)
                .join("Library")
                .join("LaunchAgents")
                .join(format!("{LOGIN_LABEL}.plist")),
            exe: exe.to_owned(),
        }
    }
}

impl LoginItem for LaunchAgentLoginItem {
    fn state(&self) -> IntegrationState {
        // No readable agent: not registered.
        let Ok(bytes) = self.fs.read(&self.path) else {
            return IntegrationState::Disabled;
        };
        let text = String::from_utf8_lossy(&bytes);
        // An agent for another executable (the app moved) is not this app's item and gets rewritten.
        let starts_this_app = text.contains(&format!("<string>{}</string>", xml_escape(&self.exe)));
        // Only the exact executable counts.
        if !starts_this_app {
            // Another path: off, so a rewrite points the agent at this app.
            return IntegrationState::Disabled;
        }
        // `Disabled` true is how the user's switch-off (or a tool) reads in a plist.
        if text.contains("<key>Disabled</key>\n\t<true/>") {
            return IntegrationState::DisabledByUser;
        }
        IntegrationState::Enabled
    }

    fn set(&self, on: bool) {
        // On writes the plist (creating the folder); off removes it, and a missing file is already off.
        if on {
            let _ = self
                .fs
                .write_atomic(&self.path, launch_agent_plist(&self.exe).as_bytes(), false);
        } else {
            let _ = self.fs.delete(&self.path);
        }
    }
}

/// A registry runner for systems without a registry: every call fails.
struct NoRegistry;

impl RegistryRunner for NoRegistry {
    fn run(&self, _args: &[String]) -> i32 {
        // There is no `reg.exe` here.
        1
    }
}

/// The environment of a Mac: the agent login item and the browser manifests below `home`, over `fs`.
pub fn macos_env(home: &str, exe: &str, host_exe: &str, fs: Arc<dyn FileSystem>) -> OsEnv {
    OsEnv {
        os: Os::Macos,
        exe: exe.to_owned(),
        host_exe: host_exe.to_owned(),
        home: home.to_owned(),
        data_folder: String::new(),
        login: Arc::new(LaunchAgentLoginItem::new(Arc::clone(&fs), home, exe)),
        fs,
        registry: Arc::new(NoRegistry),
        send_to_folder: None,
        shortcut: None,
    }
}
