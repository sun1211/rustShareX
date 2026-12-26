//! Start-up options and the personal folder (architect §9.1 steps 2 and 4).
//!
//! Original: `Program` + `CLIManager` + `PersonalPathManager.Initialize`. Ported from: `$TS apps/desktop/src/main/startup.ts`
//! and the personal-folder part of `create-services.ts`. The six rules and their order live in
//! `sx_config::paths::resolve_personal_folder`; this file feeds them the real file system, the system policies and the
//! folders of this machine, and works out where a changed folder is stored for the next start (R-06).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use sx_cli_args::{CliCommand, StartupOptions, parse_command_line, read_startup_options};
use sx_config::paths::{
    FolderMode, FolderRequest, PathApi, PersonalFolderEnv, PersonalFolderFs, PolicyLayer, VariableContext,
    resolve_personal_folder,
};
use sx_config::platform::Platform;
use sx_platform::policy::{PolicyMap, PolicySource};

/// The file that stores a custom personal folder.
pub const PERSONAL_PATH_FILE: &str = "PersonalPath.cfg";

/// The folder name below Documents (and below the executable's folder when portable).
const FOLDER_NAME: &str = "ShareX";

/// What the command line asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Startup {
    /// The raw arguments (forwarded to the first instance when this one is a second one).
    pub args: Vec<String>,
    /// Parsed commands.
    pub commands: Vec<CliCommand>,
    /// `-silent`, `-multi`, `-portable`, `-sandbox`, `-NoHotkeys`, `-AutoClose`.
    pub options: StartupOptions,
}

/// Reads the command line (without the program name).
pub fn parse(args: &[String]) -> Startup {
    let parsed = parse_command_line(args);
    Startup {
        args: args.to_vec(),
        options: read_startup_options(&parsed.commands),
        commands: parsed.commands,
    }
}

/// `PersonalFolderFs` over `std::fs`. The folder is chosen before the platform bundle exists, so the rules cannot use the
/// platform's file system.
pub struct StdFolderFs;

impl PersonalFolderFs for StdFolderFs {
    fn exists(&self, path: &str) -> bool {
        // The rules ask about files (`Portable`, `PersonalPath.cfg`), never about folders
        Path::new(path).is_file()
    }

    fn read_text(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn write_text(&self, path: &str, text: &str) -> bool {
        std::fs::write(path, text).is_ok()
    }

    fn create_dir(&self, path: &str) -> bool {
        std::fs::create_dir_all(path).is_ok()
    }

    fn rename(&self, from: &str, to: &str) -> bool {
        std::fs::rename(from, to).is_ok()
    }

    fn remove(&self, path: &str) -> bool {
        std::fs::remove_file(path).is_ok()
    }
}

/// The policies the personal folder rules use, from the platform's policy map (an unset policy stays `None`).
pub fn policy_layer(map: &PolicyMap) -> PolicyLayer {
    let flag = |key: &str| map.get(key).and_then(serde_json::Value::as_bool);
    PolicyLayer {
        disable_update_check: flag("DisableUpdateCheck"),
        disable_upload: flag("DisableUpload"),
        disable_logging: flag("DisableLogging"),
        // A policy that is not a text names no folder
        personal_path: map
            .get("PersonalPath")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
    }
}

/// The system policies of this machine (managed preferences on macOS). A source that cannot be read means no policies.
pub fn system_policies(user_name: &str) -> PolicyLayer {
    let source = sx_platform::native::shell::policy::NativePolicySource::new(user_name);
    // An unreadable store is the same as an empty one: start-up never stops for it
    source.read().map(|map| policy_layer(&map)).unwrap_or_default()
}

/// The home folder the `%Desktop%` and `%MyPictures%` variables hang from.
pub fn home_variable(env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    // Windows names it `USERPROFILE` and sets no `HOME`
    env("HOME").or_else(|| env("USERPROFILE").filter(|_| cfg!(windows)))
}

/// The `%Name%` variables a folder path may hold (`$TS` `folderVariables`): the special folders first, then the environment.
pub fn folder_variables(
    documents: &Path,
    app_data: &Path,
    home: Option<&Path>,
    env: BTreeMap<String, String>,
) -> VariableContext {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let mut special_folders = BTreeMap::new();
    special_folders.insert("MyDocuments".to_owned(), text(documents));
    special_folders.insert("Personal".to_owned(), text(documents));
    special_folders.insert("ApplicationData".to_owned(), text(app_data));
    special_folders.insert("LocalApplicationData".to_owned(), text(app_data));
    // The folders below the home folder exist only when the home folder is known
    if let Some(home) = home {
        special_folders.insert("UserProfile".to_owned(), text(home));
        special_folders.insert("Desktop".to_owned(), text(&home.join("Desktop")));
        special_folders.insert("MyPictures".to_owned(), text(&home.join("Pictures")));
    }
    VariableContext { special_folders, env }
}

/// How a folder setting becomes a folder (original `FileHelpers.GetAbsolutePath`): `%Variables%` expand and a relative path
/// starts at the application's folder.
pub fn folder_resolver(
    variables: VariableContext,
    exe_dir: String,
) -> std::sync::Arc<dyn Fn(&str) -> String + Send + Sync> {
    let api = PathApi::new(path_platform());
    // One call per folder setting; the tables and the application folder are the ones of this start
    std::sync::Arc::new(move |text| sx_config::paths::get_absolute_path(text, &exe_dir, &api, &variables))
}

/// What start-up knows when it picks the personal folder.
pub struct FolderInputs<'a> {
    /// The flags of the command line.
    pub options: &'a StartupOptions,
    /// `SHAREX_PERSONAL_FOLDER`: the folder a test (or a script) names directly.
    pub env_override: Option<&'a str>,
    /// `SHAREX_E2E_RESOLVE_FOLDER` (e2e build): run the six rules even though a folder was named directly, like the `$TS` hook
    /// of the same name.
    pub force_resolver: bool,
    /// The user's Documents folder.
    pub documents: &'a Path,
    /// The folder of the executable.
    pub exe_dir: &'a Path,
    /// Where `-sandbox` works (nothing there is kept).
    pub scratch: &'a Path,
    /// The merged system policies.
    pub policies: PolicyLayer,
    /// The `%Name%` variables of a stored path.
    pub variables: VariableContext,
}

