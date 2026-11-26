//! The video player (S-TOOL-17, F-T-25): the window model of the player: file, play state, time, volume, fullscreen.
//!
//! Original: `VideoPlayerWindow`. Ported from: `$TS packages/ui-dom/src/tools/video-player/video-player-window.tsx`
//! (`seekBy`, `volumeBy`, `toggleMute`, `toggleFullscreen`, `getTitle`, `getSeekMax`). The original is a thin wrapper
//! around a media element, so the feature set matches: no extra controls. Decoding (FFmpeg `rawvideo` pipe, audio) and
//! the `media-protocol` URL scheme are not here: they belong to the decoder card (see the R8-08 handoff).

use serde::{Deserialize, Serialize};
use sx_contracts::origin::Origin;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};

/// Seconds a left/right key seeks.
pub const SEEK_STEP: f64 = 5.0;
/// The step of the volume keys.
pub const VOLUME_STEP: f64 = 0.05;
/// One frame, the step of the previous/next frame buttons.
pub const FRAME: f64 = 1.0 / 30.0;

/// Where a seek lands: `time + delta`, kept inside `0..=length` (`seekBy`).
pub fn seek_target(time: f64, delta: f64, length: f64) -> f64 {
    // A length that is not known yet still allows going back to the start.
    let top = if length.is_finite() && length > 0.0 {
        length
    } else {
        0.0
    };
    (time + delta).clamp(0.0, top)
}

/// The volume after a change, kept inside `0..=1`.
pub fn volume_after(volume: f64, delta: f64) -> f64 {
    (volume + delta).clamp(0.0, 1.0)
}

/// The window title: the file name after the last separator (`getTitle`).
pub fn window_title(file: Option<&str>) -> String {
    // The plain title without a file, else the name after the last separator.
    match file {
        // No file: the plain title.
        None => "ShareX - Video player".to_owned(),
        // The name after the last `/` or `\`.
        Some(path) => {
            let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
            format!("{name} - ShareX - Video player")
        }
    }
}

/// The range of the seek bar: the length, or 1 while it is unknown (`getSeekMax`).
pub fn seek_max(length: f64) -> f64 {
    // An unknown length gives the unit range.
    if length > 0.0 { length } else { 1.0 }
}

/// What the player window shows. The path is user content and stays out of `state.inspect`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    /// The opened video.
    #[serde(skip)]
    pub file: Option<String>,
    /// A video is open.
    pub opened: bool,
    /// The video was asked for and has not reported its length yet ("Loading video...").
    pub loading: bool,
    /// Playing, not paused.
    pub playing: bool,
    /// Position in seconds.
    pub time: f64,
    /// Length in seconds; 0 until known.
    pub length: f64,
    /// Sound off.
    pub muted: bool,
    /// Volume, 0..=1.
    pub volume: f64,
    /// Fullscreen.
    pub fullscreen: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            file: None,
            opened: false,
            loading: false,
            playing: false,
            time: 0.0,
            length: 0.0,
            muted: false,
            volume: 1.0,
            fullscreen: false,
        }
    }
}

/// The feature.
pub struct VideoPlayer;

impl Feature for VideoPlayer {
    fn id(&self) -> &'static str {
        "video_player"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, PlayerState::default())?;
        // Opening and loading: the window opens, the decoder reports the length.
        ins.command::<Open>()?;
        ins.command::<Loaded>()?;
        // Transport: play, pause, seek and frame steps.
        ins.command::<Toggle>()?;
        ins.command::<SetPlaying>()?;
        ins.command::<SeekBy>()?;
        ins.command::<SeekTo>()?;
        ins.command::<Step>()?;
        // Sound.
        ins.command::<VolumeBy>()?;
        ins.command::<SetVolume>()?;
        ins.command::<ToggleMute>()?;
        // Fullscreen.
        ins.command::<ToggleFullscreen>()?;
        ins.command::<ExitFullscreen>()?;
        Ok(())
    }
}

/// Metadata of a window command.
fn meta(label: &'static str) -> CommandMeta {
    CommandMeta::new(label)
}

/// Metadata of a report only the decoder job sends.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// For commands without parameters.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// A number the window sends; NaN and infinity are not numbers of seconds or volume.
fn finite(value: f64, name: &str) -> Result<f64, CommandError> {
    // Only real numbers pass.
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CommandError::InvalidParams(name.to_owned()))
    }
}

/// Parameters of `video_player.open`.
#[derive(Deserialize, Serialize)]
pub struct OpenParams {
    /// The video to play.
    pub path: String,
}

/// Opens a video: loading until the decoder reports its length.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "video_player.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        // An empty path (a cancelled picker) keeps the current video; a NUL path is never valid.
        if p.path.is_empty() || p.path.contains('\0') {
            return Err(CommandError::InvalidParams("path".to_owned()));
        }
        ctx.write::<PlayerState, _>(|s| {
            // The title and the viewport follow the new file; position and length start over.
            s.file = Some(p.path);
            s.opened = true;
            s.loading = true;
            s.playing = false;
            s.time = 0.0;
            s.length = 0.0;
        })
    }
}

/// Parameters of `video_player.loaded`.
#[derive(Deserialize, Serialize)]
pub struct LoadedParams {
    /// Length in seconds.
    pub length: f64,
}

/// The decoder knows the length: the loading hint goes.
pub struct Loaded;

impl Command for Loaded {
    const ID: &'static str = "video_player.loaded";
    type Params = LoadedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.video_player.loaded")
    }

    fn run(ctx: &mut Ctx, p: LoadedParams) -> Result<(), CommandError> {
        let length = finite(p.length, "length")?.max(0.0);
        ctx.write::<PlayerState, _>(|s| {
            s.length = length;
            s.loading = false;
        })
    }
}

