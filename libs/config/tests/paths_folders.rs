//! Ported from: `$TS packages/core/test/settings/paths-and-folders.test.ts`: "path api" (3), "personal folder [FS-01]"
//! (11), "policies [X5]" (3) and "backup policy and cleanup" (6) → 23 tests, plus Rust-only edge cases. The file system
//! is the injected boundary of the rules under test, so the tests give them an in-memory one.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use sx_config::backup::{
    BACKUP_PATTERNS, BackupFile, CleanupFs, CleanupSettings, cleanup, load_candidates, matches_pattern,
    name_clock_at, newest_weekly_backup, select_files_to_delete, week_of_year_first_day_monday,
    weekly_backup_name,
};
use sx_config::paths::{
    FolderMode, FolderRequest, PathApi, PersonalFolderEnv, PersonalFolderFs, PolicyLayer, VariableContext,
    default_personal_folder, expand_folder_variables, get_absolute_path, merge_policy_layers,
    migrate_legacy_personal_path_config, parse_policy_json, read_policies, resolve_personal_folder,
    write_personal_path_config,
};
use sx_config::platform::Platform;

/// An in-memory file system: path → (text, modified time); directories are tracked by prefix.
#[derive(Default)]
struct MemoryFs {
    files: RefCell<BTreeMap<String, (String, i64)>>,
    dirs: RefCell<Vec<String>>,
    now: Cell<i64>,
    blocked: Option<String>,
}

impl MemoryFs {
    fn write(&self, path: &str, text: &str) {
        self.files
            .borrow_mut()
            .insert(path.to_owned(), (text.to_owned(), self.now.get()));
    }
}

impl PersonalFolderFs for MemoryFs {
    fn exists(&self, path: &str) -> bool {
        // A file, a created directory, or a directory that has files under it
        self.files.borrow().contains_key(path)
            || self.dirs.borrow().iter().any(|dir| dir == path)
            || self
                .files
                .borrow()
                .keys()
                .any(|file| file.starts_with(&format!("{path}/")))
    }
    fn read_text(&self, path: &str) -> Option<String> {
        self.files.borrow().get(path).map(|(text, _)| text.clone())
    }
    fn write_text(&self, path: &str, text: &str) -> bool {
        self.write(path, text);
        true
    }
    fn create_dir(&self, path: &str) -> bool {
        // The test's way to make a folder uncreatable
        if self.blocked.as_deref() == Some(path) {
            return false;
        }
        self.dirs.borrow_mut().push(path.to_owned());
        true
    }
    fn rename(&self, from: &str, to: &str) -> bool {
        let entry = self.files.borrow_mut().remove(from);
        // Move the file when it exists
        match entry {
            Some(entry) => {
                self.files.borrow_mut().insert(to.to_owned(), entry);
                true
            }
            None => false,
        }
    }
    fn remove(&self, path: &str) -> bool {
        self.files.borrow_mut().remove(path).is_some()
    }
}

impl CleanupFs for MemoryFs {
    fn exists(&self, path: &str) -> bool {
        PersonalFolderFs::exists(self, path)
    }
    fn list(&self, dir: &str) -> Vec<BackupFile> {
        // The direct children of the folder
        self.files
            .borrow()
            .iter()
            .filter(|(path, _)| path.rsplit_once('/').is_some_and(|(parent, _)| parent == dir))
            .map(|(path, (_, modified))| BackupFile {
                name: path.rsplit_once('/').unwrap().1.to_owned(),
                modified_ms: *modified,
            })
            .collect()
    }
    fn remove_file(&self, path: &str) -> bool {
        self.remove(path)
    }
    fn remove_dir_all(&self, path: &str) -> bool {
        let prefix = format!("{path}/");
        self.files
            .borrow_mut()
            .retain(|file, _| !file.starts_with(&prefix));
        self.dirs
            .borrow_mut()
            .retain(|dir| dir != path && !dir.starts_with(&prefix));
        true
    }
}

