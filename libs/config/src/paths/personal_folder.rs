//! Where the personal folder (settings, history, logs) lives: the precedence of the original's six rows, the
//! `PersonalPath.cfg` file and its legacy migration.
//!
//! Original: `PersonalPathManager.Initialize`. Ported from: `$TS .../settings/personal-folder.ts`.
use super::folders::{VariableContext, get_absolute_path};
use super::path_api::PathApi;
use super::policies::PolicyLayer;

/// The name of the file that stores a custom personal folder.
const CONFIG_FILE: &str = "PersonalPath.cfg";
/// The marker file that makes an installation portable.
const PORTABLE_FILE: &str = "Portable";
/// The folder name under Documents (and under the executable's folder when portable).
const FOLDER_NAME: &str = "ShareX";

/// The file system the rules need (the host implements it with real I/O; every call reports success as a bool).
pub trait PersonalFolderFs {
    /// Whether a file or folder exists.
    fn exists(&self, path: &str) -> bool;
    /// The text of a file.
    fn read_text(&self, path: &str) -> Option<String>;
    /// Writes a text file; false on failure.
    fn write_text(&self, path: &str, text: &str) -> bool;
    /// Creates a folder (and its parents); false on failure.
    fn create_dir(&self, path: &str) -> bool;
    /// Moves a file; false on failure.
    fn rename(&self, from: &str, to: &str) -> bool;
    /// Deletes a file; false on failure.
    fn remove(&self, path: &str) -> bool;
}

/// The folders and services the resolution needs.
pub struct PersonalFolderEnv<'a> {
    /// The file system.
    pub fs: &'a dyn PersonalFolderFs,
    /// The path rules of the OS.
    pub api: PathApi,
    /// The folder of the executable.
    pub exe_dir: String,
    /// The user's Documents folder.
    pub documents_dir: String,
    /// `%LocalAppData%` (Windows only, for the legacy config).
    pub local_app_data_dir: Option<String>,
    /// Variables for `%…%` in paths.
    pub variables: VariableContext,
}

/// What the launch asked for.
#[derive(Clone, Debug, Default)]
pub struct FolderRequest {
    /// `-sandbox`: no personal folder at all.
    pub sandbox: bool,
    /// `-portable`.
    pub portable_flag: bool,
    /// The merged system policies.
    pub policies: PolicyLayer,
}

/// Which row decided the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderMode {
    /// `-sandbox`.
    Sandbox,
    /// `-portable`.
    PortableFlag,
    /// A `Portable` file next to the executable.
    PortableFile,
    /// The `PersonalPath` policy.
    Policy,
    /// `PersonalPath.cfg`.
    ConfigFile,
    /// `Documents/ShareX`.
    Default,
}

/// The decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderResolution {
    /// The deciding row.
    pub mode: FolderMode,
    /// The folder (none in the sandbox).
    pub folder: Option<String>,
    /// The folder travels with the executable.
    pub portable: bool,
    /// The chosen folder could not be created, so the default is used (the mode is unchanged).
    pub fell_back_to_default: bool,
    /// The folder that could not be created (set only with `fell_back_to_default`): the message names it.
    pub failed_folder: Option<String>,
    /// A human description of how the folder was found.
    pub detection_method: String,
}

/// `Documents/ShareX`.
pub fn default_personal_folder(env: &PersonalFolderEnv<'_>) -> String {
    env.api.join(&[&env.documents_dir, FOLDER_NAME])
}

/// The `PersonalPath.cfg` of the default folder (where it is written).
fn default_config_path(env: &PersonalFolderEnv<'_>) -> String {
    env.api.join(&[&default_personal_folder(env), CONFIG_FILE])
}