/// What start-up decided about the personal folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonalChoice {
    /// The folder to use. In the sandbox it is the scratch folder.
    pub folder: PathBuf,
    /// The row that decided; `None` when a folder was named directly (`SHAREX_PERSONAL_FOLDER`).
    pub mode: Option<FolderMode>,
    /// How the folder was found, for the log (empty when a folder was named directly).
    pub detection_method: String,
    /// The folder is next to the executable (`-portable` or a `Portable` file).
    pub portable: bool,
    /// The message to show when the chosen folder could not be created and the default is used instead.
    pub notice: Option<String>,
    /// Where the settings window stores a changed folder for the next start; `None` where it has no effect (sandbox,
    /// portable, a folder forced by a policy).
    pub config_file: Option<PathBuf>,
}

/// Where a changed personal folder is stored: the `PersonalPath.cfg` next to the executable when there is one (the rules read
/// that one first), else the one in the default personal folder (`$TS` `writePersonalPathConfig`).
pub fn personal_config_file(fs: &dyn PersonalFolderFs, exe_dir: &Path, documents: &Path) -> PathBuf {
    let beside = exe_dir.join(PERSONAL_PATH_FILE);
    // The file the rules read first is the one that must change, or the new folder would never be seen
    if fs.exists(&beside.to_string_lossy()) {
        return beside;
    }
    documents.join(FOLDER_NAME).join(PERSONAL_PATH_FILE)
}

/// The message of a personal folder that could not be created (`PersonalPathManager.EnsurePersonalFolder`).
fn failure_notice(failed: &str, detection_method: &str, default: &str) -> String {
    let mut message = format!("Unable to create folder \"{failed}\"\n");
    // The method is named when the rules found one
    if !detection_method.is_empty() {
        message.push_str(&format!("Personal path detection method: {detection_method}\n"));
    }
    message.push_str(&format!(
        "\nThe default personal folder is used instead: {default}"
    ));
    message
}

/// The platform whose path rules apply to this build.
fn path_platform() -> Platform {
    // Exactly one branch is compiled in
    if cfg!(target_os = "macos") {
        Platform::Macos
    } else if cfg!(target_os = "windows") {
        Platform::Windows
    } else {
        Platform::Linux
    }
}

