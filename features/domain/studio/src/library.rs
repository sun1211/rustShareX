//! The library: what Home and the clips panel show, its pictures, and removing recordings with a way back.
//!
//! Original: none (deviation X19, plan v8 U-40, U-43 and U-44).

use crate::commands::{NoParams, ShowParams, StudioEnv, StudioState, chosen_ffmpeg};
use crate::decode::FrameSource;
use crate::kept::Kept;
use crate::library_model::{
    Entry, FolderOp, MediaInfo, Shelf, Sort, Staged, discard, preview_path, restore, scan_projects,
    scan_recordings, stage, still_key,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use sx_codecs::{JpegOptions, PngOptions, decode_image_raw, encode_jpeg, encode_png};
use sx_contracts::cancel::Cancel;
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_geometry::Rect;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::scheduler::TimerKey;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::fs::FileSystem;
use sx_raster::{Image, RgbaImage, Sampling, Surface};

/// The name of the file in the personal folder.
pub const LIBRARY_FILE: &str = "StudioLibrary.json";
/// The folder of the stills in the personal folder; it can be deleted at any time.
pub const STILLS: &str = "StudioStills";
/// Largest size of a still (`$RL` `docs/ui-redundancy-audit.md:65`).
const STILL: (u32, u32) = (160, 90);
/// Longest side of a project's picture.
const PREVIEW_EDGE: u32 = 640;
/// Longest side of a picture on a card.
const CARD_EDGE: u32 = 320;
/// Pictures of a recording while the pointer is on its card.
const HOVERED: u64 = 6;
/// How long a change waits before the project gets its picture.
const PICTURE_DELAY: Duration = Duration::from_secs(2);

/// Where the library looks and what it keeps.
#[derive(Clone, Default)]
pub struct LibraryEnv {
    /// Folders, order, recent projects and removed files.
    pub(crate) shelf: Kept<Shelf>,
    /// The folder the recorder writes to.
    pub(crate) recordings: Option<PathBuf>,
    /// The folder of the stills.
    pub(crate) stills: Option<PathBuf>,
}

/// What is shown of the library. Names and paths stay out of `state.inspect`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct LibraryState {
    /// The clips panel is open.
    pub clips: bool,
    /// Projects and recordings.
    #[serde(skip)]
    pub entries: Arc<Vec<Entry>>,
    /// Folders, order and recent projects.
    #[serde(skip)]
    pub shelf: Arc<Shelf>,
    /// The files are being looked for or moved.
    pub busy: bool,
    /// The last removal can be taken back.
    pub can_restore: bool,
}

/// The pictures of one file.
pub type Pictures = Vec<Arc<RgbaImage>>;

/// What the jobs find and the window draws.
#[derive(Default)]
pub struct LibraryShared(Mutex<Found>);

#[derive(Default)]
struct Found {
    entries: Option<Vec<Entry>>,
    /// By the still key of the file.
    pictures: HashMap<String, Pictures>,
    info: HashMap<String, MediaInfo>,
}

impl LibraryShared {
    /// The lock, also after a panic elsewhere: the data is valid after every statement.
    fn lock(&self) -> MutexGuard<'_, Found> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The pictures of `entry`: the still, or after the pointer was on it several.
    pub fn pictures(&self, entry: &Entry) -> Pictures {
        self.lock()
            .pictures
            .get(&key_of(entry))
            .cloned()
            .unwrap_or_default()
    }

    /// `entry` with what was read from its video.
    pub fn with_info(&self, mut entry: Entry) -> Entry {
        // A project knows it by itself
        if let Some(info) = self.lock().info.get(&key_of(&entry)).filter(|_| entry.raw) {
            entry.info = *info;
        }
        entry
    }

    /// Forgets the pictures; the window is closed.
    pub fn release(&self) {
        self.lock().pictures.clear();
    }
}

/// The key of the pictures of `entry`.
fn key_of(entry: &Entry) -> String {
    still_key(&entry.path, entry.updated_ms, entry.size)
}

