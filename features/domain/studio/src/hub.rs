//! What the editor window shows and hears: the open recording, the position, and the picture at the position. The kernel's
//! commands move it, one worker thread decodes and draws, the window takes the finished pictures.
//!
//! Original: none (deviation X19, plan v8 K-08).

use crate::camera::CameraPreview;
use crate::decode::{DecodeError, Frame, FrameSource};
use crate::jobs::ExportShared;
use crate::library::LibraryShared;
use crate::open::read_telemetry;
use crate::scene::{Assets, Footage, ProjectScene};
use crate::timeline::{TimelineFrames, source_time};
use crate::webcam_track::{WebcamFile, WebcamFrames, webcam_time};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};
use sx_cursor_telemetry::Sample;
use sx_platform::fs::FileSystem;
use sx_platform::process::ProcessRunner;
use sx_raster::{RasterError, RgbaImage};
use sx_studio_model::{Editor, FrameLook, Moment, Project, timeline_duration, timeline_to_output};
use sx_studio_scene::SceneLayout;

/// Longer side of the preview picture.
const PREVIEW_SIDE: u32 = 960;
/// Playback stops when nobody took a picture for this long: the window is closed or hidden.
const UNSEEN: Duration = Duration::from_secs(2);

/// Finds FFmpeg; the argument is the program the user chose in the settings.
pub type FindFfmpeg = Arc<dyn Fn(Option<&str>) -> Option<String> + Send + Sync>;
/// Wakes the UI when a picture is ready.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// A picture of the preview.
#[derive(Clone)]
pub struct Preview {
    /// The finished scene.
    pub picture: Arc<RgbaImage>,
    /// The moment it shows.
    pub time_ms: u64,
    /// The size the recording was decoded in.
    pub decoded: (u32, u32),
}

/// The open recording.
struct Media {
    source: Arc<FrameSource>,
    /// The cursor in the recording.
    samples: Arc<[Sample]>,
    editor: Editor,
    /// Grows when an edit needs another file.
    assets: Arc<Mutex<Assets>>,
    /// The recording of the webcam.
    webcam: Arc<WebcamFile>,
    /// The FFmpeg that reads them.
    ffmpeg: String,
}

impl Media {
    /// The same recording at the same times with nothing around or over it.
    fn bare(&self) -> Self {
        let mut editor = Editor {
            clips: self.editor.clips.clone(),
            speeds: self.editor.speeds.clone(),
            ..Editor::default()
        };
        // No corner, shadow or cursor may hide a part of the recording
        editor.frame.border_radius = 0.0;
        editor.frame.shadow_intensity = 0.0;
        editor.cursor.show_cursor = false;
        Self {
            source: Arc::clone(&self.source),
            samples: Arc::clone(&self.samples),
            assets: Arc::clone(&self.assets),
            webcam: Arc::clone(&self.webcam),
            ffmpeg: self.ffmpeg.clone(),
            editor,
        }
    }

    /// Length of the timeline.
    fn duration_ms(&self) -> u64 {
        let source = i64::try_from(self.source.duration_ms()).unwrap_or(i64::MAX);
        timeline_duration(&self.editor.clips, source)
            .max(0)
            .unsigned_abs()
    }
}