/// Covers: [F-APP-05]
#[test]
fn joins_and_normalizes_per_platform() {
    // Ported: $TS paths-and-folders.test.ts "joins and normalizes per platform"
    let win = PathApi::new(Platform::Windows);
    let posix = PathApi::new(Platform::Linux);
    assert_eq!(
        win.join(&["C:\\Users\\me", "Documents", "..", "ShareX"]),
        "C:\\Users\\me\\ShareX"
    );
    assert_eq!(win.join(&["C:/a", "b/c"]), "C:\\a\\b\\c");
    assert_eq!(posix.join(&["/home/me", "./x", "y"]), "/home/me/x/y");
    assert_eq!(posix.join(&["/a", "..", ".."]), "/");
}

/// Covers: [F-APP-05]
#[test]
fn dirname_basename_and_is_absolute() {
    // Ported: $TS paths-and-folders.test.ts "dirname, basename and isAbsolute"
    let win = PathApi::new(Platform::Windows);
    let posix = PathApi::new(Platform::Linux);
    assert_eq!(win.dirname("C:\\a\\b.png"), "C:\\a");
    assert_eq!(win.basename("C:\\a\\b.png"), "b.png");
    assert!(win.is_absolute("C:\\a"));
    assert!(!win.is_absolute("a\\b"));
    assert_eq!(posix.dirname("/a/b.png"), "/a");
    assert_eq!(posix.dirname("/b.png"), "/");
    assert!(posix.is_absolute("/a"));
}

/// Covers: [F-APP-05]
#[test]
fn expands_folder_variables_case_insensitively_and_leaves_unknown_ones() {
    // Ported: $TS paths-and-folders.test.ts "expands folder variables case-insensitively and leaves unknown ones"
    let mut ctx = VariableContext::default();
    ctx.special_folders
        .insert("MyDocuments".to_owned(), "/home/me/Documents".to_owned());
    ctx.env.insert("TEMP".to_owned(), "/tmp".to_owned());
    let posix = PathApi::new(Platform::Linux);
    assert_eq!(
        expand_folder_variables("%mydocuments%/ShareX/%TEMP%/%Nope%", &ctx),
        "/home/me/Documents/ShareX//tmp/%Nope%"
    );
    assert_eq!(
        get_absolute_path("rel/x", "/opt/sharex", &posix, &ctx),
        "/opt/sharex/rel/x"
    );
    assert_eq!(
        get_absolute_path("%MyDocuments%/S", "/opt/sharex", &posix, &ctx),
        "/home/me/Documents/S"
    );
}

/// A test environment for a platform, with the file system and the folders of the `$TS` test.
fn environment(fs: &MemoryFs, platform: Platform) -> PersonalFolderEnv<'_> {
    // The folders differ per OS flavour
    let windows = platform == Platform::Windows;
    // Documents folder of the flavour
    let documents = if windows {
        "C:\\Users\\me\\Documents"
    } else {
        "/home/me/Documents"
    };
    let mut variables = VariableContext::default();
    variables
        .special_folders
        .insert("MyDocuments".to_owned(), documents.to_owned());
    // Executable folder of the flavour
    let exe_dir = if windows {
        "C:\\Program Files\\ShareX"
    } else {
        "/opt/sharex"
    };
    PersonalFolderEnv {
        fs,
        api: PathApi::new(platform),
        exe_dir: exe_dir.to_owned(),
        documents_dir: documents.to_owned(),
        local_app_data_dir: windows.then(|| "C:\\Users\\me\\AppData\\Local".to_owned()),
        variables,
    }
}

/// A request with nothing set.
fn request() -> FolderRequest {
    FolderRequest::default()
}

/// Covers: [F-APP-05] [F-APP-07] [FS-01-01] [FS-01-02]
#[test]
fn row_1_sandbox_has_no_folder() {
    // Ported: $TS paths-and-folders.test.ts "row 1: sandbox has no folder"
    // Original: PersonalPathManager.Initialize rows 1–6
    let fs = MemoryFs::default();
    let env = environment(&fs, Platform::Linux);
    let result = resolve_personal_folder(
        &env,
        &FolderRequest {
            sandbox: true,
            portable_flag: true,
            ..request()
        },
    );
    assert_eq!(result.mode, FolderMode::Sandbox);
    assert_eq!(result.folder, None);
}

