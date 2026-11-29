//! The screenshots-folder functions of `$TS features/naming/file-names.ts`.
//! Ported from: `$TS packages/core/test/services/history-notification-clipboard.test.ts` ("naming [FS-06-06]").

use sx_config::paths::{PathApi, VariableContext, get_absolute_path};
use sx_config::platform::Platform;
use sx_name_pattern::screenshots::{
    FolderPaths, ScreenshotsAppSettings, ScreenshotsTaskSettings, get_screenshots_folder,
    screenshots_folder_to_open, screenshots_parent_folder,
};
use sx_name_pattern::{NamePlatform, NamingClock, NamingEnv, NamingMetadata, SeededRandom, unique_file_name};

/// 2024-03-09 15:04:05 UTC.
struct March9;

impl NamingClock for March9 {
    fn now_ms(&self) -> i64 {
        1_710_000_245_000
    }
    fn time_zone_offset_minutes(&self, _at_ms: i64, _zone: Option<&str>) -> i32 {
        0
    }
}

/// Linux path rules over a set of existing directories (the `$TS` `folderEnv`).
struct Fs {
    api: PathApi,
    variables: VariableContext,
    existing: Vec<String>,
}

impl FolderPaths for Fs {
    fn join(&self, parts: &[&str]) -> String {
        self.api.join(parts)
    }
    fn absolute(&self, path: &str) -> String {
        get_absolute_path(path, "/opt/sx", &self.api, &self.variables)
    }
    fn directory_exists(&self, path: &str) -> bool {
        self.existing.iter().any(|p| p == path)
    }
}

const PERSONAL: &str = "/home/me/Documents/ShareX";

fn fs(existing: &[&str]) -> Fs {
    Fs {
        api: PathApi::new(Platform::Linux),
        variables: VariableContext::default(),
        existing: existing.iter().map(|p| (*p).to_owned()).collect(),
    }
}

fn env(clock: &March9) -> NamingEnv<'_> {
    NamingEnv {
        clock,
        platform: NamePlatform::Linux,
        user_name: Some("me".to_owned()),
        user_domain_name: None,
        machine_name: Some("pc".to_owned()),
        new_line: None,
        read_random_line: None,
    }
}

/// The `createApplicationConfig()` defaults of the folder values.
fn app() -> ScreenshotsAppSettings {
    ScreenshotsAppSettings {
        save_image_sub_folder_pattern: "%y-%mo".to_owned(),
        ..ScreenshotsAppSettings::default()
    }
}

fn folder(
    app: &ScreenshotsAppSettings,
    task: Option<&ScreenshotsTaskSettings>,
    title: Option<(&str, &str)>,
) -> String {
    let md = title.map(|(t, p)| NamingMetadata {
        window_title: Some(t.to_owned()),
        process_name: Some(p.to_owned()),
        ..NamingMetadata::default()
    });
    get_screenshots_folder(
        &env(&March9),
        &fs(&[]),
        PERSONAL,
        app,
        task,
        md.as_ref(),
        &mut SeededRandom::new(3),
    )
    .unwrap_or_default()
}

/// Covers: [F-PIPE-28]
#[test]
fn screenshots_folder_personal_screenshots_dated_window_pattern_and_workflow_override() {
    // Scenario: default layout, the window pattern, then the workflow override on and off
    let plain = app();
    assert_eq!(
        folder(&plain, None, None),
        "/home/me/Documents/ShareX/Screenshots/2024-03"
    );
    let with_window = ScreenshotsAppSettings {
        save_image_sub_folder_pattern_window: "%pn/%y".to_owned(),
        ..app()
    };
    // The window pattern applies only when a title is known
    assert_eq!(
        folder(&with_window, None, Some(("x", "app"))),
        "/home/me/Documents/ShareX/Screenshots/app/2024"
    );
    assert_eq!(
        folder(&with_window, None, None),
        "/home/me/Documents/ShareX/Screenshots/2024-03"
    );
    let over = |on| ScreenshotsTaskSettings {
        override_screenshots_folder: on,
        screenshots_folder: "/data/%y".to_owned(),
    };
    assert_eq!(folder(&plain, Some(&over(true)), None), "/data/2024");
    assert_eq!(
        folder(&plain, Some(&over(false)), None),
        "/home/me/Documents/ShareX/Screenshots/2024-03"
    );
    // An override with an empty folder falls back to the default layout
    let empty = ScreenshotsTaskSettings {
        override_screenshots_folder: true,
        screenshots_folder: String::new(),
    };
    assert_eq!(
        folder(&plain, Some(&empty), None),
        "/home/me/Documents/ShareX/Screenshots/2024-03"
    );
}