/// `picture` with sides of at most `most`, in its own shape; never larger than it was.
pub fn shrink(picture: &RgbaImage, most: (u32, u32)) -> Option<RgbaImage> {
    let (width, height) = (f64::from(picture.width()), f64::from(picture.height()));
    let share = (f64::from(most.0) / width).min(f64::from(most.1) / height);
    // It is small enough
    if share >= 1.0 {
        return Some(picture.clone());
    }
    let side = |full: f64| ((full * share).round() as u32).max(1);
    let size = (side(width), side(height));
    let mut image = Image::from_rgba(picture).ok()?;
    // Halves first, so that every pixel counts and thin lines do not vanish
    loop {
        let now = (image.width(), image.height());
        let next = (size.0.max(now.0.div_ceil(2)), size.1.max(now.1.div_ceil(2)));
        let mut surface = Surface::new(next.0, next.1).ok()?;
        let whole = Rect::new(0.0, 0.0, f64::from(now.0), f64::from(now.1));
        let place = Rect::new(0.0, 0.0, f64::from(next.0), f64::from(next.1));
        surface
            .draw_image_rect(&image, whole, place, Sampling::Linear, None)
            .ok()?;
        // The last step has the wanted size
        if next == size {
            return surface.read_rgba().ok();
        }
        image = surface.snapshot();
    }
}

/// One picture of a video.
fn frame(source: &FrameSource, at: u64, most: (u32, u32)) -> Option<RgbaImage> {
    let (width, height) = source.size();
    let share = (f64::from(most.0) / f64::from(width))
        .min(f64::from(most.1) / f64::from(height))
        .min(1.0);
    // The decoder wants even sides
    let side = |full: u32| ((f64::from(full) * share / 2.0).round() as u32 * 2).max(2);
    let frame = source.frame_at(at, (side(width), side(height))).ok()?;
    RgbaImage::new(frame.width, frame.height, frame.rgba.clone()).ok()
}

/// Reads or makes the pictures of the entries that have none yet.
fn fill(env: &StudioEnv, ffmpeg: Option<&str>, entries: &[Entry], cancel: &dyn Cancel) {
    let library = &env.hub.library;
    // One after the other, and each is shown at once
    for entry in entries {
        // Another scan has started
        if cancel.is_cancelled() {
            return;
        }
        let key = key_of(entry);
        // It was read before
        if library.lock().pictures.contains_key(&key) {
            continue;
        }
        // A recording has a still of its own, a project the picture beside it
        let picture = if entry.raw {
            read_still(env, ffmpeg, entry, &key)
        } else {
            read_picture(&*env.hub.fs, &preview_path(&entry.path))
        };
        // A file without a picture keeps its glyph
        if let Some(picture) = picture {
            library.lock().pictures.insert(key, vec![Arc::new(picture)]);
            env.hub.wake();
        }
    }
}

/// A stored picture, as large as a card needs it.
fn read_picture(fs: &dyn FileSystem, path: &Path) -> Option<RgbaImage> {
    let picture = decode_image_raw(&fs.read(path).ok()?).ok()?;
    shrink(&picture, (CARD_EDGE, CARD_EDGE))
}

/// The still of a recording, from the folder of the stills or from the video.
fn read_still(env: &StudioEnv, ffmpeg: Option<&str>, entry: &Entry, key: &str) -> Option<RgbaImage> {
    let fs = &*env.hub.fs;
    let file = env
        .library
        .stills
        .as_ref()
        .map(|folder| folder.join(format!("{key}.jpg")));
    let stored = file.as_deref().and_then(|file| read_picture(fs, file));
    // Length and sound are not in the still, so they are read when they are needed for the order
    if stored.is_some() {
        return stored;
    }
    let source = FrameSource::open(Arc::clone(&env.hub.process), ffmpeg?, Path::new(&entry.video)).ok()?;
    keep_info(env, key, &source);
    // Not the first picture, which is often still empty
    let picture = frame(&source, (source.duration_ms() / 2).min(1000), STILL)?;
    // Without the file it is made again after a restart
    if let Some(file) = file {
        let _ = fs.create_dir_all(file.parent().unwrap_or(&file));
        let _ = fs.write_atomic(&file, &encode_jpeg(&picture, &JpegOptions::default()), false);
    }
    Some(picture)
}