/// Covers: [F-APP-05] [FS-01-01]
#[test]
fn row_2_portable_flag_uses_exe_dir_sharex() {
    // Ported: $TS paths-and-folders.test.ts "row 2: -portable uses <exe>/ShareX"
    let fs = MemoryFs::default();
    let env = environment(&fs, Platform::Linux);
    let result = resolve_personal_folder(
        &env,
        &FolderRequest {
            portable_flag: true,
            ..request()
        },
    );
    assert_eq!(result.mode, FolderMode::PortableFlag);
    assert_eq!(result.folder.as_deref(), Some("/opt/sharex/ShareX"));
    assert!(result.portable);
}

/// Covers: [F-APP-05] [FS-01-01]
#[test]
fn row_3_a_portable_file_next_to_the_executable() {
    // Ported: $TS paths-and-folders.test.ts "row 3: a Portable file next to the executable"
    let fs = MemoryFs::default();
    fs.write("/opt/sharex/Portable", "");
    let env = environment(&fs, Platform::Linux);
    let result = resolve_personal_folder(&env, &request());
    assert_eq!(result.mode, FolderMode::PortableFile);
    assert_eq!(result.folder.as_deref(), Some("/opt/sharex/ShareX"));
    assert!(result.portable);
}

/// Covers: [F-APP-05] [F-APP-08] [FS-01-01]
#[test]
fn row_4_the_personal_path_policy_beats_the_config_file() {
    // Ported: $TS paths-and-folders.test.ts "row 4: the PersonalPath policy beats the config file"
    let fs = MemoryFs::default();
    fs.write("/home/me/Documents/ShareX/PersonalPath.cfg", "/elsewhere");
    let env = environment(&fs, Platform::Linux);
    let policies = PolicyLayer {
        personal_path: Some("/srv/share".to_owned()),
        ..PolicyLayer::default()
    };
    let result = resolve_personal_folder(
        &env,
        &FolderRequest {
            policies,
            ..request()
        },
    );
    assert_eq!(result.mode, FolderMode::Policy);
    assert_eq!(result.folder.as_deref(), Some("/srv/share"));
}

/// Covers: [F-APP-05] [FS-01-01]
#[test]
fn row_5_personal_path_cfg_in_the_default_folder_with_relative_paths_against_the_exe_dir() {
    // Ported: $TS paths-and-folders.test.ts "row 5: PersonalPath.cfg in the default folder, relative paths against the exe dir"
    let fs = MemoryFs::default();
    fs.write("/home/me/Documents/ShareX/PersonalPath.cfg", "  data/sx \n");
    let env = environment(&fs, Platform::Linux);
    let result = resolve_personal_folder(&env, &request());
    assert_eq!(result.mode, FolderMode::ConfigFile);
    assert_eq!(result.folder.as_deref(), Some("/opt/sharex/data/sx"));
}

/// Covers: [F-APP-05] [FS-01-01]
#[test]
fn row_5_personal_path_cfg_next_to_the_exe_wins_over_the_default_folders() {
    // Ported: $TS paths-and-folders.test.ts "row 5: PersonalPath.cfg next to the exe wins over the default folder's"
    let fs = MemoryFs::default();
    fs.write("/home/me/Documents/ShareX/PersonalPath.cfg", "/one");
    fs.write("/opt/sharex/PersonalPath.cfg", "%MyDocuments%/two");
    let env = environment(&fs, Platform::Linux);
    assert_eq!(
        resolve_personal_folder(&env, &request()).folder.as_deref(),
        Some("/home/me/Documents/two")
    );
}

