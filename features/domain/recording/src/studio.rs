//! The files a Studio recording leaves next to its video: the pointer telemetry, the camera file, the sounds and the
//! manifest that names them (X19, plan v8 K-04).

use crate::telemetry::{CaptureArea, TelemetryDeps, TelemetryRecorder};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use sx_ffmpeg::parse::parse_stderr_time;
use sx_ffmpeg::studio::{FirstFrame, StudioTrack};
use sx_geometry::{Physical, Rect};
use sx_platform::fs::FileSystem;
use sx_platform::media::{PcmStream, SystemAudio};
use sx_platform::time::Clock;
use sx_studio_model::CaptureSourceKind;

/// Bytes of PCM audio per millisecond: 48 kHz, two channels, two bytes.
const PCM_BYTES_PER_MS: f64 = 192.0;
/// How much audio one read takes at most, 85 ms.
const PCM_CHUNK: usize = 16 * 1024;
/// How long the audio thread gets to end; a source without a sound can block it.
const PCM_END: Duration = Duration::from_secs(1);

/// What a Studio recording records besides the screen.
#[derive(Clone)]
pub struct StudioSetup {
    /// The sounds FFmpeg records, in stream order.
    pub tracks: Vec<StudioTrack>,
    /// The FFmpeg input arguments of the camera.
    pub camera: Option<Vec<String>>,
    /// The system audio of the OS, where no FFmpeg device carries it.
    pub system_audio: Option<Arc<dyn SystemAudio>>,
    /// What the user picked.
    pub source_kind: CaptureSourceKind,
    /// The services of the pointer telemetry.
    pub telemetry: TelemetryDeps,
    /// The clocks a capture device can use.
    pub time: Arc<dyn Clock>,
}

/// System audio written to a raw file while a segment runs. FFmpeg could read it from a pipe, but then its standard input
/// could not take the `q` that ends a recording cleanly.
struct PcmWriter {
    stop: Arc<AtomicBool>,
    done: Receiver<()>,
}

/// The raw audio of one segment.
#[derive(Clone, Debug)]
pub(crate) struct SystemSound {
    /// The segment it belongs to.
    pub segment: String,
    /// The raw file.
    pub pcm: String,
    /// How much later than the picture it begins, in milliseconds; set with the first audio.
    pub offset_ms: Arc<Mutex<Option<f64>>>,
}

/// One Studio recording while it runs.
pub(crate) struct StudioRun {
    pub setup: StudioSetup,
    fs: Arc<dyn FileSystem>,
    /// The final video.
    video: String,
    pub telemetry: Option<Arc<TelemetryRecorder>>,
    /// Length of the finished segments.
    recorded_ms: f64,
    pcm: Option<PcmWriter>,
    pub sounds: Vec<SystemSound>,
}

/// The camera file that belongs to the video or segment `path`.
pub(crate) fn camera_path(path: &str) -> String {
    Path::new(path)
        .with_extension("webcam.mkv")
        .to_string_lossy()
        .into_owned()
}

impl StudioRun {
    /// The recording that will become `video`.
    pub fn new(setup: StudioSetup, fs: Arc<dyn FileSystem>, video: &str) -> Self {
        Self {
            setup,
            fs,
            video: video.to_owned(),
            telemetry: None,
            recorded_ms: 0.0,
            pcm: None,
            sounds: Vec::new(),
        }
    }

    /// FFmpeg records the segment `path`: the telemetry gets the time of the picture and the system audio starts.
    pub fn segment_began(&mut self, first: &FirstFrame, area: Rect<Physical>, path: &str) {
        let age = first.age_ms(self.setup.time.uptime_ms(), self.setup.time.now_ms() as f64);
        let telemetry = self.telemetry.get_or_insert_with(|| {
            TelemetryRecorder::start(self.setup.telemetry.clone(), CaptureArea::Rect(area), &self.video)
        });
        // The finished segments are as long as FFmpeg says, so no pause adds an error
        telemetry.align(self.recorded_ms + age, area);
        telemetry.resume();
        // A refused permission leaves the recording without this sound
        if let Some(stream) = self
            .setup
            .system_audio
            .as_ref()
            .and_then(|audio| audio.start().ok())
        {
            self.write_pcm(stream, age, path);
        }
    }

