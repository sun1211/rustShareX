//! Files the user brings in: a picture, a sound, a background, or another webcam recording.
//!
//! Original: none (deviation X19, plan v8 U-34).

use crate::commands::{StudioEnv, StudioState, chosen_ffmpeg};
use crate::edit::{EditOp, added_kind, apply, change, select_one};
use serde::{Deserialize, Serialize};
use serde_json::{Map, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::image::ImageFormat;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_ffmpeg::parse::media::parse_media_info;
use sx_kernel::effects::Effect;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_native_message::{ImageFormat as Inside, decode_image_data_url};
use sx_platform::capture::WallpaperReader;
use sx_platform::dialogs::FileDialogOptions;
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_studio_model::{Annotation, AnnotationKind, Wallpaper};

/// The folder in the personal folder with the pictures that projects use: those of the desktop and of imported projects.
const WALLPAPERS: &str = "StudioWallpapers";

/// What a file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileUse {
    /// A picture over the recording.
    Image,
    /// A sound beside the recording.
    Audio,
    /// The background.
    Background,
    /// The webcam picture.
    Webcam,
}

impl FileUse {
    /// The files that fit.
    pub fn extensions(self) -> &'static [&'static str] {
        // What the picture decoder and FFmpeg read
        match self {
            Self::Image => &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"],
            // Also a video that repeats
            Self::Background => &[
                "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "mp4", "mov", "webm", "mkv",
                "m4v", "avi",
            ],
            Self::Audio => &["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus"],
            Self::Webcam => &["mkv", "mp4", "mov", "webm"],
        }
    }

    /// What the file changes when it goes to `at`.
    pub fn op(self, path: String, length: i64, at: i64) -> EditOp {
        let look = |values: serde_json::Value| EditOp::SetLook {
            values: values.as_object().cloned().unwrap_or_else(Map::new),
        };
        // A block or a value of the look
        match self {
            Self::Image => EditOp::AddAnnotation {
                kind: AnnotationKind::Image,
                content: path,
                at,
            },
            Self::Audio => EditOp::AddAudio { path, length, at },
            Self::Background => look(json!({ "wallpaper": path })),
            Self::Webcam => look(json!({ "webcam": { "sourcePath": path, "enabled": true } })),
        }
    }
}

/// The length of a media file in milliseconds. `None`: FFmpeg cannot read it.
pub(crate) fn length_of(runner: &Arc<dyn ProcessRunner>, ffmpeg: &str, path: &Path) -> Option<i64> {
    let request = SpawnRequest {
        program: ffmpeg.to_owned(),
        args: ["-hide_banner", "-nostdin", "-i"]
            .into_iter()
            .map(str::to_owned)
            .chain([path.to_string_lossy().into_owned()])
            .collect(),
        ..SpawnRequest::default()
    };
    // FFmpeg without an output fails after it has described the input
    let ended = runner.spawn(request).ok()?.wait().ok()?;
    let info = parse_media_info(&String::from_utf8_lossy(&ended.stderr))?;
    i64::try_from(info.duration_ms).ok().filter(|length| *length > 0)
}

/// Parameters of `studio.choose_file`.
#[derive(Deserialize, Serialize)]
pub struct ChooseParams {
    /// What it is for.
    #[serde(rename = "for")]
    pub purpose: FileUse,
    /// The time on the timeline.
    #[serde(default)]
    pub at: i64,
}

/// Asks for a file and puts it into the project.
pub struct ChooseFile;

impl Command for ChooseFile {
    const ID: &'static str = "studio.choose_file";
    type Params = ChooseParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.choose_file")
    }

    fn run(ctx: &mut Ctx, p: ChooseParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let run = state.opens;
        // Only an open recording takes files
        if state.project.is_none() {
            return Ok(());
        }
        let env = ctx.read::<StudioEnv>()?.clone();
        // A build without windows has no dialog
        let Some(dialogs) = env
            .desktop
            .as_ref()
            .map(|desktop| std::sync::Arc::clone(&desktop.dialogs))
        else {
            // No state changes
            return Ok(());
        };
        let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
        // The dialog waits for the user, so it does not hold the engine
        ctx.effect(Effect {
            name: "studio.choose_file",
            run: Box::new(move |_env| {
                let extensions = p.purpose.extensions().iter();
                let options = FileDialogOptions {
                    title: "ShareX - Studio".to_owned(),
                    extensions: extensions.map(|one| (*one).to_owned()).collect(),
                    ..FileDialogOptions::default()
                };
                let files = dialogs.open_files(&options).unwrap_or_default();
                let path = files.into_iter().next()?;
                let is_video = matches!(
                    Wallpaper::read(&path.to_string_lossy()),
                    Some(Wallpaper::Video(_))
                );
                // A sound has to know its length, and a video that cannot be read would leave a black background
                let is_played =
                    p.purpose == FileUse::Audio || (p.purpose == FileUse::Background && is_video);
                // FFmpeg is asked for those only
                let length = if is_played {
                    (env.hub.ffmpeg)(chosen.as_deref())
                        .and_then(|ffmpeg| length_of(&env.hub.process, &ffmpeg, &path))
                } else {
                    Some(0)
                };
                Some(CommandRequest {
                    id: ChosenFile::ID.into(),
                    params: json!({
                        "run": run, "for": p.purpose, "at": p.at, "length": length, "path": path.to_string_lossy(),
                    }),
                })
            }),
            failure: None,
        });
        Ok(())
    }
}