/// Covers: [F-APP-05] [FS-01-01]
#[test]
fn row_6_default_documents_sharex_created() {
    // Ported: $TS paths-and-folders.test.ts "row 6: default Documents/ShareX, created"
    let fs = MemoryFs::default();
    let env = environment(&fs, Platform::Windows);
    let result = resolve_personal_folder(&env, &request());
    assert_eq!(result.mode, FolderMode::Default);
    assert_eq!(result.folder.as_deref(), Some("C:\\Users\\me\\Documents\\ShareX"));
    assert!(!result.portable);
    assert!(PersonalFolderFs::exists(&fs, "C:\\Users\\me\\Documents\\ShareX"));
    assert_eq!(default_personal_folder(&env), "C:\\Users\\me\\Documents\\ShareX");
}

/// Covers: [F-APP-05] [FS-01-01]
#[test]
fn falls_back_to_the_default_when_the_chosen_folder_cannot_be_created() {
    // Ported: $TS paths-and-folders.test.ts "falls back to the default when the chosen folder cannot be created"
    let fs = MemoryFs {
        blocked: Some("/blocked".to_owned()),
        ..MemoryFs::default()
    };
    let env = environment(&fs, Platform::Linux);
    let policies = PolicyLayer {
        personal_path: Some("/blocked".to_owned()),
        ..PolicyLayer::default()
    };
    let result = resolve_personal_folder(
        &env,
        &FolderRequest {
            policies,
            ..request()
        },
    );
    assert_eq!(result.folder.as_deref(), Some("/home/me/Documents/ShareX"));
    assert!(result.fell_back_to_default);
    assert_eq!(result.mode, FolderMode::Policy);
}

/// Covers: [F-APP-06] [FS-01-01]
#[test]
fn migrates_the_legacy_local_app_data_config_once() {
    // Ported: $TS paths-and-folders.test.ts "migrates the legacy %LocalAppData% config once"
    let fs = MemoryFs::default();
    fs.write(
        "C:\\Users\\me\\AppData\\Local\\ShareX\\PersonalPath.cfg",
        "D:\\Data",
    );
    let env = environment(&fs, Platform::Windows);
    assert!(migrate_legacy_personal_path_config(&env));
    assert_eq!(
        fs.read_text("C:\\Users\\me\\Documents\\ShareX\\PersonalPath.cfg")
            .as_deref(),
        Some("D:\\Data")
    );
    assert!(!PersonalFolderFs::exists(
        &fs,
        "C:\\Users\\me\\AppData\\Local\\ShareX\\PersonalPath.cfg"
    ));
    assert!(!migrate_legacy_personal_path_config(&env));
    assert_eq!(
        resolve_personal_folder(&env, &request()).folder.as_deref(),
        Some("D:\\Data")
    );
}

/// Covers: [F-APP-06]
#[test]
fn keeps_an_existing_new_config_when_migrating() {
    // Ported: $TS paths-and-folders.test.ts "keeps an existing new config when migrating"
    let fs = MemoryFs::default();
    fs.write("C:\\Users\\me\\AppData\\Local\\ShareX\\PersonalPath.cfg", "old");
    fs.write("C:\\Users\\me\\Documents\\ShareX\\PersonalPath.cfg", "new");
    let env = environment(&fs, Platform::Windows);
    migrate_legacy_personal_path_config(&env);
    assert_eq!(
        fs.read_text("C:\\Users\\me\\Documents\\ShareX\\PersonalPath.cfg")
            .as_deref(),
        Some("new")
    );
}

/// Covers: [F-APP-06]
#[test]
fn write_config_is_a_no_op_when_unchanged() {
    // Ported: $TS paths-and-folders.test.ts "WriteConfig is a no-op when unchanged"
    let fs = MemoryFs::default();
    let env = environment(&fs, Platform::Linux);
    assert!(!write_personal_path_config(&env, ""));
    assert!(write_personal_path_config(&env, "/data"));
    assert!(!write_personal_path_config(&env, " /DATA "));
    assert!(write_personal_path_config(&env, ""));
    assert_eq!(
        fs.read_text("/home/me/Documents/ShareX/PersonalPath.cfg")
            .as_deref(),
        Some("")
    );
}

