//! The files a Studio recording leaves next to its video: the pointer telemetry, the camera file, the sounds and the
//! manifest that names them (X19, plan v8 K-04).

use crate::telemetry::{CaptureArea, TelemetryDeps, TelemetryRecorder};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use sx_contracts::os::Os;
use sx_ffmpeg::parse::parse_stderr_time;
use sx_ffmpeg::recording::RecordingExtras;
use sx_ffmpeg::studio::{FirstFrame, StudioTrack};
use sx_geometry::{Physical, Rect};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::capture::ScreenStreamer;
use sx_platform::fs::FileSystem;
use sx_platform::media::{PcmStream, SystemAudio};
use sx_platform::time::Clock;
use sx_recording_model::devices::DeviceCatalog;
use sx_recording_model::extras::{ExtrasSettings, LeftOut, build_recording_extras, left_out};
use sx_recording_model::setup_bar::SetupCapture;
use sx_studio_model::{CaptureSourceKind, SessionManifest, SessionState};

/// Bytes of PCM audio per millisecond: 48 kHz, two channels, two bytes.
const PCM_BYTES_PER_MS: f64 = 192.0;
/// Bytes of one moment of both channels.
const PCM_SAMPLE: f64 = 4.0;
/// How much audio one read takes at most, 85 ms.
const PCM_CHUNK: usize = 16 * 1024;
/// How long the audio thread gets to end; a source without a sound can block it.
const PCM_END: Duration = Duration::from_secs(1);

/// What a Studio recording records besides the screen.
#[derive(Clone)]
pub struct StudioSetup {
    /// The windows of this app that must not be in the video.
    pub hidden: Vec<String>,
    /// The user knows that this system cannot leave them out.
    pub pill_told: Arc<AtomicBool>,
    /// The sounds FFmpeg records, in stream order.
    pub tracks: Vec<StudioTrack>,
    /// The FFmpeg input arguments of the camera.
    pub camera: Option<Vec<String>>,
    /// What was asked for but is not there.
    pub left_out: LeftOut,
    /// The system audio of the OS, where no FFmpeg device carries it.
    pub system_audio: Option<Arc<dyn SystemAudio>>,
    /// The screen from the OS itself; FFmpeg's own device is the fallback.
    pub screen: Option<Arc<dyn ScreenStreamer>>,
    /// The services of the pointer telemetry.
    pub telemetry: TelemetryDeps,
    /// The clocks a capture device can use.
    pub time: Arc<dyn Clock>,
}

/// The OS services every Studio recording uses.
#[derive(Clone)]
pub struct StudioServices {
    telemetry: TelemetryDeps,
    system_audio: Arc<dyn SystemAudio>,
    screen: Arc<dyn ScreenStreamer>,
    pill_told: Arc<AtomicBool>,
    time: Arc<dyn Clock>,
}

impl StudioServices {
    /// The services of this platform.
    pub fn new(platform: &Platform) -> Self {
        Self {
            telemetry: TelemetryDeps {
                hooks: Arc::clone(&platform.hooks),
                hotkeys: Arc::clone(&platform.hotkeys),
                cursor: Arc::clone(&platform.cursor),
                windows: Arc::clone(&platform.windows),
                fs: Arc::clone(&platform.fs),
                clock: Arc::new(SystemClock::new()),
            },
            system_audio: Arc::clone(&platform.system_audio),
            screen: Arc::clone(&platform.screen_streamer),
            pill_told: Arc::default(),
            time: Arc::new(sx_platform::time::SystemClock),
        }
    }