/// Remembers the length and the sound of a video.
fn keep_info(env: &StudioEnv, key: &str, source: &FrameSource) {
    let info = MediaInfo {
        duration_ms: i64::try_from(source.duration_ms()).ok(),
        has_audio: Some(!source.sounds().is_empty()),
    };
    env.hub.library.lock().info.insert(key.to_owned(), info);
}

/// Reads the length and the sound of every recording that lacks them.
fn read_info(env: &StudioEnv, ffmpeg: &str, entries: &[Entry], cancel: &dyn Cancel) {
    // One after the other
    for entry in entries.iter().filter(|entry| entry.raw) {
        let key = key_of(entry);
        // Another scan has started
        if cancel.is_cancelled() {
            return;
        }
        // Known already
        if env.hub.library.lock().info.contains_key(&key) {
            continue;
        }
        let source = FrameSource::open(Arc::clone(&env.hub.process), ffmpeg, Path::new(&entry.video));
        // A video that cannot be read goes to the end of the order
        if let Ok(source) = source {
            keep_info(env, &key, &source);
            env.hub.wake();
        }
    }
}

/// Starts a job of the library that answers with `answer`.
fn start(
    ctx: &mut Ctx,
    name: &'static str,
    answer: Option<CommandRequest>,
    run: impl FnOnce(&StudioEnv, Option<String>, &dyn Cancel) + Send + 'static,
) -> Result<(), CommandError> {
    let env = ctx.read::<StudioEnv>()?.clone();
    let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
    let nothing = || CommandRequest {
        id: Rested::ID.into(),
        params: json!({}),
    };
    let answer = answer.unwrap_or_else(nothing);
    let failure = answer.clone();
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        // The next one of the same kind ends the one before
        key: Some(JobKey(name.to_owned())),
        group: None,
        name,
        run: Box::new(move |job| {
            let ffmpeg = (env.hub.ffmpeg)(chosen.as_deref());
            run(&env, ffmpeg, job.cancel);
            answer
        }),
        failure,
    });
    Ok(())
}

/// Metadata of a command only a finished job may send.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// The end of a job that changed only pictures.
pub struct Rested;

impl Command for Rested {
    const ID: &'static str = "studio.library_rested";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.studio.library_rested")
    }

    fn run(_ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        Ok(())
    }
}

/// Looks for projects and recordings.
pub(crate) fn scan(ctx: &mut Ctx) -> Result<(), CommandError> {
    ctx.write::<StudioState, _>(|s| s.library.busy = true)?;
    let answer = CommandRequest {
        id: Scanned::ID.into(),
        params: json!({}),
    };
    start(ctx, "studio.library_scan", Some(answer), |env, _, _| {
        let fs = &*env.hub.fs;
        env.library.shelf.load(fs);
        let recent = env.library.shelf.get().recent;
        let projects = env.projects.as_deref().unwrap_or(Path::new(""));
        let mut entries = scan_projects(fs, projects, &recent);
        // Without a folder there are only projects
        if let Some(folder) = &env.library.recordings {
            entries.extend(scan_recordings(fs, folder));
        }
        env.hub.library.lock().entries = Some(entries);
    })
}

/// Shows what the shelf holds now and writes it.
fn keep_shelf(ctx: &mut Ctx) -> Result<(), CommandError> {
    let shelf = Arc::new(ctx.read::<StudioEnv>()?.library.shelf.get());
    // The window shows it at once, the file follows
    ctx.write::<StudioState, _>(|s| {
        s.library.can_restore = !shelf.staged.is_empty();
        s.library.shelf = shelf;
    })?;
    start(ctx, "studio.library_write", None, |env, _, _| {
        env.library.shelf.write(&*env.hub.fs);
    })
}

