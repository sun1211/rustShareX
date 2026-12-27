//! The image steps: beautify, effects, annotate, copy, pin, print, encode, save, thumbnail and the recovery copy.
//!
//! Ported from: `$TS image-pipeline-service.ts` (`registerImageStepExecutors`) and `image-task-service.ts`.

use crate::model::{AwaitKind, Decision, Outcome, StepReport, StepSpec};
use crate::pipeline::PipelineSettings;
use crate::pipeline::store::{Encoded, HookError, Pipeline};
use crate::registry::StepCx;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_beautify::{ThumbnailSettings, create_thumbnail};
use sx_codecs::{JpegOptions, JpegSubsampling, PngOptions, encode_jpeg, encode_png, prepare_image};
use sx_contracts::flags::FileExistAction;
use sx_name_pattern::{
    FileNameResult, NameParserContext, NameParserType, NamePlatform, NamingClock, NamingEnv, NamingSettings,
    PatternRandom, get_file_name, name_clock_at, parse_name_pattern,
};
use sx_pipeline_plan::{
    FileExistsDecision, FileExistsOutcome, PathParts, THUMBNAIL_JPEG_QUALITY, resolve_existing_file,
    thumbnail_file_name,
};
use sx_platform::error::PlatformResult;
use sx_platform::time::Clock;
use sx_raster::RgbaImage;

/// The task has no pixels: it was never captured here, or it ended already.
pub(crate) fn missing() -> StepReport {
    StepReport::fail("The capture is no longer available")
}

/// A step whose work nobody provides: the task goes on.
pub(crate) fn skipped(what: &str) -> StepReport {
    StepReport {
        status_text: Some(format!("{what} skipped")),
        ..StepReport::done()
    }
}

/// A hook result as a step report; `apply` takes the successful value.
pub(crate) fn from_hook<T>(
    what: &str,
    result: Result<T, HookError>,
    apply: impl FnOnce(T) -> StepReport,
) -> StepReport {
    // The three ways a hook can end.
    match result {
        Ok(value) => apply(value),
        Err(HookError::Unavailable) => skipped(what),
        Err(HookError::Failed(text)) => StepReport::fail(&text),
    }
}

/// The clock of the file names.
struct NameClock(Arc<dyn Clock>);

impl NamingClock for NameClock {
    fn now_ms(&self) -> i64 {
        i64::try_from(self.0.now_ms()).unwrap_or(i64::MAX)
    }

    fn time_zone_offset_minutes(&self, _at_ms: i64, _zone: Option<&str>) -> i32 {
        // Named zones need the OS database: the local offset is the best the clock knows.
        self.0.utc_offset_minutes()
    }
}

/// A small generator for the random name tokens (names need uniqueness, not secrecy).
struct NameRandom(u64);