/// Parameters of `studio.file_chosen`.
#[derive(Deserialize, Serialize)]
pub struct ChosenParams {
    /// The opening the file was chosen for.
    pub run: u64,
    /// What it is for.
    #[serde(rename = "for")]
    pub purpose: FileUse,
    /// The time on the timeline.
    pub at: i64,
    /// Its length; `None` when it cannot be read.
    pub length: Option<i64>,
    /// Where it is.
    pub path: String,
}

/// Puts the chosen file into the project.
pub struct ChosenFile;

impl Command for ChosenFile {
    const ID: &'static str = "studio.file_chosen";
    type Params = ChosenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[sx_contracts::origin::Origin::Job],
            ..CommandMeta::new("cmd.studio.file_chosen")
        }
    }

    fn run(ctx: &mut Ctx, p: ChosenParams) -> Result<(), CommandError> {
        // Another recording was opened while the dialog was there
        if ctx.read::<StudioState>()?.opens != p.run {
            return Ok(());
        }
        // Nothing FFmpeg could play
        let Some(length) = p.length else {
            return ctx.write::<StudioState, _>(|s| s.say("studio-file-unreadable"));
        };
        let op = p.purpose.op(p.path, length, p.at);
        let kind = added_kind(&op);
        change(ctx, false, |editor, recording, _| {
            let id = apply(editor, op, recording)?;
            Ok(kind.zip(id).map(|(kind, id)| select_one(kind, id)))
        })
        .map(|_| ())
    }
}

/// The ending of a picture file.
fn extension_of(format: ImageFormat) -> &'static str {
    // One ending each
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Gif => "gif",
        ImageFormat::Bmp => "bmp",
    }
}

/// Keeps a copy of the desktop picture in `folder` and answers its path. The copy stays when the user changes the desktop, and the same
/// picture is kept once.
fn keep_wallpaper(fs: &dyn FileSystem, reader: &dyn WallpaperReader, folder: &Path) -> Option<PathBuf> {
    let image = reader.read().ok()??.image;
    keep_picture(fs, &image.bytes, extension_of(image.format), folder)
}

/// Writes a picture into `folder` under the name of its content; a second time it is there already.
fn keep_picture(fs: &dyn FileSystem, bytes: &[u8], ending: &str, folder: &Path) -> Option<PathBuf> {
    let digest = Sha256::digest(bytes);
    let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let path = folder.join(format!("{name}.{ending}"));
    // There from before
    if fs.stat(&path).is_ok() {
        return Some(path);
    }
    fs.create_dir_all(folder).ok()?;
    fs.write_atomic(&path, bytes, false).ok()?;
    Some(path)
}

/// The ending for a picture that was inside a project.
fn ending_inside(format: Inside) -> &'static str {
    // One ending each
    match format {
        Inside::Png => "png",
        Inside::Jpeg => "jpg",
        Inside::Gif => "gif",
        Inside::Bmp => "bmp",
        Inside::Webp => "webp",
        Inside::Tiff => "tiff",
    }
}

/// Writes the pictures that an imported project carries inside itself into files beside the folder `projects`. One that cannot be read
/// leaves an empty block, for which the user can choose a file.
pub(crate) fn unpack_pictures(fs: &dyn FileSystem, projects: Option<&Path>, annotations: &mut [Annotation]) {
    let inside =
        |one: &&mut Annotation| one.kind == AnnotationKind::Image && one.content.starts_with("data:");
    // Pictures that are files already stay
    for annotation in annotations.iter_mut().filter(inside) {
        let path = decode_image_data_url(&annotation.content)
            .zip(projects)
            .and_then(|(image, projects)| {
                keep_picture(
                    fs,
                    &image.bytes,
                    ending_inside(image.format),
                    &projects.with_file_name(WALLPAPERS),
                )
            });
        annotation.content = path.unwrap_or_default().to_string_lossy().into_owned();
    }
}

/// Puts the picture of the desktop behind the recording.
pub struct DesktopPicture;

impl Command for DesktopPicture {
    const ID: &'static str = "studio.use_desktop_picture";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.use_desktop_picture")
    }

    fn run(ctx: &mut Ctx, (): ()) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let run = state.opens;
        // Only an open recording has a background
        if state.project.is_none() {
            return Ok(());
        }
        let env = ctx.read::<StudioEnv>()?.clone();
        // A build without windows has no desktop
        let (Some(desktop), Some(projects)) = (env.desktop, env.projects) else {
            // Nothing to show
            return Ok(());
        };
        let fs = Arc::clone(&env.hub.fs);
        // The picture can be large
        ctx.effect(Effect {
            name: "studio.use_desktop_picture",
            run: Box::new(move |_env| {
                let folder = projects.with_file_name(WALLPAPERS);
                let path = keep_wallpaper(&*fs, &*desktop.wallpaper, &folder);
                // Without a length the user is told that it cannot be read
                Some(CommandRequest {
                    id: ChosenFile::ID.into(),
                    params: json!({
                        "run": run, "for": FileUse::Background, "at": 0, "length": path.as_ref().map(|_| 0),
                        "path": path.unwrap_or_default().to_string_lossy(),
                    }),
                })
            }),
            failure: None,
        });
        Ok(())
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<ChooseFile>()?;
    ins.command::<DesktopPicture>()?;
    ins.command::<ChosenFile>()
}
