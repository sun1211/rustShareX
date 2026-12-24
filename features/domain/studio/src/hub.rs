//! What the editor window shows and hears: the open recording, the position, and the picture at the position. The kernel's
//! commands move it, one worker thread decodes and draws, the window takes the finished pictures.
//!
//! Original: none (deviation X19, plan v8 K-08).

use crate::decode::{DecodeError, Frame, FrameSource, FrameStream};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};
use sx_beautify::BackgroundSources;
use sx_platform::fs::FileSystem;
use sx_platform::process::ProcessRunner;
use sx_raster::{RasterError, RgbaImage};
use sx_studio_model::{FrameLook, Project};
use sx_studio_scene::{SceneLayout, SceneRenderer, canvas_size};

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
    source: FrameSource,
    look: FrameLook,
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

/// Draws the preview pictures of one recording and look.
struct Painter {
    scene: SceneRenderer,
    decoded: (u32, u32),
}

impl Painter {
    fn new(media: &Media) -> Result<Self, RasterError> {
        let source = media.source.size();
        // Drawn as small as the preview is, which also makes the decoding cheap
        let canvas = canvas_size(&media.look, source, Some(PREVIEW_SIDE));
        let scene = SceneRenderer::new(&media.look, &BackgroundSources::default(), source, canvas)?;
        let decoded = decode_size(&media.look, source, scene.layout());
        Ok(Self { scene, decoded })
    }

    fn paint(&self, frame: &Frame, time_ms: u64) -> Result<Preview, RasterError> {
        let picture = RgbaImage::new(frame.width, frame.height, frame.rgba.clone())?;
        Ok(Preview {
            picture: Arc::new(self.scene.render(&picture, time_ms as f64, &[])?),
            time_ms,
            decoded: self.decoded,
        })
    }
}

impl StudioHub {
    /// A hub without a recording.
    pub fn new(process: Arc<dyn ProcessRunner>, fs: Arc<dyn FileSystem>, ffmpeg: FindFfmpeg) -> Arc<Self> {
        // The worker holds the hub weakly, so the hub knows itself
        Arc::new_cyclic(|me| Self {
            process,
            fs,
            ffmpeg,
            inner: Mutex::default(),
            changed: Condvar::new(),
            me: me.clone(),
        })
    }

    /// Locks the state; a poisoned lock still holds a usable state.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets what wakes the UI.
    pub fn set_waker(&self, waker: Waker) {
        self.lock().waker = Some(waker);
    }

    /// Opens the recording of `project`; the first picture follows. Returns the length in milliseconds.
    ///
    /// # Errors
    /// [`DecodeError`] when FFmpeg cannot read the recording.
    pub fn open(&self, ffmpeg: &str, project: &Project) -> Result<u64, DecodeError> {
        let source = FrameSource::open(Arc::clone(&self.process), ffmpeg, Path::new(&project.video_path))?;
        let duration = source.duration_ms();
        let media = Media {
            source,
            look: project.editor.frame.clone(),
        };
        // A new recording starts at its beginning, paused
        self.change(|inner| {
            inner.media = Some(Arc::new(media));
            inner.preview = None;
            inner.position_ms = 0;
            inner.playing = false;
        });
        self.ensure_worker();
        Ok(duration)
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
            let end = inner.media.as_ref().map_or(0, |m| m.source.duration_ms());
            inner.position_ms = ms.min(end);
        });
    }

    /// Starts or pauses playback; `None` does what the picture's state does not. Play at the end begins again.
    pub fn play(&self, playing: Option<bool>) {
        self.change(|inner| {
            let end = inner.media.as_ref().map(|m| m.source.duration_ms());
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
        let Some(media) = inner.media.clone() else {
            inner.working = false;
            return false;
        };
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
        let painter = Painter::new(media)?;
        let frame = media.source.frame_at(ms, painter.decoded)?;
        self.show(turn, painter.paint(&frame, ms)?);
        Ok(())
    }

    /// Plays from `from` in real time until a change, the end, or nobody looks.
    fn run(&self, media: &Media, turn: u64, from: u64) -> Result<(), ShowError> {
        let painter = Painter::new(media)?;
        let mut stream: FrameStream = media.source.play_from(from, painter.decoded)?;
        let mut began = None;
        // One frame after the other
        while let Some(frame) = stream.next().transpose()? {
            let at = (frame.number as f64 * 1000.0 / media.source.fps()).round() as u64;
            // The clock starts with the first picture, not with the start of FFmpeg
            let began = *began.get_or_insert_with(Instant::now);
            let due = Duration::from_millis(at.saturating_sub(from));
            // A change ends this playback, the next round follows it
            if !self.wait_until(turn, began + due) {
                return Ok(());
            }
            // A picture that is late already is left out, so that time does not slip
            if began.elapsed() > due + Duration::from_secs_f64(1.0 / media.source.fps()) {
                self.move_to(turn, at);
                continue;
            }
            self.show(turn, painter.paint(&frame, at)?);
            // A window that is gone takes no pictures
            if self.lock().seen.is_none_or(|seen| seen.elapsed() > UNSEEN) {
                self.finish(turn, None);
                return Ok(());
            }
        }
        self.finish(turn, Some(media.source.duration_ms()));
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