impl NameRandom {
    fn step(&mut self) -> u64 {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

impl PatternRandom for NameRandom {
    fn next_int(&mut self, max: usize) -> usize {
        // An empty range has only 0.
        if max == 0 {
            return 0;
        }
        (self.step() % max as u64) as usize
    }

    fn guid(&mut self) -> String {
        let (a, b) = (self.step(), self.step());
        let hex = format!("{a:016x}{b:016x}");
        format!(
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        )
    }
}

/// Path operations on the host's separators.
struct HostParts;

impl PathParts for HostParts {
    fn join(&self, dir: &str, name: &str) -> String {
        Path::new(dir).join(name).to_string_lossy().into_owned()
    }

    fn dirname(&self, path: &str) -> String {
        Path::new(path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn basename(&self, path: &str) -> String {
        Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// `name` with the extension `ext` in place of its own (appended when it has none; a leading dot is no extension).
fn with_encoded_extension(name: &str, ext: &str) -> String {
    // The extension starts at the last dot that is not the first character
    let stem = match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    };
    format!("{stem}.{ext}")
}

/// The folder of a path.
pub(crate) fn dir_name(path: &str) -> String {
    HostParts.dirname(path)
}

impl Pipeline {
    /// The pixels of the task, as the executors need them. A task that let its pixels go (it failed after its file was saved)
    /// gets them back from its encoded picture, and keeps them until it ends again.
    pub(crate) fn pixels(&self, task: sx_contracts::ids::TaskId) -> Option<Arc<RgbaImage>> {
        let slot = self.slot(task)?;
        // The pixels are held: nothing to rebuild
        if let Some(image) = slot.image {
            return Some(image);
        }
        // Rebuilt from the encoded picture (the file's own bytes)
        let encoded = slot.encoded?;
        let image = Arc::new(sx_codecs::decode_image(&encoded.bytes, true).ok()?);
        let rebuilt = Arc::clone(&image);
        self.update(task, move |slot| slot.image = Some(rebuilt));
        Some(image)
    }

    /// The folder `task` is saved into: the root below which the sub-folder pattern's folder sits.
    pub(crate) fn save_folder(&self, task: sx_contracts::ids::TaskId) -> String {
        self.save_folder_of(self.settings_for(task))
    }

    /// The screenshots folder of the global settings, for what opens outside a task (the video thumbnailer's default
    /// location; original: `GetScreenshotsFolder(taskSettings)` with the default task settings).
    pub fn screenshots_folder(&self) -> String {
        // A task that brought no settings of its own follows the global ones, so these are its folder too
        self.save_folder_of(self.settings())
    }

    /// The folder a capture with these settings is saved into: the folder of the settings with its `%Variables%` expanded and a
    /// relative path anchored at the application's folder (original `FileHelpers.GetAbsolutePath(screenshotsFolder)`).
    fn save_folder_of(&self, settings: PipelineSettings) -> String {
        self.resolve_folder(&self.save_folder_text(settings))
    }

    /// The folder of the settings as written: the root, its sub-folder pattern and the run's own folder, not yet resolved.
    fn save_folder_text(&self, settings: PipelineSettings) -> String {
        // The run's own folder (`OverrideScreenshotsFolder`) is the whole folder, its text a file-path pattern
        let own = settings.override_screenshots_folder && !settings.screenshots_folder.is_empty();
        // The run's own folder stands alone; the default layout is the root with the sub-folder pattern below it
        let (pattern, root) = if own {
            (&settings.screenshots_folder, None)
        } else {
            (
                &settings.save_sub_folder_pattern,
                Some(settings.save_dir.as_str()),
            )
        };
        // Without a pattern the root is the folder
        if pattern.is_empty() {
            return settings.save_dir;
        }
        let now = self.clock.now_ms();
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        // A clock the calendar cannot show leaves the root
        let Ok(clock) = name_clock_at(now, self.clock.utc_offset_minutes()) else {
            return settings.save_dir;
        };
        let ctx = NameParserContext {
            kind: NameParserType::FilePath,
            clock,
            ..NameParserContext::default()
        };
        let mut random = NameRandom(self.clock.now_ms() | 1);
        // A pattern that cannot be parsed leaves the root too
        match parse_name_pattern(pattern, &ctx, &mut random) {
            // The sub-folder pattern sits below the root; the run's own folder replaces it
            Ok(parsed) if !parsed.text.is_empty() => match root {
                Some(root) => HostParts.join(root, &parsed.text),
                None => parsed.text,
            },
            Ok(_) | Err(_) => settings.save_dir,
        }
    }

    /// Opens today's screenshots folder, or the root it sits in while no capture made it yet (Original:
    /// `TaskHelpers.OpenScreenshotsFolder`).
    pub(crate) fn open_screenshots_folder(&self) {
        // The folder of the global settings: no task is asked for
        let today = self.save_folder_of(self.settings());
        // The dated folder only exists after the first capture of the day: then the root is shown
        let folder = if Path::new(&today).is_dir() {
            today
        } else {
            self.settings().save_dir
        };
        // The file manager failing leaves nothing to report
        let _ = self.launcher.open_path(Path::new(&folder));
    }

    /// A name from the pattern with the extension `ext`; the `%i` counter moves on when the pattern holds an increment token.
    pub(crate) fn file_name(
        &self,
        task: sx_contracts::ids::TaskId,
        ext: &str,
        window: Option<(String, String)>,
    ) -> Result<String, String> {
        // The patterns of the task's own settings, when its run brought some
        let settings = self.settings_for(task);
        self.name_with_counter(|counter| self.file_name_at(&settings, ext, window, counter))
    }

    /// The name the next capture would get, shown in a window: the `%i` counter does not move (`$TS` reads the counter
    /// for the window's name and writes it back only when the task's own name is made).
    pub(crate) fn preview_file_name(
        &self,
        task: sx_contracts::ids::TaskId,
        ext: &str,
        window: Option<(String, String)>,
    ) -> Result<String, String> {
        // The number the parser returns is dropped: looking at a name does not use it up
        self.file_name_at(&self.settings_for(task), ext, window, self.peek_counter())
            .map(|named| named.file_name)
    }

    /// A name from the pattern with the extension `ext`; the parser numbers it one past `counter`, the stored counter, and
    /// returns the counter to store.
    fn file_name_at(
        &self,
        settings: &PipelineSettings,
        ext: &str,
        window: Option<(String, String)>,
        counter: i64,
    ) -> Result<FileNameResult, String> {
        self.file_name_of(
            settings.name_pattern.clone(),
            settings.name_pattern_active_window.clone(),
            ext,
            window,
            counter,
        )
    }

    /// A name from `pattern` (no window pattern) with the extension `ext`; the `%i` counter moves on when the pattern holds
    /// an increment token. The upload of a file under `FileUploadUseNamePattern` is named like this.
    pub(crate) fn pattern_file_name(&self, pattern: &str, ext: &str) -> Result<String, String> {
        self.name_with_counter(|counter| {
            self.file_name_of(pattern.to_owned(), String::new(), ext, None, counter)
        })
    }

    /// A name from the two patterns (the second is for a captured window) with the extension `ext`; the parser numbers it
    /// one past `counter`, the stored counter, and returns the counter to store.
    fn file_name_of(
        &self,
        pattern: String,
        active_window_pattern: String,
        ext: &str,
        window: Option<(String, String)>,
        counter: i64,
    ) -> Result<FileNameResult, String> {
        // The file name is the only per-platform part of the environment.
        let env = NamingEnv {
            clock: &NameClock(Arc::clone(&self.clock)),
            // The platform names the shell's path style.
            platform: if cfg!(windows) {
                NamePlatform::Windows
            } else {
                NamePlatform::Macos
            },
            user_name: None,
            user_domain_name: None,
            machine_name: None,
            new_line: None,
            read_random_line: None,
        };
        let naming = NamingSettings {
            name_format_pattern: pattern,
            name_format_pattern_active_window: active_window_pattern,
            ..NamingSettings::default()
        };
        let mut random = NameRandom(self.clock.now_ms() | 1);
        // A window capture names the file from its title and process
        let metadata = window.map(|(title, process)| sx_name_pattern::NamingMetadata {
            window_title: Some(title),
            process_name: Some(process),
            ..sx_name_pattern::NamingMetadata::default()
        });
        get_file_name(&env, &naming, counter, Some(ext), metadata.as_ref(), &mut random)
            .map_err(|_| "The file name could not be built".to_owned())
    }

    /// Writes `bytes` to `path`, creating its folder; the write is atomic so a crash never leaves half a file.
    pub(crate) fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        // The folder may not exist yet.
        if let Some(dir) = path.parent() {
            self.fs
                .create_dir_all(dir)
                .map_err(|_| "The folder could not be created".to_owned())?;
        }
        self.fs
            .write_atomic(path, bytes, false)
            .map_err(|_| "The file could not be written".to_owned())
    }

    /// Writes a new file; a taken name gets the next free counter (the original tries five times).
    pub(crate) fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
        let parts = HostParts;
        let mut target = path.to_path_buf();
        // Another writer may take the name between the check and the write.
        for _ in 0..5 {
            // The folder may not exist yet.
            if let Some(dir) = target.parent() {
                self.fs
                    .create_dir_all(dir)
                    .map_err(|_| "The folder could not be created".to_owned())?;
            }
            // The exclusive create says whether the name was free.
            match self.fs.write_if_absent(&target, bytes) {
                Ok(true) => return Ok(target),
                Ok(false) => {
                    let dir = parts.dirname(&target.to_string_lossy());
                    let name = sx_pipeline_plan::unique_file_name(
                        &parts.basename(&target.to_string_lossy()),
                        &|n| self.fs.stat(&Path::new(&dir).join(n)).is_ok(),
                    );
                    target = Path::new(&dir).join(name);
                }
                // A real write failure stops the search.
                Err(_) => return Err("The file could not be written".to_owned()),
            }
        }
        Err("No free file name was found".to_owned())
    }
}

/// `BeautifyImage`: the editor opens with the Background panel, then continues with its picture (as `annotate`).
pub(crate) fn beautify(p: &Pipeline, s: &StepSpec, cx: &StepCx) -> StepReport {
    // The framing is made in the editor, so the answer path is the annotate step's.
    annotate(p, s, cx)
}

/// Applies the image effects of the preset the task's settings pick; an empty result stops the task quietly. With
/// `ShowImageEffectsWindowAfterCapture` the effects window asks first (`$TS` `registerImageStepExecutors`, step
/// `image-effects`).
pub(crate) fn image_effects(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A task without pixels has nothing to work on.
    let Some(image) = p.pixels(cx.task) else {
        return missing();
    };
    // The task's own presets and switches (a workflow's), else the global ones
    let settings = p.settings_for(cx.task);
    let mut selected = settings.selected_image_effect_preset;
    // 1. The window asks first when the settings say so
    if settings.show_image_effects_window_after_capture {
        // The first run asks; the run after the answer reads it
        match &cx.answer {
            // The first run: the task waits for the window
            None => return ask_effects(&settings),
            // The window's pick; text that is no index keeps the selection
            Some(Decision::Choice(text)) => {
                // Only `effects:<index>` names a preset
                if let Some(index) = effects_index_of(text) {
                    selected = i64::try_from(index).unwrap_or(i64::MAX);
                    // The caller keeps what the window left selected (`$TS` `onPresetSelected`)
                    p.hooks().effect_preset_selected(index);
                }
            }
            // Any other answer keeps the selection (the window's Cancel sends a choice, so these are stray ones)
            Some(Decision::Accept | Decision::Reject | Decision::Cancel | Decision::Path(_)) => {}
        }
    }
    // 2. A random pick looks at the list only; otherwise the selected preset when its index names one
    let random = settings.use_random_image_effect.then(|| p.next_random());
    let preset = pick_preset(&settings.image_effect_presets, selected, random);
    // 3. Apply it; no preset leaves the picture as captured
    from_hook("Image effects", p.hooks().effects(&image, preset), |new| {
        // An effect that left nothing ends the task without an error.
        let Some(new) = new else {
            return StepReport::new(Outcome::Stop);
        };
        p.update(cx.task, |slot| slot.image = Some(Arc::new(new)));
        StepReport::done()
    })
}

/// The preset to apply: with `random` (a number in [0, 1)) `presets[min(len - 1, floor(random * len))]`, none for an empty
/// list; without it the preset at `selected`, none when that is no index of the list (`$TS` `image-pipeline-service.ts`).
fn pick_preset(
    presets: &[serde_json::Value],
    selected: i64,
    random: Option<f64>,
) -> Option<&serde_json::Value> {
    // A random source decides when the switch is on; otherwise the selection does
    match random {
        Some(random) => {
            // An empty list has no last preset to cap at
            let last = presets.len().checked_sub(1)?;
            // The scaled number is never negative; a source that reaches 1.0 is capped at the last preset
            let index = ((random * presets.len() as f64).floor() as usize).min(last);
            presets.get(index)
        }
        None => usize::try_from(selected)
            .ok()
            .and_then(|index| presets.get(index)),
    }
}

/// The index an effects window answer (`effects:<index>`) names, none for any other text.
fn effects_index_of(answer: &str) -> Option<usize> {
    answer.strip_prefix("effects:")?.parse().ok()
}

/// The question of the effects window: the preset names, and the preset it starts on.
fn ask_effects(settings: &PipelineSettings) -> StepReport {
    // A preset without a name is listed by its number in the window, so the name is passed as it is stored
    let names: Vec<&str> = settings
        .image_effect_presets
        .iter()
        .map(|preset| preset["Name"].as_str().unwrap_or_default())
        .collect();
    let mut report = StepReport::new(Outcome::Await(AwaitKind::EffectsChoice));
    // A selection that names no preset starts the window on the first
    let start = usize::try_from(settings.selected_image_effect_preset).unwrap_or(0);
    report.patch.dialog = Some(json!({ "presets": names, "selected": start }));
    report
}

/// Asks the editor, then continues with its picture.
pub(crate) fn annotate(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // The first run opens the editor; the capture was persisted before this step by the I16 guard.
    match &cx.answer {
        None => StepReport::new(Outcome::Await(AwaitKind::Editor)),
        Some(Decision::Accept) => {
            // The editor's picture replaces the capture; none means it was left as it was.
            p.update(cx.task, |slot| {
                // A new picture drops the encoding made from the old one.
                if let Some(edited) = slot.edited.take() {
                    slot.image = Some(edited);
                    slot.encoded = None;
                }
            });
            StepReport::done()
        }
        // Closing the editor stops the task.
        Some(_) => StepReport::new(Outcome::Stop),
    }
}

/// Puts the picture on the clipboard: as pixels where the system library wants them, else as a PNG.
pub(crate) fn copy_image(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A task without pixels has nothing to work on.
    let Some(image) = p.pixels(cx.task) else {
        return missing();
    };
    // A PNG would only be decoded again by a clipboard that wants pixels.
    if p.clipboard.takes_pixels() {
        return copied(
            p.clipboard
                .write_pixels(image.width(), image.height(), image.data()),
        );
    }
    // The fast level: the clipboard picture is not kept.
    let options = PngOptions {
        compression_level: 1,
        ..PngOptions::default()
    };
    // A failed encode fails the step.
    let bytes = match encode_png(&image, &options) {
        Ok(result) => result.bytes.unwrap_or_default(),
        // The encoder's refusal.
        Err(_) => return StepReport::fail("The picture could not be encoded"),
    };
    copied(p.clipboard.write_image(&bytes))
}

/// The report of a clipboard write: a clipboard another program holds is an error of this step only.
fn copied(written: PlatformResult<()>) -> StepReport {
    match written {
        Ok(()) => StepReport::done(),
        Err(_) => StepReport::fail("The picture could not be copied"),
    }
}

/// Pins the picture to the screen.
pub(crate) fn pin(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A task without pixels has nothing to work on.
    let Some(image) = p.pixels(cx.task) else {
        return missing();
    };
    from_hook("Pin to screen", p.hooks().pin(&image), |()| StepReport::done())
}

/// Prints the picture.
pub(crate) fn print(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A task without pixels has nothing to work on.
    let Some(image) = p.pixels(cx.task) else {
        return missing();
    };
    from_hook("Print", p.hooks().print(&image), |()| StepReport::done())
}

/// Encodes the picture once for the file, the upload and the analysis.
pub(crate) fn encode(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A task without pixels has nothing to work on.
    let Some(image) = p.pixels(cx.task) else {
        return missing();
    };
    // The settings decide format, quality and the switch to JPEG.
    let prepared = match prepare_image(&image, &p.settings_for(cx.task).prepare()) {
        Ok(prepared) => prepared,
        Err(_) => return StepReport::fail("The picture could not be encoded"),
    };
    // The name takes the extension of the final format.
    let window = p.slot(cx.task).and_then(|s| s.window);
    // The name the user typed in the after-capture window wins over the pattern, and takes the final extension
    let named = match p.typed_name_for(cx.task) {
        Some(typed) => Ok(with_encoded_extension(&typed, prepared.extension)),
        None => p.file_name(cx.task, prepared.extension, window),
    };
    // The file name comes from the pattern; a bad pattern fails the step
    let name = match named {
        Ok(name) => name,
        // The failure text is the step result
        Err(text) => return StepReport::fail(&text),
    };
    let encoded = Encoded {
        bytes: Arc::new(prepared.bytes),
        name: name.clone(),
    };
    p.update(cx.task, |slot| slot.encoded = Some(encoded));
    let mut report = StepReport::done();
    report.patch.file_name = Some(name);
    report
}

/// The encoded picture of the task.
fn encoded(p: &Pipeline, cx: &StepCx) -> Option<Encoded> {
    p.slot(cx.task).and_then(|s| s.encoded)
}

/// The report of a task whose picture was never encoded.
fn not_encoded() -> StepReport {
    StepReport::fail("The picture was not encoded")
}

/// A report for a saved file.
fn saved(path: &Path) -> StepReport {
    let mut report = StepReport::done();
    report.patch.file_path = Some(path.to_string_lossy().into_owned());
    // The task is named by the file it saved, so a numbered name (`shot (2).png`) shows as it was written
    report.patch.file_name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    report.patch.persisted = Some(true);
    report
}

/// The report of a save that could not be written: the task fails with `text`, and a recovery copy keeps the capture.
fn failed_save(p: &Pipeline, s: &StepSpec, cx: &StepCx, text: &str) -> StepReport {
    let mut report = StepReport::fail(text);
    // X2: memory must not be the only holder. The patch is empty when the recovery folder cannot be written either.
    report.patch = persist_recovery(p, s, cx).patch;
    report
}

/// Saves the encoded picture into the save folder, honouring `FileExistAction`.
pub(crate) fn save_file(p: &Pipeline, s: &StepSpec, cx: &StepCx) -> StepReport {
    // Without encoded bytes there is nothing to save.
    let Some(enc) = encoded(p, cx) else {
        return not_encoded();
    };
    let settings = p.settings_for(cx.task);
    let target = HostParts.join(&p.save_folder(cx.task), &enc.name);
    let exists = |path: &str| p.fs.stat(Path::new(path)).is_ok();
    let answer = cx.answer.clone();
    // A free name needs no question and no resolution.
    let taken = exists(&target);
    // An existing target is questioned or counted up; a free one is used as it is.
    let path = if taken {
        let mut asked = false;
        // The window runs only for `Ask`; its answer comes back with the next run of this step.
        let outcome = resolve_existing_file(
            settings.file_exist_action,
            &target,
            &exists,
            &mut |_unique| {
                asked = true;
                // The user's pick, or a cancel while there is none yet.
                match &answer {
                    Some(Decision::Choice(c)) if c == "overwrite" => FileExistsDecision::Overwrite,
                    Some(Decision::Choice(c)) if c == "unique" => FileExistsDecision::Unique,
                    Some(Decision::Path(path)) => FileExistsDecision::Rename(path.clone()),
                    _ => FileExistsDecision::Cancel,
                }
            },
            &HostParts,
        );
        // The question is asked once; without an answer the task waits for it.
        if asked && answer.is_none() {
            let mut report = StepReport::new(Outcome::Await(AwaitKind::FileExists));
            // The window names the taken file
            report.patch.question = Some(target.clone());
            // The window needs the taken path to show it; the task waits for the answer
            return report;
        }
        // A skipped save lets the task go on without a file.
        match outcome {
            FileExistsOutcome::Write(path) => path,
            FileExistsOutcome::Skip => return skipped("Save"),
        }
    } else {
        target.clone()
    };
    // Replacing is the one case that overwrites; everything else must not replace a file.
    let replace = settings.file_exist_action == FileExistAction::Overwrite
        || matches!(&answer, Some(Decision::Choice(c)) if c == "overwrite");
    // Replace or write without clobbering.
    let result = if replace {
        p.write(Path::new(&path), &enc.bytes)
            .map(|()| PathBuf::from(&path))
    } else {
        p.write_new(Path::new(&path), &enc.bytes)
    };
    // A failed write leaves the pixels in the store, so a retry can save them.
    match result {
        Ok(written) => saved(&written),
        Err(text) => failed_save(p, s, cx, &text),
    }
}

/// Saves the picture where the user chooses.
pub(crate) fn save_with_dialog(p: &Pipeline, s: &StepSpec, cx: &StepCx) -> StepReport {
    // Without encoded bytes there is nothing to save.
    let Some(enc) = encoded(p, cx) else {
        return not_encoded();
    };
    // The first run asks for the path; a refusal skips the save and the task goes on.
    match &cx.answer {
        None => {
            let mut report = StepReport::new(Outcome::Await(AwaitKind::SavePath));
            // The dialog starts at the place an unasked save would use
            let folder = p.save_folder(cx.task);
            // The system ignores a start folder that does not exist; without it the dialog still opens, elsewhere
            let _ = p.fs.create_dir_all(Path::new(&folder));
            report.patch.question = Some(HostParts.join(&folder, &enc.name));
            report
        }
        // The chosen path is written as it is.
        Some(Decision::Path(path)) => match p.write(Path::new(path), &enc.bytes) {
            Ok(()) => saved(Path::new(path)),
            Err(text) => failed_save(p, s, cx, &text),
        },
        Some(_) => skipped("Save as"),
    }
}

/// Writes the JPEG thumbnail next to the saved file.
pub(crate) fn save_thumbnail(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A task without a slot has no picture to thumbnail.
    let Some(image) = p.pixels(cx.task) else {
        return missing();
    };
    let settings = p.settings_for(cx.task);
    let wanted = ThumbnailSettings {
        width: settings.thumbnail_width,
        height: settings.thumbnail_height,
        name: settings.thumbnail_name.clone(),
        check_size: settings.thumbnail_check_size,
    };
    // The settings or the size check may ask for no thumbnail.
    let thumb = match create_thumbnail(&image, &wanted) {
        Ok(Some(thumb)) => thumb,
        Ok(None) => return skipped("Thumbnail"),
        Err(_) => return StepReport::fail("The thumbnail could not be made"),
    };
    // Thumbnails are JPEG at quality 90 whatever the capture format.
    let bytes = encode_jpeg(
        &thumb,
        &JpegOptions {
            quality: i32::from(THUMBNAIL_JPEG_QUALITY),
            subsampling: JpegSubsampling::default(),
        },
    );
    // It sits next to the file, or in the save folder when the task has none.
    let base = p
        .slot(cx.task)
        .and_then(|slot| slot.encoded)
        .map_or_else(|| "capture.jpg".to_owned(), |e| e.name);
    let name = thumbnail_file_name(&base, &settings.thumbnail_name);
    let dir = cx.file_path.map_or_else(|| p.save_folder(cx.task), dir_name);
    let path = Path::new(&dir).join(name);
    // The thumbnail is a convenience: a refused write fails the step but never touches the saved file.
    match p.write(&path, &bytes) {
        Ok(()) => {
            let mut report = StepReport::done();
            report.patch.thumbnail_path = Some(path.to_string_lossy().into_owned());
            report
        }
        Err(text) => StepReport::fail(&text),
    }
}

/// X2: writes the capture into the recovery folder unless a file already holds it.
pub(crate) fn persist_recovery(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A saved file (or an earlier recovery copy) already holds the capture.
    if cx.file_path.is_some() || cx.persisted {
        return skipped("Recovery copy");
    }
    // A task without pixels has nothing to keep.
    let Some(image) = p.pixels(cx.task) else {
        return missing();
    };
    // The fast level: the recovery copy is a safety net, not an archive.
    let bytes = match encode_png(
        &image,
        &PngOptions {
            compression_level: 1,
            ..PngOptions::default()
        },
    ) {
        Ok(result) => result.bytes.unwrap_or_default(),
        // An encoder failure fails the step.
        Err(_) => return StepReport::fail("The picture could not be encoded"),
    };
    let settings = p.settings();
    let name = format!("capture-{}-{}.png", cx.task.0, p.clock.now_ms());
    // A full disk fails here, before any risky step can run.
    match p.write(&Path::new(&settings.recovery_dir).join(&name), &bytes) {
        Ok(()) => {
            let mut report = StepReport::done();
            report.patch.persisted = Some(true);
            report.patch.recovery_name = Some(name);
            report
        }
        Err(text) => StepReport::fail(&text),
    }
}

/// The picture a hook works on: the task's pixels, or the decoded saved file for a file task. `None` when neither exists.
pub(crate) fn task_picture(p: &Pipeline, cx: &StepCx) -> Option<Arc<RgbaImage>> {
    // A captured task has its pixels; a file task decodes its file.
    if let Some(image) = p.pixels(cx.task) {
        return Some(image);
    }
    let decoded = cx
        .file_path
        .and_then(|path| p.fs.read(Path::new(path)).ok())
        .and_then(|bytes| sx_codecs::decode_image(&bytes, true).ok());
    // An undecodable file has no picture.
    decoded.map(Arc::new)
}

/// Recognises text in the picture; the saved file's path lets the text be written beside it.
pub(crate) fn ocr(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // Nothing to recognise without a picture.
    let Some(image) = task_picture(p, cx) else {
        return skipped("OCR");
    };
    from_hook("OCR", p.hooks().ocr(&image, cx.file_path), |()| {
        StepReport::done()
    })
}
