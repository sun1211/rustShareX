//! `PolicySource`: system policies from the registry (Windows), managed preferences (macOS) and
//! `/etc/sharex/policy.json` (Linux).
//!
//! Original: `SystemOptions` / `RegistryHelpers` (`HKLM` then `HKCU` `SOFTWARE\ShareX`). Deviation X5.
//! Ported from: `$TS packages/node/src/policy-source.ts` and `features/settings/policies.ts` (`parsePolicyJson`,
//! `parseRegQuery`, `mergePolicyLayers`). `reg.exe` runs from an argv; the macOS plists are read in this process; an unreadable or invalid
//! store means "no policies", never an error that stops start-up. Only policies that are set appear in the map.

use super::os::{Argv, Os};
use crate::error::PlatformResult;
use crate::policy::{PolicyMap, PolicySource};
use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;

/// The reverse-DNS id the macOS managed preferences are keyed by.
pub const APP_ID: &str = "org.sharex.desktop";
/// The Linux policy file.
pub const LINUX_POLICY_FILE: &str = "/etc/sharex/policy.json";
/// The macOS managed-preferences folder.
pub const MANAGED_PREFERENCES: &str = "/Library/Managed Preferences";

/// The three boolean policies of the original `SystemOptions`.
const FLAG_POLICIES: [&str; 3] = ["DisableUpdateCheck", "DisableUpload", "DisableLogging"];

/// Runs a program and returns its stdout, or `None` when it cannot run or exits non-zero.
pub type ExecText = dyn Fn(&Argv) -> Option<String> + Send + Sync;
/// Reads a text file, or `None` when it is missing or unreadable.
pub type ReadText = dyn Fn(&std::path::Path) -> Option<String> + Send + Sync;