/// Covers: [FS-06-06]
#[test]
fn open_screenshots_folder_opens_todays_folder_or_the_parent_while_it_does_not_exist() {
    // Scenario: RF-02: nothing exists yet, then today's folder exists
    let clock = March9;
    let open = |existing: &[&str]| {
        screenshots_folder_to_open(
            &env(&clock),
            &fs(existing),
            PERSONAL,
            &app(),
            None,
            &mut SeededRandom::new(3),
        )
        .unwrap_or_default()
    };
    assert_eq!(open(&[]), "/home/me/Documents/ShareX/Screenshots");
    assert_eq!(
        open(&["/home/me/Documents/ShareX/Screenshots/2024-03"]),
        "/home/me/Documents/ShareX/Screenshots/2024-03"
    );
}

/// Covers: [F-PIPE-28]
#[test]
fn custom_screenshots_path_with_a_secondary_fallback() {
    // Scenario: only /mnt/second exists
    let files = fs(&["/mnt/second"]);
    let base = ScreenshotsAppSettings {
        use_custom_screenshots_path: true,
        ..app()
    };
    let parent = |first: &str, second: &str| {
        let a = ScreenshotsAppSettings {
            custom_screenshots_path: first.to_owned(),
            custom_screenshots_path2: second.to_owned(),
            ..base.clone()
        };
        screenshots_parent_folder(&a, &files, PERSONAL)
    };
    // 1. The missing primary yields to the existing secondary; an existing primary wins over a missing secondary
    assert_eq!(parent("/mnt/first", "/mnt/second"), "/mnt/second");
    assert_eq!(parent("/mnt/second", "/mnt/other"), "/mnt/second");
    // 2. Without a secondary the primary is used even when it is missing
    assert_eq!(parent("/mnt/missing", ""), "/mnt/missing");
    // 3. Both missing, or no path at all: the default folder
    assert_eq!(
        parent("/mnt/first", "/nowhere"),
        "/home/me/Documents/ShareX/Screenshots"
    );
    assert_eq!(parent("", ""), "/home/me/Documents/ShareX/Screenshots");
    // 4. The custom path is ignored while the switch is off
    let off = ScreenshotsAppSettings {
        custom_screenshots_path: "/mnt/second".to_owned(),
        ..app()
    };
    assert_eq!(
        screenshots_parent_folder(&off, &files, PERSONAL),
        "/home/me/Documents/ShareX/Screenshots"
    );
}

/// Covers: [FS-06-06]
#[test]
fn unique_file_names_start_at_two_and_continue_an_existing_suffix() {
    // Original: GetUniqueFilePath starts at (2) and continues an existing " (n)" suffix
    let taken = ["a.png", "a (2).png", "noext", "c (5).png"];
    let exists = |n: &str| taken.contains(&n);
    assert_eq!(unique_file_name("a.png", exists), "a (3).png");
    assert_eq!(unique_file_name("b.png", exists), "b.png");
    assert_eq!(unique_file_name("noext", exists), "noext (2)");
    assert_eq!(unique_file_name("c (5).png", exists), "c (6).png");
}