/// Puts the open project in front of the recent ones.
pub(crate) fn remember(ctx: &mut Ctx) -> Result<(), CommandError> {
    let path = ctx.read::<StudioState>()?.file.path.clone();
    // Only a project has a file
    let Some(path) = path else {
        return Ok(());
    };
    let env = ctx.read::<StudioEnv>()?.clone();
    env.library.shelf.change(|shelf| {
        shelf.remember(&path.to_string_lossy());
        true
    });
    keep_shelf(ctx)
}

/// Looks for the files.
pub struct Scan;

impl Command for Scan {
    const ID: &'static str = "studio.library_scan";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.library_scan")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        scan(ctx)
    }
}

/// The files were found; their pictures follow.
pub struct Scanned;

impl Command for Scanned {
    const ID: &'static str = "studio.library_scanned";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.studio.library_scanned")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let env = ctx.read::<StudioEnv>()?.clone();
        // A crashed job found nothing; what was shown stays
        let found = env.hub.library.lock().entries.take().map(Arc::new);
        let shelf = Arc::new(env.library.shelf.get());
        ctx.write::<StudioState, _>(|s| {
            s.library.busy = false;
            s.library.can_restore = !shelf.staged.is_empty();
            s.library.shelf = shelf;
            // The list of before is as good as it gets
            if let Some(found) = found {
                s.library.entries = found;
            }
        })?;
        let entries = Arc::clone(&ctx.read::<StudioState>()?.library.entries);
        let sort = env.library.shelf.get().sort;
        start(
            ctx,
            "studio.library_pictures",
            None,
            move |env, ffmpeg, cancel| {
                // The order needs the numbers first
                if let Some(ffmpeg) = ffmpeg
                    .as_deref()
                    .filter(|_| matches!(sort, Sort::Duration | Sort::Audio))
                {
                    read_info(env, ffmpeg, &entries, cancel);
                }
                fill(env, ffmpeg.as_deref(), &entries, cancel);
            },
        )
    }
}

/// Parameters of `studio.library_sort`.
#[derive(Deserialize, Serialize)]
pub struct SortParams {
    /// The order.
    pub sort: Sort,
    /// The largest first; without it the usual direction of the order.
    #[serde(default)]
    pub descending: Option<bool>,
}

/// Orders the library.
pub struct SortLibrary;

impl Command for SortLibrary {
    const ID: &'static str = "studio.library_sort";
    type Params = SortParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.library_sort")
    }

    fn run(ctx: &mut Ctx, p: SortParams) -> Result<(), CommandError> {
        let env = ctx.read::<StudioEnv>()?.clone();
        env.library.shelf.change(|shelf| {
            shelf.sort = p.sort;
            shelf.descending = p.descending.unwrap_or_else(|| p.sort.is_descending());
            true
        });
        keep_shelf(ctx)?;
        // Length and sound are read only for these two
        if !matches!(p.sort, Sort::Duration | Sort::Audio) {
            return Ok(());
        }
        let entries = Arc::clone(&ctx.read::<StudioState>()?.library.entries);
        start(ctx, "studio.library_info", None, move |env, ffmpeg, cancel| {
            // Without FFmpeg they stay unknown
            if let Some(ffmpeg) = ffmpeg {
                read_info(env, &ffmpeg, &entries, cancel);
            }
        })
    }
}

/// Changes the folders.
pub struct EditFolder;

impl Command for EditFolder {
    const ID: &'static str = "studio.folder";
    type Params = FolderOp;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.folder")
    }

    fn run(ctx: &mut Ctx, p: FolderOp) -> Result<(), CommandError> {
        let env = ctx.read::<StudioEnv>()?.clone();
        // An empty name or a folder that is gone changes nothing
        if env.library.shelf.change(|shelf| shelf.edit(p)) {
            keep_shelf(ctx)
        } else {
            Ok(())
        }
    }
}

/// Parameters of `studio.library_hover`.
#[derive(Deserialize, Serialize)]
pub struct HoverParams {
    /// The path of the entry.
    pub path: String,
}

/// The pointer stays on a card: more pictures of its video, one after the other.
pub struct Hover;

