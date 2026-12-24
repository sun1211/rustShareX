//! The live picture of the camera for the floating preview (S-STU-04, plan v8 U-09): an FFmpeg of its own that runs only while
//! somebody looks.

use crate::hub::{FindFfmpeg, Waker};
use std::io::Read;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};
use sx_ffmpeg::build_camera_preview_args;
use sx_platform::process::{ProcessControl, ProcessRunner, SpawnRequest};
use sx_raster::RgbaImage;

/// Size of the pictures.
pub const SIZE: (u32, u32) = (640, 360);
/// The camera is let go when nobody took a picture for this long: the window is gone.
const UNSEEN: Duration = Duration::from_secs(2);

/// The camera to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    /// The FFmpeg input arguments of the device.
    pub input: Vec<String>,
    /// The FFmpeg the user chose in the settings.
    pub ffmpeg: Option<String>,
}

#[derive(Default)]
struct Inner {
    wanted: Option<Camera>,
    /// Counts the changes of `wanted`; a reader with an older number ends.
    turn: u64,
    /// A reader runs or starts.
    running: bool,
    process: Option<Arc<dyn ProcessControl>>,
    picture: Option<Arc<RgbaImage>>,
    failed: bool,
    /// When a window last took the picture.
    seen: Option<Instant>,
    waker: Option<Waker>,
}

/// The camera and its newest picture.
pub struct CameraPreview {
    process: Arc<dyn ProcessRunner>,
    ffmpeg: FindFfmpeg,
    inner: Mutex<Inner>,
    me: Weak<CameraPreview>,
}

impl CameraPreview {
    /// A preview that shows nothing yet.
    pub fn new(process: Arc<dyn ProcessRunner>, ffmpeg: FindFfmpeg) -> Arc<Self> {
        // The reader holds the preview weakly, so the preview knows itself
        Arc::new_cyclic(|me| Self {
            process,
            ffmpeg,
            inner: Mutex::default(),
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

    /// Chooses the camera; `None` lets go of it before the call returns, so that a recording can open it.
    pub fn choose(&self, camera: Option<Camera>) {
        let mut inner = self.lock();
        // The same camera goes on
        if inner.wanted == camera {
            return;
        }
        inner.wanted = camera;
        inner.turn += 1;
        inner.running = false;
        inner.picture = None;
        inner.failed = false;
        let old = inner.process.take();
        drop(inner);
        // Waits for the end of the process, without the lock
        if let Some(old) = old {
            let _ = old.kill_tree();
        }
    }

    /// A camera is chosen.
    pub fn is_wanted(&self) -> bool {
        self.lock().wanted.is_some()
    }

    /// The camera could not be read.
    pub fn failed(&self) -> bool {
        self.lock().failed
    }

    /// The newest picture. Taking it keeps the camera running, and starts it the first time.
    pub fn picture(&self) -> Option<Arc<RgbaImage>> {
        let mut inner = self.lock();
        inner.seen = Some(Instant::now());
        // A failed camera is not tried again until it is chosen again
        if !inner.running && !inner.failed && inner.wanted.is_some() {
            let (turn, preview) = (inner.turn, self.me.clone());
            inner.running = std::thread::Builder::new()
                .name("camera-preview".into())
                .spawn(move || {
                    // The app can end before the thread starts
                    if let Some(preview) = preview.upgrade() {
                        preview.read(turn);
                    }
                })
                .is_ok();
        }
        inner.picture.clone()
    }

    /// Reads pictures for the choice `turn` until it changes, nobody looks, or the camera ends.
    fn read(&self, turn: u64) {
        let left = self.stream(turn).is_some();
        let mut inner = self.lock();
        // The next choice has a reader of its own
        if inner.turn != turn {
            return;
        }
        inner.running = false;
        inner.process = None;
        // A camera nobody looks at was let go on purpose
        inner.failed = !left;
        let waker = inner.waker.clone();
        drop(inner);
        // The window says that there is no picture
        if let Some(wake) = waker {
            wake();
        }
    }

    /// `None` when the camera failed, `Some` when nobody looks any more or another choice was made.
    fn stream(&self, turn: u64) -> Option<()> {
        let camera = self.lock().wanted.clone()?;
        let program = (self.ffmpeg)(camera.ffmpeg.as_deref())?;
        let request = SpawnRequest {
            program,
            args: build_camera_preview_args(&camera.input, SIZE),
            ..SpawnRequest::default()
        };
        let mut inner = self.lock();
        // Chosen anew while FFmpeg was looked for
        if inner.turn != turn {
            return Some(());
        }
        // Started under the lock, so that `choose` cannot miss the process
        let mut process = self.process.spawn_piped(request).ok()?;
        let control: Arc<dyn ProcessControl> = Arc::from(process.control);
        inner.process = Some(Arc::clone(&control));
        drop(inner);
        let (width, height) = SIZE;
        // One round per picture
        loop {
            let mut rgba = vec![0; width as usize * height as usize * 4];
            let ended = process.stdout.read_exact(&mut rgba).is_err();
            let mut inner = self.lock();
            // The kill of `choose` looks like an end
            if inner.turn != turn {
                return Some(());
            }
            // The camera was unplugged, is in use or was refused
            if ended {
                return None;
            }
            // Nobody looks: the camera goes off
            if inner.seen.is_none_or(|seen| seen.elapsed() > UNSEEN) {
                inner.picture = None;
                drop(inner);
                let _ = control.kill_tree();
                // The camera is off again
                return Some(());
            }
            inner.picture = RgbaImage::new(width, height, rgba).ok().map(Arc::new);
            let waker = inner.waker.clone();
            drop(inner);
            // The window draws the new picture
            if let Some(wake) = waker {
                wake();
            }
        }
    }
}

impl Drop for CameraPreview {
    fn drop(&mut self) {
        // The app ends: the camera goes off with it
        self.choose(None);
    }
}