    /// Copies `stream` into a file next to the segment until the segment ends. `age_ms`: how old its picture is now.
    fn write_pcm(&mut self, mut stream: Box<dyn PcmStream>, age_ms: f64, segment: &str) {
        let sound = SystemSound {
            segment: segment.to_owned(),
            pcm: Path::new(segment)
                .with_extension("system.pcm")
                .to_string_lossy()
                .into_owned(),
            offset_ms: Arc::default(),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (ended, done) = mpsc::channel();
        let (flag, fs, target) = (Arc::clone(&stop), Arc::clone(&self.fs), sound.clone());
        let began = std::time::Instant::now();
        let copy = move || {
            let mut chunk = vec![0; PCM_CHUNK];
            // Until the segment ends, the source ends or the disk is full
            while let Ok(read) = stream.read(&mut chunk) {
                // Nothing read is the end of the source; what came after the stop is not part of the segment
                if read == 0 || flag.load(Ordering::SeqCst) {
                    break;
                }
                // The first bytes were recorded just before they arrived
                target
                    .offset_ms
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_or_insert_with(|| {
                        let arrived = age_ms + began.elapsed().as_secs_f64() * 1000.0;
                        (arrived - read as f64 / PCM_BYTES_PER_MS).max(0.0)
                    });
                // A failed write ends the sound, never the recording
                if fs
                    .append(Path::new(&target.pcm), chunk.get(..read).unwrap_or_default())
                    .is_err()
                {
                    break;
                }
            }
            let _ = stream.stop();
            let _ = ended.send(());
        };
        // Without a free thread the recording has no system audio
        if std::thread::Builder::new()
            .name("system-audio".into())
            .spawn(copy)
            .is_ok()
        {
            self.pcm = Some(PcmWriter { stop, done });
            self.sounds.push(sound);
        }
    }

    /// The segment ended; `log` is what FFmpeg printed.
    pub fn segment_ended(&mut self, log: &str, elapsed_ms: f64) {
        self.stop_pcm();
        // A stop that nobody asked for (the fixed duration) pauses here, a pause command did it already
        if let Some(telemetry) = &self.telemetry {
            telemetry.pause();
        }
        // FFmpeg's last statistics line has the exact length
        let length = log
            .rfind("time=")
            .and_then(|at| parse_stderr_time(log.get(at..)?));
        self.recorded_ms += length.map_or(elapsed_ms, |ms| ms as f64);
    }

    fn stop_pcm(&mut self) {
        // Only one writer runs at a time
        if let Some(pcm) = self.pcm.take() {
            pcm.stop.store(true, Ordering::SeqCst);
            let _ = pcm.done.recv_timeout(PCM_END);
        }
    }

    /// Removes everything next to the segments and starts from nothing.
    pub fn discard(&mut self, segments: &[String], current: &str) {
        self.stop_pcm();
        // The part file goes too
        if let Some(telemetry) = self.telemetry.take() {
            telemetry.discard();
        }
        self.recorded_ms = 0.0;
        // A missing file is fine
        for path in segments
            .iter()
            .map(String::as_str)
            .chain([current])
            .filter(|path| !path.is_empty())
        {
            let _ = self.fs.delete(Path::new(&camera_path(path)));
        }
        // The raw sounds
        for sound in self.sounds.drain(..) {
            let _ = self.fs.delete(Path::new(&sound.pcm));
        }
    }

    /// Ends the recording without a result and keeps every file for a recovery.
    pub fn keep(&mut self) {
        self.stop_pcm();
        // The samples stay in the part file
        if let Some(telemetry) = self.telemetry.take() {
            telemetry.stop();
        }
    }
}