/// Play when paused, pause when playing.
pub struct Toggle;

impl Command for Toggle {
    const ID: &'static str = "video_player.toggle";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.toggle")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<PlayerState, _>(|s| {
            // Nothing to toggle before a video is loaded.
            if s.opened {
                s.playing = !s.playing;
            }
        })
    }
}

/// Parameters of `video_player.set_playing`.
#[derive(Deserialize, Serialize)]
pub struct PlayingParams {
    /// The decoder is playing.
    pub playing: bool,
}

/// The decoder reports play, pause or the end.
pub struct SetPlaying;

impl Command for SetPlaying {
    const ID: &'static str = "video_player.set_playing";
    type Params = PlayingParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.video_player.set_playing")
    }

    fn run(ctx: &mut Ctx, p: PlayingParams) -> Result<(), CommandError> {
        ctx.write::<PlayerState, _>(|s| s.playing = p.playing && s.opened)
    }
}

/// Parameters of a relative seek.
#[derive(Deserialize, Serialize)]
pub struct SeekByParams {
    /// Seconds, negative to go back.
    pub seconds: f64,
}

/// Seeks relative to the position (the arrow keys use `SEEK_STEP`).
pub struct SeekBy;

impl Command for SeekBy {
    const ID: &'static str = "video_player.seek_by";
    type Params = SeekByParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.seek_by")
    }

    fn run(ctx: &mut Ctx, p: SeekByParams) -> Result<(), CommandError> {
        let delta = finite(p.seconds, "seconds")?;
        ctx.write::<PlayerState, _>(|s| {
            // Nothing to seek before a video is loaded.
            if s.opened {
                s.time = seek_target(s.time, delta, s.length);
            }
        })
    }
}

/// Parameters of an absolute seek.
#[derive(Deserialize, Serialize)]
pub struct SeekToParams {
    /// The position in seconds.
    pub seconds: f64,
}

/// Seeks to a position (the seek bar, and the decoder's clock).
pub struct SeekTo;

impl Command for SeekTo {
    const ID: &'static str = "video_player.seek_to";
    type Params = SeekToParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.seek_to")
    }

    fn run(ctx: &mut Ctx, p: SeekToParams) -> Result<(), CommandError> {
        let target = finite(p.seconds, "seconds")?;
        ctx.write::<PlayerState, _>(|s| {
            // Nothing to seek before a video is loaded.
            if s.opened {
                s.time = seek_target(0.0, target, s.length);
            }
        })
    }
}

/// Parameters of a frame step.
#[derive(Deserialize, Serialize)]
pub struct StepParams {
    /// 1 for the next frame, -1 for the previous one.
    pub direction: i8,
}

/// One frame forward or back.
pub struct Step;

impl Command for Step {
    const ID: &'static str = "video_player.step";
    type Params = StepParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.step")
    }

    fn run(ctx: &mut Ctx, p: StepParams) -> Result<(), CommandError> {
        // Only the two directions exist.
        if p.direction != 1 && p.direction != -1 {
            return Err(CommandError::InvalidParams("direction".to_owned()));
        }
        ctx.write::<PlayerState, _>(|s| {
            // Nothing to step before a video is loaded.
            if s.opened {
                s.time = seek_target(s.time, f64::from(p.direction) * FRAME, s.length);
            }
        })
    }
}

/// Parameters of a relative volume change.
#[derive(Deserialize, Serialize)]
pub struct VolumeByParams {
    /// Change, e.g. `±VOLUME_STEP`.
    pub delta: f64,
}

/// Changes the volume (the up/down keys).
pub struct VolumeBy;

impl Command for VolumeBy {
    const ID: &'static str = "video_player.volume_by";
    type Params = VolumeByParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.volume_by")
    }

    fn run(ctx: &mut Ctx, p: VolumeByParams) -> Result<(), CommandError> {
        let delta = finite(p.delta, "delta")?;
        ctx.write::<PlayerState, _>(|s| s.volume = volume_after(s.volume, delta))
    }
}

/// Parameters of an absolute volume.
#[derive(Deserialize, Serialize)]
pub struct VolumeParams {
    /// The volume, clamped to 0..=1.
    pub volume: f64,
}

/// Sets the volume (the slider).
pub struct SetVolume;

impl Command for SetVolume {
    const ID: &'static str = "video_player.set_volume";
    type Params = VolumeParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.set_volume")
    }

    fn run(ctx: &mut Ctx, p: VolumeParams) -> Result<(), CommandError> {
        let volume = finite(p.volume, "volume")?;
        ctx.write::<PlayerState, _>(|s| s.volume = volume_after(0.0, volume))
    }
}

/// Mutes or unmutes.
pub struct ToggleMute;

impl Command for ToggleMute {
    const ID: &'static str = "video_player.toggle_mute";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.toggle_mute")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<PlayerState, _>(|s| s.muted = !s.muted)
    }
}

/// Enters or leaves fullscreen (F11 and Alt+Enter).
pub struct ToggleFullscreen;

impl Command for ToggleFullscreen {
    const ID: &'static str = "video_player.toggle_fullscreen";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.toggle_fullscreen")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<PlayerState, _>(|s| s.fullscreen = !s.fullscreen)
    }
}

/// Escape leaves fullscreen and does nothing otherwise.
pub struct ExitFullscreen;

impl Command for ExitFullscreen {
    const ID: &'static str = "video_player.exit_fullscreen";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_player.exit_fullscreen")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<PlayerState, _>(|s| s.fullscreen = false)
    }
}