/// Runs `argv` for real and captures stdout.
pub fn exec_text(argv: &Argv) -> Option<String> {
    let output = super::hide_console(&mut Command::new(&argv.program))
        .args(&argv.args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    // A failing reader (missing key, missing file) means "nothing there"
    if !output.status.success() {
        return None;
    }
    // `reg.exe` writes in the OEM code page: one letter outside ASCII must not empty the whole hive
    if cfg!(windows) {
        return Some(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    String::from_utf8(output.stdout).ok()
}

/// Reads a file for real.
pub fn read_text(path: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Parses a JSON policy file. Unknown keys and values of the wrong type are ignored. `numeric_booleans` lets 0 and 1 count as
/// booleans, which is how managed preferences can store them.
pub fn parse_policy_json(text: &str, numeric_booleans: bool) -> PolicyMap {
    // Not JSON, or not an object: no policies
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(text) else {
        return PolicyMap::new();
    };
    policy_map_of(&object, numeric_booleans)
}

/// The names a policy file can set: the three flags and the personal path.
#[cfg(target_os = "macos")]
fn policy_names() -> impl Iterator<Item = &'static str> {
    FLAG_POLICIES.into_iter().chain(["PersonalPath"])
}

/// The policies of one object of values (a JSON file, or a property list turned into JSON).
fn policy_map_of(object: &serde_json::Map<String, Value>, numeric_booleans: bool) -> PolicyMap {
    let mut out = PolicyMap::new();
    // Each known flag is read on its own
    for key in FLAG_POLICIES {
        // A boolean, or 0/1 where managed preferences write numbers
        let flag = match object.get(key) {
            Some(Value::Bool(b)) => Some(*b),
            // Numbers count only for sources that write numbers
            Some(Value::Number(n)) if numeric_booleans => match n.as_i64() {
                Some(0) => Some(false),
                Some(1) => Some(true),
                _ => None,
            },
            _ => None,
        };
        // Only policies that parsed are kept
        if let Some(flag) = flag {
            out.insert(key.to_owned(), Value::Bool(flag));
        }
    }
    // The personal path must be a non-empty string
    if let Some(Value::String(path)) = object
        .get("PersonalPath")
        .filter(|v| v.as_str().is_some_and(|s| !s.is_empty()))
    {
        out.insert("PersonalPath".to_owned(), Value::String(path.clone()));
    }
    out
}

/// Parses `reg.exe query` output: each value line is `<name>    <REG_TYPE>    <data>`.
pub fn parse_reg_query(text: &str) -> PolicyMap {
    let mut out = PolicyMap::new();
    // One value per line
    for line in text.lines() {
        // Value lines are indented; the key header and blank lines are not
        if !line.starts_with(char::is_whitespace) {
            continue;
        }
        let mut parts = line.split_whitespace();
        // A line needs at least a name and a type
        let (Some(name), Some(kind)) = (parts.next(), parts.next()) else {
            continue;
        };
        // The data is the rest of the line (a path may hold spaces)
        let data = line
            .trim_start()
            .strip_prefix(name)
            .and_then(|r| r.trim_start().strip_prefix(kind))
            .map_or("", str::trim);
        // Booleans follow `Convert.ToBoolean`: a non-zero number or the words true/false
        let boolean = match kind {
            "REG_DWORD" | "REG_QWORD" => data
                .strip_prefix("0x")
                .and_then(|h| u64::from_str_radix(h, 16).ok())
                .map(|n| n != 0),
            "REG_SZ" if data.eq_ignore_ascii_case("true") => Some(true),
            "REG_SZ" if data.eq_ignore_ascii_case("false") => Some(false),
            _ => None,
        };
        // Each known value is kept only when it parsed
        if FLAG_POLICIES.contains(&name) {
            if let Some(flag) = boolean {
                out.insert(name.to_owned(), Value::Bool(flag));
            }
        } else if name == "PersonalPath" && matches!(kind, "REG_SZ" | "REG_EXPAND_SZ") && !data.is_empty() {
            out.insert(name.to_owned(), Value::String(data.to_owned()));
        }
    }
    out
}

/// Machine policies win over user policies key by key (the original reads `LocalMachine` first).
pub fn merge_layers(machine: PolicyMap, user: PolicyMap) -> PolicyMap {
    let mut merged = user;
    // Machine values overwrite the user's
    merged.extend(machine);
    merged
}

/// Reads the policies of this machine.
#[derive(Clone)]
pub struct NativePolicySource {
    os: Os,
    user_name: String,
    managed_folder: PathBuf,
    linux_file: PathBuf,
    exec: Arc<ExecText>,
    read: Arc<ReadText>,
}

impl NativePolicySource {
    /// The real source of the current OS for `user_name` (the login name; macOS per-user preferences).
    pub fn new(user_name: &str) -> Self {
        Self::with_io(
            Os::current(),
            user_name,
            PathBuf::from(MANAGED_PREFERENCES),
            PathBuf::from(LINUX_POLICY_FILE),
            Arc::new(exec_text),
            Arc::new(read_text),
        )
    }

    /// A source with explicit locations and readers (tests point them at sample files).
    pub fn with_io(
        os: Os,
        user_name: &str,
        managed_folder: PathBuf,
        linux_file: PathBuf,
        exec: Arc<ExecText>,
        read: Arc<ReadText>,
    ) -> Self {
        Self {
            os,
            user_name: user_name.to_owned(),
            managed_folder,
            linux_file,
            exec,
            read,
        }
    }

    /// One macOS managed-preferences plist as policies, read in this process (plan v6 card S1: no `plutil`).
    fn plist(&self, path: &std::path::Path) -> PolicyMap {
        #[cfg(target_os = "macos")]
        {
            let names: Vec<&str> = policy_names().collect();
            // A missing or unreadable file is no policy
            crate::native::macos::plist::read_keys(path, &names)
                .map_or_else(PolicyMap::new, |object| policy_map_of(&object, true))
        }
        // Another OS has no managed-preferences folder
        #[cfg(not(target_os = "macos"))]
        {
            let _ = path;
            PolicyMap::new()
        }
    }

    /// One registry hive as policies.
    fn hive(&self, hive: &str) -> PolicyMap {
        let argv = Argv {
            program: "reg.exe".to_owned(),
            args: vec!["query".to_owned(), format!("{hive}\\SOFTWARE\\ShareX")],
            env: Vec::new(),
        };
        (self.exec)(&argv).map_or_else(PolicyMap::new, |text| parse_reg_query(&text))
    }
}

impl PolicySource for NativePolicySource {
    fn read(&self) -> PlatformResult<PolicyMap> {
        // Each OS keeps policies in its own place
        Ok(match self.os {
            // Machine-wide plist first, then the per-user one
            Os::MacOs => {
                let machine = self.plist(&self.managed_folder.join(format!("{APP_ID}.plist")));
                let user = self.plist(
                    &self
                        .managed_folder
                        .join(&self.user_name)
                        .join(format!("{APP_ID}.plist")),
                );
                merge_layers(machine, user)
            }
            Os::Windows => merge_layers(self.hive("HKLM"), self.hive("HKCU")),
            // No file means no policies
            Os::Linux => {
                (self.read)(&self.linux_file).map_or_else(PolicyMap::new, |t| parse_policy_json(&t, false))
            }
        })
    }
}