/// Picks the personal folder: `-sandbox`, a folder named directly by a test, then the six rules (`-portable`, a `Portable`
/// file, the `PersonalPath` policy, `PersonalPath.cfg`, Documents/ShareX).
///
/// `-sandbox` returns a folder inside `scratch`, so nothing reaches the real one.
pub fn choose_personal_folder(inputs: &FolderInputs<'_>, fs: &dyn PersonalFolderFs) -> PersonalChoice {
    // The sandbox never touches a real folder, whatever else is set
    if inputs.options.sandbox {
        return PersonalChoice {
            folder: inputs.scratch.to_path_buf(),
            mode: Some(FolderMode::Sandbox),
            detection_method: "Sandbox".to_owned(),
            portable: false,
            notice: None,
            config_file: None,
        };
    }
    // A non-empty override wins over the rules, unless a test asked for the rules
    if let Some(folder) = inputs
        .env_override
        .filter(|v| !v.is_empty())
        .filter(|_| !inputs.force_resolver)
    {
        let folder = PathBuf::from(folder);
        // The named folder is the answer; the rules never run
        return PersonalChoice {
            // A test's folder keeps its own `PersonalPath.cfg`, so a test never writes to the real Documents folder
            config_file: Some(folder.join(PERSONAL_PATH_FILE)),
            folder,
            mode: None,
            detection_method: String::new(),
            portable: false,
            notice: None,
        };
    }
    let api = PathApi::new(path_platform());
    let (exe_dir, documents) = (
        inputs.exe_dir.to_string_lossy().into_owned(),
        inputs.documents.to_string_lossy().into_owned(),
    );
    let env = PersonalFolderEnv {
        fs,
        api,
        exe_dir,
        documents_dir: documents,
        // Only Windows has the older `%LocalAppData%\ShareX` config to move
        local_app_data_dir: None,
        variables: inputs.variables.clone(),
    };
    let request = FolderRequest {
        sandbox: false,
        portable_flag: inputs.options.portable,
        policies: inputs.policies.clone(),
    };
    let resolved = resolve_personal_folder(&env, &request);
    // Only the sandbox row has no folder, and it was handled above; the scratch folder keeps the type total
    let folder = resolved
        .folder
        .as_deref()
        .map_or_else(|| inputs.scratch.to_path_buf(), PathBuf::from);
    // The notice names the folder that failed, the way it was found and the one used instead
    let notice = resolved
        .failed_folder
        .as_deref()
        .map(|failed| failure_notice(failed, &resolved.detection_method, &folder.to_string_lossy()));
    // Portable folders and a folder forced by the policy cannot be changed from the settings window: the change would never
    // be read (the portable row and the policy row come before `PersonalPath.cfg`)
    let changeable = matches!(resolved.mode, FolderMode::ConfigFile | FolderMode::Default);
    PersonalChoice {
        config_file: changeable.then(|| personal_config_file(fs, inputs.exe_dir, inputs.documents)),
        folder,
        mode: Some(resolved.mode),
        detection_method: resolved.detection_method,
        portable: resolved.portable,
        notice,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn windows_takes_the_home_folder_from_the_user_profile() {
        let env = |key: &str| (key == "USERPROFILE").then(|| "C:\\Users\\a".to_owned());
        assert_eq!(home_variable(&env).as_deref(), Some("C:\\Users\\a"));
    }
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

    /// An in-memory file system: files with text, folders that exist, and folders that cannot be created.
    #[derive(Default)]
    struct MemFs {
        files: RefCell<BTreeMap<String, String>>,
        dirs: RefCell<BTreeSet<String>>,
        locked: BTreeSet<String>,
    }

    impl PersonalFolderFs for MemFs {
        fn exists(&self, path: &str) -> bool {
            self.files.borrow().contains_key(path)
        }
        fn read_text(&self, path: &str) -> Option<String> {
            self.files.borrow().get(path).cloned()
        }
        fn write_text(&self, path: &str, text: &str) -> bool {
            self.files.borrow_mut().insert(path.to_owned(), text.to_owned());
            true
        }
        fn create_dir(&self, path: &str) -> bool {
            // A folder under a locked one cannot be made
            if self.locked.iter().any(|l| path.starts_with(l.as_str())) {
                return false;
            }
            self.dirs.borrow_mut().insert(path.to_owned());
            true
        }
        fn rename(&self, _from: &str, _to: &str) -> bool {
            false
        }
        fn remove(&self, path: &str) -> bool {
            self.files.borrow_mut().remove(path).is_some()
        }
    }

    /// The choice for `args` over `fs` with fixed folders.
    fn choice(args: &[&str], env: Option<&str>, fs: &MemFs, policies: PolicyLayer) -> PersonalChoice {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let options = parse(&args).options;
        choose_personal_folder(
            &FolderInputs {
                options: &options,
                env_override: env,
                force_resolver: false,
                documents: Path::new("/docs"),
                exe_dir: Path::new("/app"),
                scratch: Path::new("/tmp/sandbox"),
                policies,
                variables: VariableContext::default(),
            },
            fs,
        )
    }

    #[test]
    fn flags_are_read_in_both_spellings() {
        // Short and long names are the same flag
        let s = parse(&["-s".to_owned(), "-multi".to_owned()]);
        assert!(s.options.silent && s.options.multi);
        assert!(!s.options.sandbox && !s.options.portable);
    }

    #[test]
    fn default_folder_is_documents() {
        let c = choice(&[], None, &MemFs::default(), PolicyLayer::default());
        assert_eq!(c.folder, PathBuf::from("/docs/ShareX"));
    }

    #[test]
    fn portable_uses_the_program_folder() {
        let c = choice(&["-portable"], None, &MemFs::default(), PolicyLayer::default());
        assert_eq!(c.folder, PathBuf::from("/app/ShareX"));
        assert!(c.portable);
    }

    #[test]
    fn override_beats_portable_but_not_sandbox() {
        let fs = MemFs::default();
        assert_eq!(
            choice(&["-p"], Some("/x"), &fs, PolicyLayer::default()).folder,
            PathBuf::from("/x")
        );
        assert_eq!(
            choice(&["-sandbox"], Some("/x"), &fs, PolicyLayer::default()).folder,
            PathBuf::from("/tmp/sandbox")
        );
    }

    #[test]
    fn empty_override_is_ignored() {
        let c = choice(&[], Some(""), &MemFs::default(), PolicyLayer::default());
        assert_eq!(c.folder, PathBuf::from("/docs/ShareX"));
    }
}