/// Covers: [F-APP-08]
#[test]
fn layers_machine_over_user_and_defaults_to_false() {
    // Ported: $TS paths-and-folders.test.ts "layers machine over user and defaults to false"
    let machine = PolicyLayer {
        disable_upload: Some(true),
        ..PolicyLayer::default()
    };
    let user = PolicyLayer {
        disable_upload: Some(false),
        disable_logging: Some(true),
        ..PolicyLayer::default()
    };
    let merged = merge_policy_layers(&machine, &user);
    assert!(!merged.disable_update_check && merged.disable_upload && merged.disable_logging);
    let user_path = PolicyLayer {
        personal_path: Some("/u".to_owned()),
        ..PolicyLayer::default()
    };
    assert_eq!(
        merge_policy_layers(&PolicyLayer::default(), &user_path)
            .personal_path
            .as_deref(),
        Some("/u")
    );
}

/// Covers: [F-APP-08]
#[test]
fn parses_the_linux_policy_file_leniently() {
    // Ported: $TS paths-and-folders.test.ts "parses the Linux policy file leniently"
    let parsed =
        parse_policy_json(r#"{"DisableUpload":true,"PersonalPath":"/srv","DisableLogging":"yes","Other":1}"#);
    assert_eq!(
        parsed,
        PolicyLayer {
            disable_upload: Some(true),
            personal_path: Some("/srv".to_owned()),
            ..PolicyLayer::default()
        }
    );
    assert_eq!(parse_policy_json("not json"), PolicyLayer::default());
    assert_eq!(parse_policy_json("[]"), PolicyLayer::default());
}

/// Covers: [F-APP-08]
#[test]
fn platforms_without_a_source_or_a_failing_source_have_no_policies() {
    // Ported: $TS paths-and-folders.test.ts "platforms without a source, or a failing source, have no policies"
    assert_eq!(read_policies(None), PolicyLayer::default());
    let failing = || Err("x".to_owned());
    assert_eq!(read_policies(Some(&failing)), PolicyLayer::default());
    let working = || {
        Ok(PolicyLayer {
            disable_upload: Some(true),
            ..PolicyLayer::default()
        })
    };
    assert_eq!(read_policies(Some(&working)).disable_upload, Some(true));
}

/// 2024-03-09 is in week 10 under FirstDay/Monday (Jan 1 2024 is a Monday → week 1 = Jan 1–7).
const MARCH_9_2024_NOON_MS: i64 = 1_709_985_600_000;

/// Covers: [F-SET-11]
#[test]
fn names_weekly_backups_like_the_original() {
    // Ported: $TS paths-and-folders.test.ts "names weekly backups like the original"
    assert_eq!(
        weekly_backup_name("ApplicationConfig.json", MARCH_9_2024_NOON_MS, 0),
        "ApplicationConfig-2024-03-W10.json"
    );
    // 2024-01-03 00:00 UTC
    assert_eq!(
        weekly_backup_name("HotkeysConfig.json", 1_704_240_000_000, 0),
        "HotkeysConfig-2024-01-W01.json"
    );
}

/// Covers: [F-SET-11]
#[test]
fn computes_first_day_monday_weeks_including_partial_first_weeks() {
    // Ported: $TS paths-and-folders.test.ts "computes FirstDay/Monday weeks including partial first weeks"
    // Sunday: week 1 is one day long
    assert_eq!(week_of_year_first_day_monday(2023, 1, 1), 1);
    assert_eq!(week_of_year_first_day_monday(2023, 1, 2), 2);
    assert_eq!(week_of_year_first_day_monday(2024, 12, 31), 53);
    assert_eq!(week_of_year_first_day_monday(2024, 1, 7), 1);
    assert_eq!(week_of_year_first_day_monday(2024, 1, 8), 2);
}

/// Covers: [F-PIPE-31]
#[test]
fn builds_the_name_clock_with_zone_offsets_across_day_boundaries() {
    // Ported: $TS paths-and-folders.test.ts "builds the name clock with zone offsets across day boundaries"
    // 2024-12-31 23:30:15.007 UTC, two hours east
    let epoch_ms = 1_735_687_815_007;
    let clock = name_clock_at(epoch_ms, 120);
    assert_eq!(
        (
            clock.year,
            clock.month,
            clock.day,
            clock.hour,
            clock.minute,
            clock.second,
            clock.millisecond,
            clock.day_of_week
        ),
        (2025, 1, 1, 1, 30, 15, 7, 3)
    );
    assert_eq!(clock.unix_seconds, 1_735_687_815);
    let before_epoch = name_clock_at(0, -300);
    assert_eq!(
        (
            before_epoch.year,
            before_epoch.month,
            before_epoch.day,
            before_epoch.hour
        ),
        (1969, 12, 31, 19)
    );
}

/// Covers: [F-SET-06] [F-SET-11]
#[test]
fn lists_load_candidates_and_picks_the_newest_weekly_backup() {
    // Ported: $TS paths-and-folders.test.ts "lists load candidates and picks the newest weekly backup"
    let names = [
        "ApplicationConfig-2024-01-W02.json",
        "ApplicationConfig-2024-03-W10.json",
        "HotkeysConfig-2024-05-W20.json",
        "ApplicationConfig.json",
    ];
    assert_eq!(
        newest_weekly_backup(&names, "ApplicationConfig.json").as_deref(),
        Some("ApplicationConfig-2024-03-W10.json")
    );
    assert_eq!(newest_weekly_backup(&[], "ApplicationConfig.json"), None);
    assert_eq!(
        load_candidates("/p/ApplicationConfig.json", Some("/p/Backup"), &names, "/"),
        [
            "/p/ApplicationConfig.json",
            "/p/ApplicationConfig.json.temp",
            "/p/Backup/ApplicationConfig.json",
            "/p/Backup/ApplicationConfig-2024-03-W10.json"
        ]
    );
    assert_eq!(
        load_candidates("/p/a.json", None, &[], "/"),
        ["/p/a.json", "/p/a.json.temp"]
    );
}

/// Covers: [F-SET-17]
#[test]
fn selects_files_to_delete_by_newest_first_keep_count() {
    // Ported: $TS paths-and-folders.test.ts "selects files to delete by newest-first keep count"
    let mut files: Vec<BackupFile> = (1..=4)
        .map(|n| BackupFile {
            name: format!("ApplicationConfig-{n}.json"),
            modified_ms: n * 1000,
        })
        .collect();
    files.push(BackupFile {
        name: "Other.json".to_owned(),
        modified_ms: 0,
    });
    assert_eq!(
        select_files_to_delete(&files, "ApplicationConfig-*.json", 2),
        ["ApplicationConfig-2.json", "ApplicationConfig-1.json"]
    );
    assert_eq!(
        select_files_to_delete(&files, "ApplicationConfig-*.json", 0).len(),
        4
    );
    assert_eq!(
        select_files_to_delete(&files, "ApplicationConfig-*.json", -5).len(),
        4
    );
    assert!(matches_pattern("History-2024.json", "History-*.json"));
    assert!(!matches_pattern("History.json", "History-*.json"));
    assert_eq!(BACKUP_PATTERNS.len(), 4);
}

/// Covers: [F-SET-17] [FS-02-07]
#[test]
fn cleans_temp_backups_and_logs_per_the_settings() {
    // Ported: $TS paths-and-folders.test.ts "cleans temp, backups and logs per the settings"
    let fs = MemoryFs::default();
    let api = PathApi::new(Platform::Linux);
    // Four weeks in a row
    for n in 1..=4 {
        fs.now.set(n * 1000);
        fs.write(&format!("/p/Backup/UploadersConfig-{n}.json"), "x");
        fs.write(&format!("/p/Logs/ShareX-Log-2024-0{n}.txt"), "x");
    }
    fs.write("/tmp/ShareX/leftover.bin", "x");
    let base = CleanupSettings {
        cleanup_keep_file_count: 2,
        auto_cleanup_backup_files: false,
        auto_cleanup_log_files: false,
        backup_folder: "/p/Backup".to_owned(),
        logs_folder: "/p/Logs".to_owned(),
        temp_folder: "/tmp/ShareX".to_owned(),
    };
    assert_eq!(cleanup(&fs, &api, &base), ["/tmp/ShareX"]);
    let mut deleted = cleanup(
        &fs,
        &api,
        &CleanupSettings {
            auto_cleanup_backup_files: true,
            auto_cleanup_log_files: true,
            ..base
        },
    );
    deleted.sort();
    assert_eq!(
        deleted,
        [
            "/p/Backup/UploadersConfig-1.json",
            "/p/Backup/UploadersConfig-2.json",
            "/p/Logs/ShareX-Log-2024-01.txt",
            "/p/Logs/ShareX-Log-2024-02.txt"
        ]
    );
}

// Edge cases required by convention §17.2.

/// Covers: [F-APP-05]
#[test]
fn paths_handle_roots_unc_relative_dots_and_empty_input() {
    let win = PathApi::new(Platform::Windows);
    let posix = PathApi::new(Platform::Linux);
    // ".." never climbs above a root and an empty relative result is "."
    assert_eq!(win.join(&["C:\\", "..", "x"]), "C:\\x");
    assert_eq!(posix.join(&["a", ".."]), ".");
    assert_eq!(posix.join(&[]), ".");
    // UNC roots survive and a bare drive is not absolute
    assert_eq!(win.normalize("\\\\srv\\share\\a\\..\\b"), "\\\\srv\\share\\b");
    assert!(!win.is_absolute("C:"));
    assert!(win.is_absolute("\\\\srv\\share"));
    assert_eq!(posix.basename("/a/b/"), "b");
    assert_eq!(posix.dirname("name"), ".");
}

/// Covers: [F-APP-05]
#[test]
fn variables_ignore_stray_percent_signs_and_prefer_special_folders_over_the_environment() {
    // A special folder and an environment variable with the same name
    let mut ctx = VariableContext::default();
    ctx.special_folders
        .insert("Same".to_owned(), "special".to_owned());
    ctx.env.insert("SAME".to_owned(), "env".to_owned());
    // The special folder wins and the stray percent sign stays
    assert_eq!(expand_folder_variables("100% %Same% %", &ctx), "100% special %");
    // An empty variable name is not a variable
    assert_eq!(expand_folder_variables("%%", &ctx), "%%");
    // Empty input stays empty
    assert_eq!(expand_folder_variables("", &ctx), "");
}

/// Covers: [F-APP-05] [F-SET-17]
#[test]
fn weeks_months_and_leap_days_and_negative_keep_counts_hold_at_boundaries() {
    // 2024-02-29 (leap day, Thursday) is in week 9; 2024-12-30 (Monday) starts week 53
    assert_eq!(week_of_year_first_day_monday(2024, 2, 29), 9);
    assert_eq!(week_of_year_first_day_monday(2024, 12, 30), 53);
    // The clock of a leap day
    let clock = name_clock_at(1_709_164_800_000, 0);
    assert_eq!(
        (clock.year, clock.month, clock.day, clock.day_of_week),
        (2024, 2, 29, 4)
    );
    // The newest backup is compared by ordinal text, so W10 > W02 and a longer name wins a tie prefix
    let names = ["a-2024-03-W02.json", "a-2024-03-W10.json"];
    assert_eq!(
        newest_weekly_backup(&names, "a.json").as_deref(),
        Some("a-2024-03-W10.json")
    );
    // Patterns are case-insensitive and `?` matches one character
    assert!(matches_pattern("HISTORY-1.JSON", "history-?.json"));
    assert!(!matches_pattern("History-12.json", "History-?.json"));
}