    /// What one recording records: the sounds and the camera `settings` ask for, as far as `devices` has them. `hides_pill`: the windows of
    /// the Studio stay out of the video.
    pub fn setup(
        &self,
        settings: &SetupCapture,
        devices: Option<&DeviceCatalog>,
        os: Os,
        hides_pill: bool,
    ) -> StudioSetup {
        // Every OS records its own sound (flow 11 §4); a chosen device is recorded by FFmpeg instead
        let native = settings.system_audio && settings.system_audio_device_id.is_empty();
        let mut wanted = ExtrasSettings::from(settings);
        wanted.system_audio &= !native;
        let missing = left_out(&wanted, devices);
        let wanted = ExtrasSettings {
            system_audio: wanted.system_audio && !missing.system_audio,
            microphone: wanted.microphone && !missing.microphone,
            camera: wanted.camera && !missing.camera,
            ..wanted
        };
        let only = |system_audio: bool, microphone: bool, camera: bool| {
            let one = ExtrasSettings {
                system_audio: wanted.system_audio && system_audio,
                microphone: wanted.microphone && microphone,
                camera: wanted.camera && camera,
                ..wanted.clone()
            };
            build_recording_extras(&one, devices, os, false)
        };
        // Each sound on its own, so that a missing device cannot give its name to the other
        let track = |title: &str, extras: Option<RecordingExtras>| {
            extras
                .and_then(|extras| extras.audio.into_iter().next())
                .map(|input| StudioTrack {
                    title: title.to_owned(),
                    input_args: input.input_args,
                    gain: input.gain,
                })
        };
        StudioSetup {
            tracks: [
                track("system", only(true, false, false)),
                track("mic", only(false, true, false)),
            ]
            .into_iter()
            .flatten()
            .collect(),
            camera: only(false, false, true)
                .and_then(|extras| extras.camera)
                .map(|camera| camera.input_args),
            left_out: missing,
            system_audio: native.then(|| Arc::clone(&self.system_audio)),
            screen: Some(Arc::clone(&self.screen)),
            hidden: OWN_WINDOWS
                .into_iter()
                .filter(|_| hides_pill)
                .map(str::to_owned)
                .collect(),
            pill_told: Arc::clone(&self.pill_told),
            telemetry: self.telemetry.clone(),
            time: Arc::clone(&self.time),
        }
    }
}

/// System audio written to a raw file while a segment runs. FFmpeg could read it from a pipe, but then its standard input
/// could not take the `q` that ends a recording cleanly.
struct PcmWriter {
    stop: Arc<AtomicBool>,
    done: Receiver<()>,
}

/// The windows of the Studio that a recording can leave out, by the title the shell gives them: the pill with its popovers and its
/// countdown, and the floating picture of the camera.
pub const OWN_WINDOWS: [&str; 2] = ["studio-hud", "studio-webcam"];

