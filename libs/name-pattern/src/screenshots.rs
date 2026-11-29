//! The screenshots folder of a task: the parent folder (custom path with a secondary fallback), the dated sub-folder
//! and the folder the "Open screenshots folder" job opens.
//!
//! Original: `AppPaths.ScreenshotsParentFolder`, `TaskHelpers.GetScreenshotsFolder` and `OpenScreenshotsFolder`.
//! Ported from: `$TS features/naming/file-names.ts` (`screenshotsParentFolder`, `getScreenshotsFolder`,
//! `screenshotsFolderToOpen`). The path rules and the file system arrive through [`FolderPaths`], so this library
//! stays free of the settings and OS layers.

use crate::clock::name_clock_at;
use crate::error::NameError;
use crate::evaluate::{NameParserContext, NameParserType, parse_name_pattern};
use crate::naming::{NamingEnv, NamingMetadata};
use crate::random::PatternRandom;

/// The path rules and the one file-system question the folder functions need.
pub trait FolderPaths {
    /// Joins path parts with the platform separator.
    fn join(&self, parts: &[&str]) -> String;
    /// Expands `%Variable%`s and anchors a relative path at the executable folder.
    fn absolute(&self, path: &str) -> String;
    /// True when the directory exists.
    fn directory_exists(&self, path: &str) -> bool;
}

/// The `ApplicationConfig` values of the screenshots folder.
#[derive(Clone, Debug, Default)]
pub struct ScreenshotsAppSettings {
    /// `UseCustomScreenshotsPath`.
    pub use_custom_screenshots_path: bool,
    /// `CustomScreenshotsPath`.
    pub custom_screenshots_path: String,
    /// `CustomScreenshotsPath2`: used while the first one is missing.
    pub custom_screenshots_path2: String,
    /// `SaveImageSubFolderPattern`.
    pub save_image_sub_folder_pattern: String,
    /// `SaveImageSubFolderPatternWindow`: used when a window title is known.
    pub save_image_sub_folder_pattern_window: String,
    /// `NameParserAutoIncrementNumber`.
    pub name_parser_auto_increment_number: i64,
}

/// The `TaskSettings` values of the screenshots folder.
#[derive(Clone, Debug, Default)]
pub struct ScreenshotsTaskSettings {
    /// `OverrideScreenshotsFolder`.
    pub override_screenshots_folder: bool,
    /// `ScreenshotsFolder`: a file-path pattern replacing the whole folder.
    pub screenshots_folder: String,
}

/// Original: `AppPaths.ScreenshotsParentFolder`: the primary custom path, the secondary one when the primary is
/// missing, else `<personal>/Screenshots`.
pub fn screenshots_parent_folder(
    app: &ScreenshotsAppSettings,
    paths: &dyn FolderPaths,
    personal_folder: &str,
) -> String {
    // Custom path off: the default folder below
    if app.use_custom_screenshots_path {
        let primary = app.custom_screenshots_path.as_str();
        let fallback = app.custom_screenshots_path2.as_str();
        // A set primary path is tried first
        if !primary.is_empty() {
            let expanded = paths.absolute(primary);
            // Without a fallback, or when the primary exists, the primary wins
            if fallback.is_empty() || paths.directory_exists(&expanded) {
                return expanded;
            }
        }
        // Primary missing: try the secondary path
        if !fallback.is_empty() {
            let expanded = paths.absolute(fallback);
            // Only an existing secondary folder replaces the default
            if paths.directory_exists(&expanded) {
                return expanded;
            }
        }
    }
    paths.join(&[personal_folder, "Screenshots"])
}

/// A file-path name context at the current instant (no custom time zone).
fn path_context<'a>(
    env: &NamingEnv<'a>,
    counter: i64,
    metadata: Option<&NamingMetadata>,
) -> Result<NameParserContext<'a>, NameError> {
    let now = env.clock.now_ms();
    let md = metadata.cloned().unwrap_or_default();
    Ok(NameParserContext {
        // Folder patterns use the FilePath parser type (tokens like %y are path-safe)
        kind: NameParserType::FilePath,
        clock: name_clock_at(now, env.clock.time_zone_offset_minutes(now, None))?,
        auto_increment_number: counter,
        image_width: md.image_width,
        image_height: md.image_height,
        window_title: md.window_title,
        process_name: md.process_name,
        user_name: env.user_name.clone(),
        user_domain_name: env.user_domain_name.clone(),
        machine_name: env.machine_name.clone(),
        new_line: env.new_line.clone(),
        platform: Some(env.platform),
        allow_file_read: false,
        read_random_line: env.read_random_line,
        ..NameParserContext::default()
    })
}

/// Original: `TaskHelpers.GetScreenshotsFolder`: the task's folder pattern when overridden, else
/// `<screenshots parent>/<sub-folder pattern>`; variables expanded and relative results anchored at the exe folder.
pub fn get_screenshots_folder(
    env: &NamingEnv<'_>,
    paths: &dyn FolderPaths,
    personal_folder: &str,
    app: &ScreenshotsAppSettings,
    task: Option<&ScreenshotsTaskSettings>,
    metadata: Option<&NamingMetadata>,
    random: &mut dyn PatternRandom,
) -> Result<String, NameError> {
    // 1. Folder patterns use the FilePath parser type
    let ctx = path_context(env, app.name_parser_auto_increment_number, metadata)?;
    // The workflow override or the default layout
    let folder = match task {
        // Workflow override: the whole folder is a file-path pattern
        Some(t) if t.override_screenshots_folder && !t.screenshots_folder.is_empty() => {
            parse_name_pattern(&t.screenshots_folder, &ctx, random)?.text
        }
        // 2. Default layout: <screenshots root>/<sub-folder pattern>, with the window pattern when a title exists
        _ => {
            let has_title = metadata
                .and_then(|m| m.window_title.as_deref())
                .is_some_and(|t| !t.is_empty());
            // The window pattern needs both a pattern and a window title
            let pattern = if !app.save_image_sub_folder_pattern_window.is_empty() && has_title {
                &app.save_image_sub_folder_pattern_window
            } else {
                &app.save_image_sub_folder_pattern
            };
            let sub = parse_name_pattern(pattern, &ctx, random)?.text;
            paths.join(&[&screenshots_parent_folder(app, paths, personal_folder), &sub])
        }
    };
    // 3. Expand variables and anchor relative results at the executable folder
    Ok(paths.absolute(&folder))
}

/// Original: `TaskHelpers.OpenScreenshotsFolder`: today's folder when it exists, else the screenshots parent folder.
pub fn screenshots_folder_to_open(
    env: &NamingEnv<'_>,
    paths: &dyn FolderPaths,
    personal_folder: &str,
    app: &ScreenshotsAppSettings,
    task: Option<&ScreenshotsTaskSettings>,
    random: &mut dyn PatternRandom,
) -> Result<String, NameError> {
    let folder = get_screenshots_folder(env, paths, personal_folder, app, task, None, random)?;
    // The dated sub-folder only exists after the first capture of the day: fall back to its parent
    Ok(if paths.directory_exists(&folder) {
        folder
    } else {
        screenshots_parent_folder(app, paths, personal_folder)
    })
}