/// Why a frame could not be shown.
#[derive(Debug, thiserror::Error)]
enum ShowError {
    #[error(transparent)]
    Decode(#[from] DecodeError),
    #[error(transparent)]
    Draw(#[from] RasterError),
}

#[derive(Default)]
struct Inner {
    media: Option<Arc<Media>>,
    /// Counts every change the worker must react to; work for an older number is dropped.
    turn: u64,
    /// The turn the worker has taken up.
    taken: u64,
    position_ms: u64,
    playing: bool,
    /// The whole recording is shown without its scene, for the crop editor.
    cropping: bool,
    preview: Option<Preview>,
    /// When the window last took a picture.
    seen: Option<Instant>,
    /// The worker runs.
    working: bool,
    waker: Option<Waker>,
}

/// The shared hub.
pub struct StudioHub {
    /// The process runner of the decoder.
    pub(crate) process: Arc<dyn ProcessRunner>,
    /// Where projects and sessions are read.
    pub(crate) fs: Arc<dyn FileSystem>,
    /// Finds FFmpeg.
    pub(crate) ffmpeg: FindFfmpeg,
    /// The export, for the dialog that shows how far it is.
    pub export: Arc<ExportShared>,
    /// What the library's jobs find, for Home and the clips panel.
    pub library: LibraryShared,
    inner: Mutex<Inner>,
    changed: Condvar,
    me: Weak<StudioHub>,
}

/// The even size in which the recording is decoded for `layout`: as large as it is shown, never larger than it is.
pub(crate) fn decode_size(look: &FrameLook, source: (u32, u32), layout: &SceneLayout) -> (u32, u32) {
    let shown = f64::from(source.0) * look.crop_region.width;
    let scale = (layout.content.width / shown.max(1.0)).min(1.0);
    let side = |full: u32| ((f64::from(full) * scale / 2.0).round() as u32).max(1) * 2;
    (side(source.0), side(source.1))
}

/// The picture of `frame` and `webcam` at the moment `at`.
fn paint(
    scene: &ProjectScene,
    frame: &Frame,
    webcam: Option<&Frame>,
    at: &Moment,
) -> Result<Preview, RasterError> {
    Ok(Preview {
        picture: Arc::new(scene.render(frame, webcam, at)?),
        time_ms: at.timeline_ms.round() as u64,
        decoded: scene.decoded,
    })
}

impl StudioHub {
    /// A hub without a recording.
    pub fn new(process: Arc<dyn ProcessRunner>, fs: Arc<dyn FileSystem>, ffmpeg: FindFfmpeg) -> Arc<Self> {
        // The worker holds the hub weakly, so the hub knows itself
        Arc::new_cyclic(|me| Self {
            process,
            fs,
            ffmpeg,
            export: Arc::default(),
            library: LibraryShared::default(),
            inner: Mutex::default(),
            changed: Condvar::new(),
            me: me.clone(),
        })
    }

    /// The scene of the preview, drawn as small as it is shown, which also makes the decoding cheap. The files are read here, by the
    /// worker, and not where the edit is made.
    fn scene_of(&self, media: &Media, webcam: Option<&FrameSource>) -> Result<ProjectScene, RasterError> {
        let mut assets = media.assets.lock().unwrap_or_else(PoisonError::into_inner);
        *assets = assets.completed(&*self.fs, &media.editor);
        let footage = Footage {
            size: media.source.size(),
            duration_ms: media.source.duration_ms(),
            samples: &media.samples,
            webcam: webcam.map(FrameSource::size),
        };
        ProjectScene::new(&media.editor, &assets, &footage, Some(PREVIEW_SIDE))
    }

    /// Locks the state; a poisoned lock still holds a usable state.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The live picture of a camera, read with the same FFmpeg.
    pub fn camera_preview(&self) -> Arc<CameraPreview> {
        CameraPreview::new(Arc::clone(&self.process), Arc::clone(&self.ffmpeg))
    }

    /// Asks the window for another frame.
    pub(crate) fn wake(&self) {
        // Called without the lock, because the UI may answer at once
        let waker = self.lock().waker.clone();
        // A hub without a window has nobody to wake
        if let Some(waker) = waker {
            waker();
        }
    }

    /// Sets what wakes the UI.
    pub fn set_waker(&self, waker: Waker) {
        self.lock().waker = Some(waker);
    }

    /// Opens the recording of `project`; the first picture follows. Returns the length of the timeline in milliseconds. The parts
    /// that `project` leaves out become clips now that the length is known.
    ///
    /// # Errors
    /// [`DecodeError`] when FFmpeg cannot read the recording.
    pub fn open(&self, ffmpeg: &str, project: &mut Project) -> Result<u64, DecodeError> {
        let source = FrameSource::open(Arc::clone(&self.process), ffmpeg, Path::new(&project.video_path))?;
        let total = i64::try_from(source.duration_ms()).unwrap_or(i64::MAX);
        let editor = &mut project.editor;
        // Everything after this counts on the ends of the footage
        editor.bind_footage(total);
        let media = Media {
            source: Arc::new(source),
            samples: read_telemetry(&*self.fs, &project.video_path).into(),
            assets: Arc::default(),
            webcam: Arc::default(),
            ffmpeg: ffmpeg.to_owned(),
            editor: editor.clone(),
        };
        let duration = media.duration_ms();
        // A new recording starts at its beginning, paused
        self.change(|inner| {
            inner.media = Some(Arc::new(media));
            inner.preview = None;
            inner.position_ms = 0;
            inner.playing = false;
            inner.cropping = false;
        });
        self.ensure_worker();
        Ok(duration)
    }

    /// Shows the open recording as `editor` says from now on; answers the new length of the timeline. `None`: nothing is open.
    pub fn update(&self, editor: &Editor) -> Option<u64> {
        let old = self.lock().media.clone()?;
        // Only the edits are new; the decoder and its pictures stay
        let media = Arc::new(Media {
            source: Arc::clone(&old.source),
            samples: Arc::clone(&old.samples),
            assets: Arc::clone(&old.assets),
            webcam: Arc::clone(&old.webcam),
            ffmpeg: old.ffmpeg.clone(),
            editor: editor.clone(),
        });
        let duration = media.duration_ms();
        self.change(|inner| {
            inner.media = Some(media);
            inner.position_ms = inner.position_ms.min(duration);
        });
        Some(duration)
    }

    /// Goes on with another file that also holds the open recording.
    pub fn replace(&self, source: FrameSource, samples: Vec<Sample>, editor: &Editor) {
        // Closed in the meantime
        let Some(old) = self.lock().media.clone() else {
            return;
        };
        let media = Media {
            source: Arc::new(source),
            samples: samples.into(),
            assets: Arc::default(),
            webcam: Arc::clone(&old.webcam),
            ffmpeg: old.ffmpeg.clone(),
            editor: editor.clone(),
        };
        self.change(|inner| inner.media = Some(Arc::new(media)));
        self.ensure_worker();
    }

    /// Shows the whole recording instead of the scene, or the scene again.
    pub fn set_cropping(&self, cropping: bool) {
        // The crop is set on a still picture
        self.change(|inner| {
            inner.cropping = cropping;
            inner.playing &= !cropping;
        });
    }

    /// Width and height of the open recording, and the names of its sound tracks.
    pub fn footage(&self) -> Option<((u32, u32), Vec<String>)> {
        let media = self.lock().media.clone()?;
        Some((media.source.size(), media.source.sounds().to_vec()))
    }

    /// The length of the open recording and the cursor in it.
    pub fn recording(&self) -> Option<(i64, Arc<[Sample]>)> {
        let media = self.lock().media.clone()?;
        let duration = i64::try_from(media.source.duration_ms()).unwrap_or(i64::MAX);
        Some((duration, Arc::clone(&media.samples)))
    }

    /// Lets go of the recording and its pictures.
    pub fn close(&self) {
        // The worker sees the missing recording and ends
        self.change(|inner| {
            inner.media = None;
            inner.preview = None;
            inner.position_ms = 0;
            inner.playing = false;
        });
    }

    /// Changes the state and tells the worker.
    fn change(&self, change: impl FnOnce(&mut Inner)) {
        let mut inner = self.lock();
        change(&mut inner);
        // The worker drops what it does for an older turn
        inner.turn += 1;
        drop(inner);
        self.changed.notify_all();
    }

    /// Moves to `ms`, at most to the end; playback goes on from there.
    pub fn seek(&self, ms: u64) {
        self.change(|inner| {
            let end = inner.media.as_ref().map_or(0, |m| m.duration_ms());
            inner.position_ms = ms.min(end);
        });
    }

    /// Starts or pauses playback; `None` does what the picture's state does not. Play at the end begins again.
    pub fn play(&self, playing: Option<bool>) {
        self.change(|inner| {
            let end = inner.media.as_ref().map(|m| m.duration_ms());
            inner.playing = playing.unwrap_or(!inner.playing) && end.is_some();
            // The window has this long to take the first picture
            inner.seen = Some(Instant::now());
            // Nothing follows the end
            if inner.playing && end == Some(inner.position_ms) {
                inner.position_ms = 0;
            }
        });
    }

    /// The place on the timeline.
    pub fn position_ms(&self) -> u64 {
        self.lock().position_ms
    }

    /// Playback runs.
    pub fn playing(&self) -> bool {
        self.lock().playing
    }

    /// The newest picture. Taking it tells the playback that somebody looks.
    pub fn preview(&self) -> Option<Preview> {
        let mut inner = self.lock();
        inner.seen = Some(Instant::now());
        inner.preview.clone()
    }

    /// Starts the worker unless it runs; it ends with the hub or when the recording is closed.
    fn ensure_worker(&self) {
        let mut inner = self.lock();
        // One worker for all recordings
        if inner.working {
            return;
        }
        let hub = self.me.clone();
        inner.working = std::thread::Builder::new()
            .name("studio-preview".into())
            .spawn(move || {
                // Each round holds the hub only while it works
                while hub.upgrade().is_some_and(|hub| hub.round()) {}
            })
            .is_ok();
    }

    /// Waits for a change and shows its result. `false`: there is no recording any more.
    fn round(&self) -> bool {
        let mut inner = self.lock();
        // Nothing new: wait, but not for ever, so that a dropped hub ends the thread
        if inner.turn == inner.taken {
            inner = self
                .changed
                .wait_timeout(inner, UNSEEN)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        // A closed recording needs no worker
        let Some(mut media) = inner.media.clone() else {
            inner.working = false;
            return false;
        };
        // The crop editor needs what the crop hides
        if inner.cropping {
            media = Arc::new(media.bare());
        }
        // The wait can end without a change
        if inner.turn == inner.taken {
            return true;
        }
        let (turn, from, playing) = (inner.turn, inner.position_ms, inner.playing);
        inner.taken = turn;
        drop(inner);
        // Playback runs until the next change, a still is one picture
        let shown = if playing {
            self.run(&media, turn, from)
        } else {
            self.still(&media, turn, from)
        };
        // A picture that cannot be made ends the playback; the last one stays
        if shown.is_err() {
            self.finish(turn, None);
        }
        true
    }

    /// Shows the picture at `ms`.
    fn still(&self, media: &Media, turn: u64, ms: u64) -> Result<(), ShowError> {
        let editor = &media.editor;
        let webcam = media.webcam.open(&self.process, &media.ffmpeg, &editor.webcam);
        let scene = self.scene_of(media, webcam.as_deref())?;
        let length = i64::try_from(media.duration_ms()).unwrap_or(i64::MAX);
        let timeline_ms = ms as f64;
        let at = Moment {
            output_ms: timeline_to_output(timeline_ms, &editor.speeds, length),
            timeline_ms,
            source_ms: source_time(timeline_ms, &editor.clips),
        };
        let frame = media
            .source
            .frame_at(at.source_ms.round() as u64, scene.decoded)?;
        // A webcam picture that cannot be read leaves the bubble out
        let face = webcam.zip(scene.webcam).and_then(|(webcam, size)| {
            let time = webcam_time(&editor.webcam, at.source_ms, webcam.duration_ms() as f64)?;
            webcam.frame_at(time.round() as u64, size).ok()
        });
        self.show(turn, paint(&scene, &frame, face.as_deref(), &at)?);
        Ok(())
    }

    /// Plays from `from` in real time until a change, the end, or nobody looks.
    fn run(&self, media: &Media, turn: u64, from: u64) -> Result<(), ShowError> {
        let editor = &media.editor;
        let webcam = media.webcam.open(&self.process, &media.ffmpeg, &editor.webcam);
        let scene = self.scene_of(media, webcam.as_deref())?;
        let pair = webcam.as_deref().zip(scene.webcam);
        let mut faces = pair.map(|(webcam, size)| WebcamFrames::new(&editor.webcam, webcam, size));
        let speeds = &editor.speeds;
        let timeline = (&*editor.clips, &**speeds);
        let mut frames = TimelineFrames::new(&media.source, timeline, media.source.fps(), scene.decoded);
        frames.start_at(from);
        let began_at = timeline_to_output(from as f64, speeds, frames.duration_ms());
        let mut began = None;
        // One frame after the other
        while let Some((time, frame)) = frames.advance()? {
            let at = time.timeline_ms.round() as u64;
            // The clock starts with the first picture, not with the start of FFmpeg
            let began = *began.get_or_insert_with(Instant::now);
            let due = Duration::from_secs_f64((time.output_ms - began_at).max(0.0) / 1000.0);
            // A change ends this playback, the next round follows it
            if !self.wait_until(turn, began + due) {
                return Ok(());
            }
            // A picture that is late already is left out, so that time does not slip
            if began.elapsed() > due + Duration::from_secs_f64(1.0 / media.source.fps()) {
                self.move_to(turn, at);
                continue;
            }
            let face = faces.as_mut().and_then(|faces| faces.at(time.source_ms));
            self.show(turn, paint(&scene, frame, face, &time)?);
            // A window that is gone takes no pictures
            if self.lock().seen.is_none_or(|seen| seen.elapsed() > UNSEEN) {
                self.finish(turn, None);
                return Ok(());
            }
        }
        self.finish(turn, Some(media.duration_ms()));
        Ok(())
    }

    /// Waits until `due`; `false` when something changed before.
    fn wait_until(&self, turn: u64, due: Instant) -> bool {
        let mut inner = self.lock();
        // Every change wakes the wait
        while inner.turn == turn {
            let left = due.saturating_duration_since(Instant::now());
            // It is time
            if left.is_zero() {
                return true;
            }
            inner = self
                .changed
                .wait_timeout(inner, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        false
    }

    /// Moves the position of the playback `turn`.
    fn move_to(&self, turn: u64, ms: u64) {
        let mut inner = self.lock();
        // A seek in between has the last word
        if inner.turn == turn {
            inner.position_ms = ms;
        }
    }

    /// Hands a picture of `turn` to the window.
    fn show(&self, turn: u64, preview: Preview) {
        let mut inner = self.lock();
        // Something changed while it was drawn
        if inner.turn != turn {
            return;
        }
        inner.position_ms = preview.time_ms;
        inner.preview = Some(preview);
        let waker = inner.waker.clone();
        drop(inner);
        // The waker runs without the lock
        if let Some(wake) = waker {
            wake();
        }
    }

    /// Ends the playback `turn`, on `position` when given.
    fn finish(&self, turn: u64, position: Option<u64>) {
        let mut inner = self.lock();
        // Something else runs already
        if inner.turn != turn {
            return;
        }
        inner.playing = false;
        inner.position_ms = position.unwrap_or(inner.position_ms);
        let waker = inner.waker.clone();
        drop(inner);
        // The Play button changes
        if let Some(wake) = waker {
            wake();
        }
    }
}