/// The raw audio of one segment.
#[derive(Clone, Debug)]
pub(crate) struct SystemSound {
    /// The segment it belongs to.
    pub segment: String,
    /// The raw file; it begins with the picture.
    pub pcm: String,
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
    /// The length of each finished segment.
    lengths_ms: Vec<f64>,
    /// How long the video ran before the telemetry began: the part under the countdown.
    offset_ms: Option<f64>,
    /// What the user was told already.
    told: LeftOut,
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

/// The raw system audio of the segment `path`.
pub(crate) fn system_path(path: &str) -> String {
    Path::new(path)
        .with_extension("system.pcm")
        .to_string_lossy()
        .into_owned()
}

/// The name of a file without its folder.
pub(crate) fn file_name(path: &str) -> Option<String> {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

impl StudioRun {
    /// The session as it is while the recording runs.
    pub fn manifest(&self, kind: CaptureSourceKind) -> SessionManifest {
        let camera = self.setup.camera.as_ref().map(|_| camera_path(&self.video));
        SessionManifest {
            video_file_name: file_name(&self.video).unwrap_or_default(),
            webcam_file_name: camera.as_deref().and_then(file_name),
            capture_source_kind: kind,
            start_offset_ms: self.start_offset_ms().round() as i64,
            state: SessionState::Recording,
            clicks_captured: self
                .telemetry
                .as_ref()
                .is_none_or(|telemetry| telemetry.hears_buttons()),
            ..SessionManifest::default()
        }
    }

    /// The recording that will become `video`.
    pub fn new(setup: StudioSetup, fs: Arc<dyn FileSystem>, video: &str) -> Self {
        Self {
            setup,
            fs,
            video: video.to_owned(),
            telemetry: None,
            recorded_ms: 0.0,
            lengths_ms: Vec::new(),
            offset_ms: None,
            told: LeftOut::default(),
            pcm: None,
            sounds: Vec::new(),
        }
    }

    /// How old the picture `first` is now.
    fn age(&self, first: &FirstFrame) -> f64 {
        first.age_ms(self.setup.time.uptime_ms(), self.setup.time.now_ms() as f64)
    }

    /// The part of the video before the recording proper, in milliseconds.
    pub fn start_offset_ms(&self) -> f64 {
        self.offset_ms.unwrap_or_default()
    }

    /// The telemetry gets the time of the picture. `counted`: the first segment ran under a countdown until now, and the
    /// recording proper begins here.
    pub fn telemetry_began(&mut self, first: &FirstFrame, area: Rect<Physical>, counted: bool) {
        let telemetry = Arc::clone(self.telemetry.get_or_insert_with(|| {
            TelemetryRecorder::start(self.setup.telemetry.clone(), CaptureArea::Rect(area), &self.video)
        }));
        // Read after the start of the telemetry, which takes about 50 ms: the clicks would be so much too early
        let age = self.age(first);
        // What was recorded under the countdown comes before the time zero of the telemetry
        let offset = *self.offset_ms.get_or_insert(if counted { age } else { 0.0 });
        // The finished segments are as long as FFmpeg says, so no pause adds an error
        telemetry.align(self.recorded_ms + age - offset, area);
        telemetry.resume();
    }

    /// FFmpeg records the segment `path`: the system audio starts.
    pub fn sound_began(&mut self, first: &FirstFrame, path: &str) {
        let age = self.age(first);
        // A recording without the sound of the OS has nothing to start
        let Some(started) = self.setup.system_audio.as_ref().map(|audio| audio.start()) else {
            return;
        };
        // A refused permission leaves the recording without this sound
        match started {
            Ok(stream) => self.write_pcm(stream, age, path),
            Err(_) => {
                tracing::warn!("the system audio did not start");
                self.setup.left_out.system_audio = true;
            }
        }
    }

    /// FFmpeg's own device records, which has every window: the user is told once in each run of the app.
    pub fn records_with_device(&mut self) {
        // A setting that is off promised nothing
        if !self.setup.hidden.is_empty() && !self.setup.pill_told.swap(true, Ordering::SeqCst) {
            self.setup.left_out.pill_shows = true;
        }
    }

    /// What the recording goes on without, once; `None` when the user knows it already.
    pub fn news_of_left_out(&mut self) -> Option<LeftOut> {
        let missing = self.setup.left_out;
        let news = missing.any() && missing != self.told;
        self.told = missing;
        news.then_some(missing)
    }

    /// Copies `stream` into a file next to the segment until the segment ends. `age_ms`: how old its picture is now.
    fn write_pcm(&mut self, mut stream: Box<dyn PcmStream>, age_ms: f64, segment: &str) {
        let sound = SystemSound {
            segment: segment.to_owned(),
            pcm: system_path(segment),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (ended, done) = mpsc::channel();
        let (flag, fs, target) = (Arc::clone(&stop), Arc::clone(&self.fs), sound.clone());
        let began = std::time::Instant::now();
        let copy = move || {
            let mut chunk = vec![0; PCM_CHUNK];
            let mut first = true;
            // Until the segment ends, the source ends or the disk is full
            while let Ok(read) = stream.read(&mut chunk) {
                // Nothing read is the end of the source; what came after the stop is not part of the segment
                if read == 0 || flag.load(Ordering::SeqCst) {
                    break;
                }
                // The first bytes were recorded just before they arrived. Silence fills the time since the picture, so that
                // the file needs no other information, also after a crash
                if first {
                    let arrived = age_ms + began.elapsed().as_secs_f64() * 1000.0;
                    let late = (arrived - read as f64 / PCM_BYTES_PER_MS).max(0.0);
                    let silence = vec![
                        0;
                        (late * PCM_BYTES_PER_MS / PCM_SAMPLE).round() as usize
                            * PCM_SAMPLE as usize
                    ];
                    let _ = fs.append(Path::new(&target.pcm), &silence);
                    first = false;
                }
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
        let length = length.map_or(elapsed_ms, |ms| ms as f64);
        self.recorded_ms += length;
        self.lengths_ms.push(length);
    }

    /// Where the segments end that others follow: the telemetry counts on it, and a file can be longer.
    pub fn ends_ms(&self) -> &[f64] {
        self.lengths_ms.split_last().map_or(&[], |(_, before)| before)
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
        self.lengths_ms.clear();
        self.offset_ms = None;
        // A missing file is fine
        for path in segments
            .iter()
            .map(String::as_str)
            .chain([current])
            .filter(|path| !path.is_empty())
        {
            let _ = self.fs.delete(Path::new(&camera_path(path)));
        }
        let _ = self.fs.delete(Path::new(&SessionManifest::path_for(&self.video)));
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