impl Command for Hover {
    const ID: &'static str = "studio.library_hover";
    type Params = HoverParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.library_hover")
    }

    fn run(ctx: &mut Ctx, p: HoverParams) -> Result<(), CommandError> {
        let entries = Arc::clone(&ctx.read::<StudioState>()?.library.entries);
        let entry = entries.iter().find(|entry| entry.path == p.path).cloned();
        // It was removed meanwhile, or has its pictures
        let Some(entry) = entry.filter(|entry| ctx_pictures(ctx, entry) < 2) else {
            return Ok(());
        };
        start(ctx, "studio.library_hover", None, move |env, ffmpeg, cancel| {
            let runner = Arc::clone(&env.hub.process);
            let source =
                ffmpeg.and_then(|ffmpeg| FrameSource::open(runner, &ffmpeg, Path::new(&entry.video)).ok());
            // A moved recording has only its picture
            let Some(source) = source else {
                return;
            };
            let mut found = env.hub.library.pictures(&entry);
            // Evenly over the whole length
            for index in 0..HOVERED {
                let at = source.duration_ms() * index / HOVERED;
                // The pointer has left for another card
                if cancel.is_cancelled() {
                    return;
                }
                found.extend(frame(&source, at, (CARD_EDGE, CARD_EDGE)).map(Arc::new));
            }
            env.hub.library.lock().pictures.insert(key_of(&entry), found);
            env.hub.wake();
        })
    }
}

/// How many pictures `entry` has.
fn ctx_pictures(ctx: &Ctx, entry: &Entry) -> usize {
    ctx.read::<StudioEnv>()
        .map_or(0, |env| env.hub.library.pictures(entry).len())
}

/// Shows or hides the clips panel.
pub struct Clips;

impl Command for Clips {
    const ID: &'static str = "studio.clips";
    type Params = ShowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.clips")
    }

    fn run(ctx: &mut Ctx, p: ShowParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.library.clips = p.open)?;
        // What was recorded meanwhile is new
        if p.open { scan(ctx) } else { Ok(()) }
    }
}

/// Parameters of `studio.library_remove`.
#[derive(Deserialize, Serialize)]
pub struct RemoveParams {
    /// The videos of the recordings.
    pub videos: Vec<String>,
}

/// Moves recordings aside. The ones that were moved before go to the system's Trash now.
pub struct Remove;

impl Command for Remove {
    const ID: &'static str = "studio.library_remove";
    type Params = RemoveParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.library_remove")
    }

    fn run(ctx: &mut Ctx, p: RemoveParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let open = state.project.as_ref().map(|project| project.video_path.clone());
        let known: Vec<&str> = state
            .library
            .entries
            .iter()
            .filter(|entry| entry.raw)
            .map(|entry| entry.video.as_str())
            .collect();
        // Only files of the list can go, and not the one that is being edited
        if p.videos
            .iter()
            .any(|video| Some(video) == open.as_ref() || !known.contains(&video.as_str()))
        {
            // Nothing is moved, not even the others
            return ctx.write::<StudioState, _>(|s| s.say("studio-clips-in-use"));
        }
        move_files(ctx, move |fs, staged| {
            let mut left = discard(fs, staged);
            let is_clean = left.is_empty();
            let (moved, whole) = stage(fs, &p.videos);
            left.extend(moved);
            (left, is_clean && whole)
        })
    }
}

/// Puts the recordings of the last removal back.
pub struct Restore;

impl Command for Restore {
    const ID: &'static str = "studio.library_restore";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.library_restore")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        move_files(ctx, |fs, staged| {
            let left = restore(fs, staged);
            let whole = left.is_empty();
            (left, whole)
        })
    }
}

