//! File names for tasks: which pattern applies, the clock zone, and the extension.
//!
//! Original: `TaskHelpers.GetFileName` (flow 06 §8, §12). Ported from: `$TS features/naming/file-names.ts`
//! (`getFileName`, `previewNamePattern`). The screenshot-folder helpers of the same `$TS` file need the settings and
//! path model and live with `libs/config` (R2-04).

use crate::clock::name_clock_at;
use crate::error::NameError;
use crate::evaluate::{NameParserContext, NameParserType, RandomLineReader, parse_name_pattern};
use crate::file_names::NamePlatform;
use crate::random::{PatternRandom, SeededRandom};

/// Default `NameFormatPattern` of a task.
pub const DEFAULT_NAME_PATTERN: &str = "%ra{10}";

/// Time source of the naming code; the zone offset is resolved by the caller (no time-zone database in the library).
pub trait NamingClock {
    /// Current instant in milliseconds since the Unix epoch.
    fn now_ms(&self) -> i64;
    /// Offset in minutes east of UTC at `at_ms` for the IANA `zone`, or for the local zone when `zone` is `None`.
    fn time_zone_offset_minutes(&self, at_ms: i64, zone: Option<&str>) -> i32;
}

/// Environment of a naming call.
pub struct NamingEnv<'a> {
    /// Time source.
    pub clock: &'a dyn NamingClock,
    /// Target file system.
    pub platform: NamePlatform,
    /// User name for `%un`.
    pub user_name: Option<String>,
    /// User domain for `%uln`.
    pub user_domain_name: Option<String>,
    /// Machine name for `%cn`.
    pub machine_name: Option<String>,
    /// New line for `%n`.
    pub new_line: Option<String>,
    /// File reader of `%rf` (naming never enables file reads; kept for previews).
    pub read_random_line: Option<RandomLineReader<'a>>,
}

/// The task settings naming reads (`TaskSettings.UploadSettings` and `AdvancedSettings`).
#[derive(Clone, Debug)]
pub struct NamingSettings {
    /// `NameFormatPattern`.
    pub name_format_pattern: String,
    /// `NameFormatPatternActiveWindow`; used when a window title is known.
    pub name_format_pattern_active_window: String,
    /// `UseCustomTimeZone`.
    pub use_custom_time_zone: bool,
    /// `CustomTimeZone`: an IANA zone id.
    pub custom_time_zone: String,
    /// `NamePatternMaxLength` (0 = none).
    pub name_pattern_max_length: usize,
    /// `NamePatternMaxTitleLength` (0 = none).
    pub name_pattern_max_title_length: usize,
}

impl Default for NamingSettings {
    fn default() -> Self {
        Self {
            name_format_pattern: DEFAULT_NAME_PATTERN.to_owned(),
            name_format_pattern_active_window: String::new(),
            use_custom_time_zone: false,
            custom_time_zone: String::new(),
            name_pattern_max_length: 0,
            name_pattern_max_title_length: 0,
        }
    }
}

/// What is known about the captured item.
#[derive(Clone, Debug, Default)]
pub struct NamingMetadata {
    /// Window title for `%t`.
    pub window_title: Option<String>,
    /// Process name for `%pn`.
    pub process_name: Option<String>,
    /// Image width.
    pub image_width: i64,
    /// Image height.
    pub image_height: i64,
}

/// A generated file name and the new counter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileNameResult {
    /// The file name with its extension.
    pub file_name: String,
    /// Written back to `ApplicationConfig.NameParserAutoIncrementNumber`.
    pub auto_increment_number: i64,
}

/// Pattern = `NameFormatPatternActiveWindow` when a window title is known and the pattern is set, else
/// `NameFormatPattern`; the extension is appended after parsing.
pub fn get_file_name(
    env: &NamingEnv<'_>,
    settings: &NamingSettings,
    auto_increment_number: i64,
    extension: Option<&str>,
    metadata: Option<&NamingMetadata>,
    random: &mut dyn PatternRandom,
) -> Result<FileNameResult, NameError> {
    // 1. Original: UseCustomTimeZone + CustomTimeZone: the name clock reads the chosen zone instead of the local one
    let zone = (settings.use_custom_time_zone && !settings.custom_time_zone.is_empty())
        .then_some(settings.custom_time_zone.as_str());
    let now = env.clock.now_ms();
    let clock = name_clock_at(now, env.clock.time_zone_offset_minutes(now, zone))?;
    let md = metadata.cloned().unwrap_or_default();
    let ctx = NameParserContext {
        kind: NameParserType::FileName,
        clock,
        auto_increment_number,
        max_name_length: settings.name_pattern_max_length,
        max_title_length: settings.name_pattern_max_title_length,
        image_width: md.image_width,
        image_height: md.image_height,
        window_title: md.window_title.clone(),
        process_name: md.process_name,
        user_name: env.user_name.clone(),
        user_domain_name: env.user_domain_name.clone(),
        machine_name: env.machine_name.clone(),
        new_line: env.new_line.clone(),
        platform: Some(env.platform),
        // Task naming never reads files: %rf is for trusted previews only
        allow_file_read: false,
        read_random_line: env.read_random_line,
        ..NameParserContext::default()
    };
    // 2. The window-specific pattern applies only when a window title is known
    let has_title = md.window_title.as_deref().is_some_and(|t| !t.is_empty());
    // The window-specific pattern wins only with a known, non-empty title
    let pattern = if !settings.name_format_pattern_active_window.is_empty() && has_title {
        &settings.name_format_pattern_active_window
    } else {
        &settings.name_format_pattern
    };
    // 3. Parse the tokens, then append the extension (with exactly one dot)
    let parsed = parse_name_pattern(pattern, &ctx, random)?;
    // Exactly one dot between the name and a non-empty extension
    let ext = match extension {
        Some(e) if !e.is_empty() => format!(".{}", e.strip_prefix('.').unwrap_or(e)),
        _ => String::new(),
    };
    Ok(FileNameResult {
        file_name: format!("{}{ext}", parsed.text),
        auto_increment_number: parsed.auto_increment_number,
    })
}

/// Live preview of a name pattern in the settings windows: sample window, process and image size, a fixed counter.
pub fn preview_name_pattern(
    pattern: &str,
    now_ms: i64,
    utc_offset_minutes: i32,
    kind: NameParserType,
) -> Result<String, NameError> {
    // Preview values are fixed so the live preview is stable while typing
    let ctx = NameParserContext {
        kind,
        clock: name_clock_at(now_ms, utc_offset_minutes)?,
        image_width: 1920,
        image_height: 1080,
        window_title: Some("Window title".to_owned()),
        process_name: Some("explorer".to_owned()),
        user_name: Some("user".to_owned()),
        machine_name: Some("PC".to_owned()),
        is_preview_mode: true,
        ..NameParserContext::default()
    };
    // Seed 1 keeps random tokens stable between keystrokes
    parse_name_pattern(pattern, &ctx, &mut SeededRandom::new(1)).map(|r| r.text)
}