/// Moves the pre-Documents config from `%LocalAppData%\ShareX` once; an existing new config is kept.
pub fn migrate_legacy_personal_path_config(env: &PersonalFolderEnv<'_>) -> bool {
    // Only Windows has a legacy location
    let Some(local) = &env.local_app_data_dir else {
        return false;
    };
    let legacy = env.api.join(&[local, FOLDER_NAME, CONFIG_FILE]);
    let target = default_config_path(env);
    // Nothing to migrate, or the new config already exists
    if !env.fs.exists(&legacy) || env.fs.exists(&target) {
        return false;
    }
    // Move the text into the default folder and drop the old file
    let Some(text) = env.fs.read_text(&legacy) else {
        return false;
    };
    env.fs.create_dir(&default_personal_folder(env));
    // Only delete the legacy file once the copy is in place
    if !env.fs.write_text(&target, &text) {
        return false;
    }
    env.fs.remove(&legacy);
    true
}

/// The trimmed text of the first usable config: next to the executable, then in the default folder.
fn read_config(env: &PersonalFolderEnv<'_>) -> Option<(String, String)> {
    let candidates = [
        env.api.join(&[&env.exe_dir, CONFIG_FILE]),
        default_config_path(env),
    ];
    // The first file with a non-empty path wins
    for path in candidates {
        let text = env.fs.read_text(&path).unwrap_or_default();
        let trimmed = text.trim();
        // An empty file means "no custom folder"
        if !trimmed.is_empty() {
            return Some((trimmed.to_owned(), path));
        }
    }
    None
}

/// Saves the custom folder to `PersonalPath.cfg` (empty clears it); false when nothing changed.
pub fn write_personal_path_config(env: &PersonalFolderEnv<'_>, path: &str) -> bool {
    let target = default_config_path(env);
    let current = env.fs.read_text(&target).unwrap_or_default();
    // Same text (ignoring case and padding): no write
    if current.trim().eq_ignore_ascii_case(path.trim()) {
        return false;
    }
    env.fs.create_dir(&default_personal_folder(env));
    env.fs.write_text(&target, path.trim())
}

/// Decides the personal folder: sandbox, `-portable`, `Portable` file, policy, `PersonalPath.cfg`, default.
pub fn resolve_personal_folder(env: &PersonalFolderEnv<'_>, request: &FolderRequest) -> FolderResolution {
    // Row 1: the sandbox has no folder
    if request.sandbox {
        return FolderResolution {
            mode: FolderMode::Sandbox,
            folder: None,
            portable: false,
            fell_back_to_default: false,
            failed_folder: None,
            detection_method: "Sandbox".to_owned(),
        };
    }
    // The legacy config must be in place before the config rows read it
    migrate_legacy_personal_path_config(env);
    let portable_folder = env.api.join(&[&env.exe_dir, FOLDER_NAME]);
    let portable_file = env.api.join(&[&env.exe_dir, PORTABLE_FILE]);
    let absolute = |path: &str| get_absolute_path(path, &env.exe_dir, &env.api, &env.variables);
    // Rows 2 to 6: the first match decides
    let (mode, folder, portable, detection_method) = if request.portable_flag {
        (
            FolderMode::PortableFlag,
            portable_folder,
            true,
            "Portable CLI flag".to_owned(),
        )
    } else if env.fs.exists(&portable_file) {
        (
            FolderMode::PortableFile,
            portable_folder,
            true,
            format!("Portable file ({portable_file})"),
        )
    } else if let Some(policy) = request
        .policies
        .personal_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        (
            FolderMode::Policy,
            absolute(policy),
            false,
            "System policy".to_owned(),
        )
    } else if let Some((text, file)) = read_config(env) {
        (
            FolderMode::ConfigFile,
            absolute(&text),
            false,
            format!("PersonalPath.cfg file ({file})"),
        )
    } else {
        (
            FolderMode::Default,
            default_personal_folder(env),
            false,
            "Default".to_owned(),
        )
    };
    // A folder that cannot be created falls back to the default one
    if !env.fs.create_dir(&folder) {
        let default = default_personal_folder(env);
        env.fs.create_dir(&default);
        // The mode stays: it explains why the user's choice was not used
        return FolderResolution {
            mode,
            folder: Some(default),
            portable: false,
            fell_back_to_default: true,
            // The folder the user's choice named, so the message can show it
            failed_folder: Some(folder),
            detection_method,
        };
    }
    FolderResolution {
        mode,
        folder: Some(folder),
        portable,
        fell_back_to_default: false,
        failed_folder: None,
        detection_method,
    }
}