/// Runs `change` on the removed files and keeps what it answers, before anybody can close the app.
fn move_files(
    ctx: &mut Ctx,
    change: impl FnOnce(&dyn FileSystem, Vec<Staged>) -> (Vec<Staged>, bool) + Send + 'static,
) -> Result<(), CommandError> {
    // One at a time
    if ctx.read::<StudioState>()?.library.busy {
        return Ok(());
    }
    ctx.write::<StudioState, _>(|s| s.library.busy = true)?;
    let env = ctx.read::<StudioEnv>()?.clone();
    let answer = |whole: bool| CommandRequest {
        id: Moved::ID.into(),
        params: json!({ "whole": whole }),
    };
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "studio.library_move",
        run: Box::new(move |_env| {
            let fs = &*env.hub.fs;
            env.library.shelf.load(fs);
            let (left, whole) = change(fs, env.library.shelf.get().staged);
            env.library.shelf.change(|shelf| {
                shelf.staged = left;
                true
            });
            // Without the list the files could not be put back after a crash
            answer(env.library.shelf.write(fs) && whole)
        }),
        failure: answer(false),
    });
    Ok(())
}

/// Parameters of `studio.library_moved`.
#[derive(Deserialize, Serialize)]
pub struct MovedParams {
    /// Everything could be moved.
    pub whole: bool,
}

/// Files were moved aside or back.
pub struct Moved;

impl Command for Moved {
    const ID: &'static str = "studio.library_moved";
    type Params = MovedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.studio.library_moved")
    }

    fn run(ctx: &mut Ctx, p: MovedParams) -> Result<(), CommandError> {
        // Nothing was deleted; the user learns that something is where it was
        if !p.whole {
            ctx.write::<StudioState, _>(|s| s.say("studio-clips-not-moved"))?;
        }
        scan(ctx)
    }
}

/// Sends what was removed to the system's Trash: the app ends, so nobody can take it back any more.
pub fn empty(env: &StudioEnv) {
    let fs = &*env.hub.fs;
    let staged = env.library.shelf.get().staged;
    // The usual end: nothing was removed
    if staged.is_empty() {
        return;
    }
    let left = discard(fs, staged);
    env.library.shelf.change(|shelf| {
        shelf.staged = left;
        true
    });
    env.library.shelf.write(fs);
}

/// The app ends.
pub struct Empty;

impl Command for Empty {
    const ID: &'static str = "studio.library_empty";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.library_empty")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        // At once, because no job runs after this
        empty(ctx.read::<StudioEnv>()?);
        Ok(())
    }
}

/// Plans the picture of the project; changes in the meantime join it.
pub(crate) fn plan_picture(ctx: &mut Ctx) {
    let then = CommandRequest {
        id: Picture::ID.into(),
        params: json!({}),
    };
    ctx.schedule(TimerKey("studio.picture".to_owned()), PICTURE_DELAY, then);
}

/// Writes the picture the preview shows beside the project.
pub(crate) fn keep_picture(ctx: &mut Ctx) -> Result<(), CommandError> {
    let path = ctx.read::<StudioState>()?.file.path.clone();
    let preview = ctx.read::<StudioEnv>()?.hub.preview();
    // A project without a name has no place for it, one that was never drawn has no picture
    let (Some(path), Some(preview)) = (path, preview) else {
        return Ok(());
    };
    start(ctx, "studio.picture", None, move |env, _, _| {
        let small = shrink(&preview.picture, (PREVIEW_EDGE, PREVIEW_EDGE));
        let bytes = small
            .and_then(|small| encode_png(&small, &PngOptions::default()).ok())
            .and_then(|png| png.bytes);
        // The card shows a glyph when it could not be written
        if let Some(bytes) = bytes {
            let _ = env
                .hub
                .fs
                .write_atomic(&preview_path(&path.to_string_lossy()), &bytes, false);
        }
    })
}

/// The picture is due.
pub struct Picture;

impl Command for Picture {
    const ID: &'static str = "studio.picture";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &Origin::ALL,
            ..CommandMeta::new("cmd.studio.picture")
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        keep_picture(ctx)
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Rested>()?;
    ins.command::<Scan>()?;
    ins.command::<Scanned>()?;
    ins.command::<SortLibrary>()?;
    ins.command::<EditFolder>()?;
    ins.command::<Hover>()?;
    // The clips panel
    ins.command::<Clips>()?;
    ins.command::<Remove>()?;
    ins.command::<Restore>()?;
    ins.command::<Moved>()?;
    ins.command::<Empty>()?;
    ins.command::<Picture>()
}
