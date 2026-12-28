//! The headless screen recorder: which rectangle to record, the segment loop (pause ends a segment, resume starts the
//! next), stop / restart / abort, joining the segments and the hand-over to the file task.
//!
//! Original: `ScreenRecordingManager` and `ScreenRecorder`. Ported from: `$TS packages/core/src/services/
//! recording-service.ts` (`start`, `stop`, `pause`, `abort`, `restart`, `toggle`, `deliver`) and `app-service.ts`
//! (`requestExit`). The region comes from the host (the overlay is a UI piece); FFmpeg runs through the live
//! supervisor, so a stop is `q` on stdin.

use crate::ffmpeg::supervise::{SuperviseError, Watch, failure_text, run, run_watched};
use crate::screen_feed::{STUDIO_FPS, ScreenFeed};
use crate::studio::{StudioRun, StudioSetup, camera_path, file_name, system_path};
use crate::telemetry::TelemetryRecorder;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_contracts::os::Os;
use sx_cursor_telemetry::{from_lines, telemetry_path, to_json};
use sx_ffmpeg::FfmpegOptions;
use sx_ffmpeg::custom::{CustomCommandValues, build_custom_command_args};
use sx_ffmpeg::mix::ExtraAudioInput;
use sx_ffmpeg::parse::parse_input_start;
use sx_ffmpeg::recording::{
    CaptureRect, PlatformSources, RecordingArgsInput, RecordingExtras, build_recording_args,
};
use sx_ffmpeg::studio::{
    FirstFrame, ScreenInput, StudioArgsInput, studio_args, studio_concat_args, studio_system_args,
};
use sx_geometry::{Physical, Rect};
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_recording_model::devices::CatalogDevice;
use sx_recording_model::extras::LeftOut;
use sx_recording_model::mac_screen::{RecordingDisplay, resolve_avfoundation_screen};
use sx_recording_model::plan::{
    PlanCapture, PlanInput, RecordingOutput, RecordingPlan, concat_args, concat_list, concat_list_until,
    hardware_encoders, joined_path, plan_recording, segment_path,
};
use sx_recording_model::state_machine::{RecorderEvent, RecorderState, is_recording_active, next_state};
use sx_studio_model::{CaptureSourceKind, SessionManifest, SessionState, SourceName};

/// How the rectangle to record is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartMethod {
    /// The user picks a region.
    Region,
    /// The active window.
    ActiveWindow,
    /// A region set up in the task settings.
    CustomRegion,
    /// The region of the previous recording.
    LastRegion,
}

/// Why nothing started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotStarted {
    /// Another recording is running.
    Busy,
    /// FFmpeg is not available.
    Ffmpeg,
    /// The user cancelled the region, or there is no last region.
    Cancelled,
    /// The plan refused: the message says why.
    Problem(String),
}

/// How a recording ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The file is finished at `path`.
    Done {
        /// The final file.
        path: String,
    },
    /// The user aborted; every file is gone.
    Aborted,
    /// FFmpeg failed; the message names its last words.
    Failed {
        /// What went wrong.
        message: String,
    },
    /// Nothing started.
    NotStarted(NotStarted),
}

/// The window, display or area a Studio recording records.
#[derive(Clone, Debug, PartialEq)]
pub struct PickedSource {
    /// Its rectangle.
    pub rect: Rect<Physical>,
    /// What it is called.
    pub name: SourceName,
    /// The id of a window.
    pub window_id: Option<String>,
}

impl PickedSource {
    /// An area of the screen.
    pub fn area(rect: Rect<Physical>) -> Self {
        Self {
            rect,
            name: SourceName::Area(rect.width.max(0.0) as u32, rect.height.max(0.0) as u32),
            window_id: None,
        }
    }

    /// What the session says it is: a display and an area are both a part of the screen.
    pub fn kind(&self) -> CaptureSourceKind {
        self.window_id
            .as_ref()
            .map_or(CaptureSourceKind::Screen, |_| CaptureSourceKind::Window)
    }
}

/// What the recorder asks of the app around it.
pub trait RecorderHost: Send + Sync {
    /// The region the user picks; `None` = cancelled.
    fn pick_region(&self) -> Option<Rect<Physical>>;
    /// The window, display or area a Studio recording records; `None` = cancelled.
    fn pick_source(&self) -> Option<PickedSource> {
        self.pick_region().map(PickedSource::area)
    }
    /// A source picked earlier as it is now; `None` when it is gone.
    fn current_source(&self, picked: &PickedSource) -> Option<PickedSource> {
        Some(picked.clone())
    }
    /// The active window's rectangle (its client area when asked).
    fn active_window_rect(&self, client_area: bool) -> Option<Rect<Physical>>;
    /// The custom region of the task settings.
    fn custom_region(&self) -> Option<Rect<Physical>>;
    /// The union of the screens.
    fn virtual_screen(&self) -> Rect<Physical>;
    /// Asks whether the recording may be thrown away.
    fn confirm_abort(&self) -> bool;
    /// The after-capture window: the file name it ends with; `None` = Cancel.
    fn review_after_capture(&self, file_name: &str) -> Option<String>;
    /// Hands the finished file to the file task.
    fn run_file_job(&self, path: &str);
    /// Every display, for the macOS screen choice; none when unknown.
    fn displays(&self) -> Vec<RecordingDisplay> {
        Vec::new()
    }
    /// The screen devices of the avfoundation catalog; none when unknown.
    fn screens(&self) -> Vec<CatalogDevice> {
        Vec::new()
    }
    /// The X11 screen of this session (`DISPLAY`); none outside X11.
    fn x11_display(&self) -> Option<String> {
        std::env::var("DISPLAY").ok().filter(|d| !d.is_empty())
    }
    /// Told once which recorder this host serves, so a window host can follow it.
    fn attach(&self, _recorder: &Arc<Recorder>) {}
}

/// What the recorder tells its listeners while it works.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    /// The state changed.
    State(RecorderState),
    /// Seconds left of the start delay.
    Countdown(u32),
    /// The second pass is this far (0..=100).
    Encoding(f64),
    /// The Studio records without these sources.
    LeftOut(LeftOut),
}

/// A listener; it runs while the recorder's lock is held, so it must not call the recorder.
pub type Listener = Arc<dyn Fn(Note) + Send + Sync>;

/// The waits of a recording.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// One countdown step (1 s).
    pub countdown_step: Duration,
    /// How long FFmpeg gets to print its first frame (15 s).
    pub first_frame: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            countdown_step: Duration::from_secs(1),
            first_frame: Duration::from_secs(15),
        }
    }
}

/// How the start delay ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Counted {
    Done,
    Aborted,
    /// FFmpeg ended while the seconds were counted.
    Over,
}

/// A Studio recording whose FFmpeg already runs under the countdown (plan v8 D16).
struct Warm<'a> {
    studio: &'a mut StudioRun,
    prepared: &'a Prepared,
    /// The first frame, once FFmpeg reported it.
    first: Option<FirstFrame>,
    /// The countdown is over.
    counted: bool,
    /// There was one.
    under_countdown: bool,
}

/// What `prepare` decided.
struct Prepared {
    ffmpeg: String,
    plan: RecordingPlan,
    /// The file FFmpeg records into (the lossless intermediate of a two-pass recording).
    target: String,
    /// The file the user gets.
    final_path: String,
    /// What a Studio recording records.
    source_kind: CaptureSourceKind,
}

/// `path` with another extension.
fn with_extension(path: &str, extension: &str) -> String {
    PathBuf::from(path)
        .with_extension(extension)
        .to_string_lossy()
        .into_owned()
}

/// A rectangle as FFmpeg's whole-pixel area.
fn capture_rect(rect: &Rect<Physical>) -> CaptureRect {
    CaptureRect {
        x: rect.x.round() as i32,
        y: rect.y.round() as i32,
        width: rect.width.round() as i32,
        height: rect.height.round() as i32,
    }
}

/// True while the plan has swapped the configured codec for a hardware encoder.
fn hardware_substituted(config: &RecorderConfig, options: &FfmpegOptions) -> bool {
    options.video_codec != config.options.video_codec
        && hardware_encoders(config.platform).contains(&options.video_codec.as_str())
}

/// The sound a video recording has besides the capture's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    /// The devices FFmpeg records, in mix order.
    pub inputs: Vec<ExtraAudioInput>,
    /// The sounds `inputs` stands for.
    pub recorded: LeftOut,
    /// The sounds that were asked for but have no device.
    pub left_out: LeftOut,
}

/// The settings one recording reads.
#[derive(Clone, Debug)]
pub struct RecorderConfig {
    /// The FFmpeg executable; `None` = not available.
    pub ffmpeg: Option<String>,
    /// Encoder options.
    pub options: FfmpegOptions,
    /// Capture settings.
    pub capture: PlanCapture,
    /// The OS.
    pub platform: Os,
    /// Where the finished file goes.
    pub output_path: String,
    /// `ScreenRecordAskConfirmationOnAbort`.
    pub confirm_abort: bool,
    /// The microphone and the sound of the computer; a Studio recording has its own.
    pub sound: Sound,
    /// The encoders FFmpeg lists (`-encoders`), for the hardware choice; `None` = unknown.
    pub encoders: Option<HashSet<String>>,
    /// Show the after-capture window.
    pub after_capture_window: bool,
    /// `CaptureClientArea` for the active window method.
    pub client_area: bool,
}

/// What a command asked the running loop to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    None,
    Stop,
    Pause,
    Resume,
    Abort,
    Restart,
}

struct Shared {
    state: RecorderState,
    intent: Intent,
    /// Ends the running segment gracefully.
    stop: CancelToken,
    /// Ends the running segment and discards it.
    cancel: CancelToken,
    last_region: Option<Rect<Physical>>,
    confirm_abort: bool,
    listeners: Vec<Listener>,
    /// The region as the bar moved it; the next segment records there.
    live_rect: Option<Rect<Physical>>,
    /// The union of the screens, the limit of a move.
    screen: Rect<Physical>,
    /// The pointer telemetry of a Studio recording, which a pause stops at once.
    telemetry: Option<Arc<TelemetryRecorder>>,
}

/// One recorder per app.
pub struct Recorder {
    runner: Arc<dyn ProcessRunner>,
    fs: Arc<dyn FileSystem>,
    host: Arc<dyn RecorderHost>,
    timing: Timing,
    shared: Mutex<Shared>,
    wake: Condvar,
}

/// The message of a failure that keeps what was recorded. The toast shows one line, so it is short and names only the file; the
/// folder is the one every recording goes to.
fn kept(what: &str, path: &str) -> String {
    let name = Path::new(path).file_name().unwrap_or_default().to_string_lossy();
    format!("{what} Kept: {name}")
}

impl Recorder {
    /// A recorder over a process runner, a file system and the host.
    pub fn new(
        runner: Arc<dyn ProcessRunner>,
        fs: Arc<dyn FileSystem>,
        host: Arc<dyn RecorderHost>,
    ) -> Arc<Self> {
        Self::with_timing(runner, fs, host, Timing::default())
    }

    /// Like [`Recorder::new`], with other waits (tests count seconds in milliseconds).
    pub fn with_timing(
        runner: Arc<dyn ProcessRunner>,
        fs: Arc<dyn FileSystem>,
        host: Arc<dyn RecorderHost>,
        timing: Timing,
    ) -> Arc<Self> {
        Arc::new(Self {
            runner,
            fs,
            host,
            timing,
            shared: Mutex::new(Shared {
                state: RecorderState::Idle,
                intent: Intent::None,
                stop: CancelToken::default(),
                cancel: CancelToken::default(),
                last_region: None,
                confirm_abort: false,
                listeners: Vec::new(),
                live_rect: None,
                screen: Rect::new(0.0, 0.0, 0.0, 0.0),
                telemetry: None,
            }),
            wake: Condvar::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        // A panic elsewhere must not lock the recorder for good
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The current state.
    pub fn state(&self) -> RecorderState {
        self.lock().state
    }

    /// Whether an abort asks first (`ScreenRecordAskConfirmationOnAbort` of the running recording).
    pub fn asks_before_abort(&self) -> bool {
        self.lock().confirm_abort
    }

    /// The region of the last recording.
    pub fn last_region(&self) -> Option<Rect<Physical>> {
        self.lock().last_region
    }

    /// Remembers a region for the last-region method.
    pub fn set_last_region(&self, rect: Rect<Physical>) {
        self.lock().last_region = Some(rect);
    }

    /// Registers a listener for the state, the countdown and the second pass.
    pub fn subscribe(&self, listener: Listener) {
        self.lock().listeners.push(listener);
    }

    /// Tells every listener.
    fn tell(shared: &Shared, note: Note) {
        // Each listener hears each note
        for listener in &shared.listeners {
            listener(note);
        }
    }

    /// Applies an event; one that does not apply in this state is ignored.
    fn go(shared: &mut Shared, event: RecorderEvent) {
        // `next_state` says `None` for an event that does not apply
        if let Some(next) = next_state(shared.state, event) {
            shared.state = next;
            Self::tell(shared, Note::State(next));
        }
    }

    /// Records until stopped; blocks the calling thread.
    pub fn start(&self, method: StartMethod, output: RecordingOutput, config: &RecorderConfig) -> Outcome {
        self.start_with(method, output, config, None)
    }

    /// Records the raw files of a Studio recording until stopped; blocks the calling thread. The result is the video;
    /// nothing is handed to the file task.
    pub fn start_studio(&self, method: StartMethod, config: &RecorderConfig, setup: StudioSetup) -> Outcome {
        self.start_with(method, RecordingOutput::Studio, config, Some(setup))
    }

    fn start_with(
        &self,
        method: StartMethod,
        output: RecordingOutput,
        config: &RecorderConfig,
        setup: Option<StudioSetup>,
    ) -> Outcome {
        // 1. One recording at a time; a finished one makes room
        {
            let mut s = self.lock();
            // A running recording refuses the second start
            if is_recording_active(s.state) {
                return Outcome::NotStarted(NotStarted::Busy);
            }
            s.state = RecorderState::Idle;
            Self::go(&mut s, RecorderEvent::Begin);
            s.intent = Intent::None;
            s.confirm_abort = config.confirm_abort;
        }
        // 2. Anything that refuses to start leaves the recorder idle again
        match self.prepare(method, output, config) {
            Ok(prepared) => {
                let mut studio =
                    setup.map(|setup| StudioRun::new(setup, Arc::clone(&self.fs), &prepared.final_path));
                let outcome = self.record(config, &prepared, &mut studio);
                self.lock().telemetry = None;
                outcome
            }
            Err(not_started) => {
                self.lock().state = RecorderState::Idle;
                Outcome::NotStarted(not_started)
            }
        }
    }

    /// FFmpeg, the rectangle and the plan; or why nothing starts.
    fn prepare(
        &self,
        method: StartMethod,
        output: RecordingOutput,
        config: &RecorderConfig,
    ) -> Result<Prepared, NotStarted> {
        // FFmpeg must be there before anything is asked of the user
        let Some(ffmpeg) = config.ffmpeg.clone() else {
            return Err(NotStarted::Ffmpeg);
        };
        // The rectangle comes from where the method says
        let mut source_kind = CaptureSourceKind::Screen;
        // Studio asks with its own picker
        let picked = match method {
            StartMethod::Region if output == RecordingOutput::Studio => {
                self.host.pick_source().map(|picked| {
                    source_kind = picked.kind();
                    picked.rect
                })
            }
            StartMethod::Region => self.host.pick_region(),
            StartMethod::ActiveWindow => self.host.active_window_rect(config.client_area),
            StartMethod::CustomRegion => self.host.custom_region(),
            StartMethod::LastRegion => self.lock().last_region,
        };
        // No rectangle means the user cancelled or none is remembered
        let Some(rect) = picked else {
            return Err(NotStarted::Cancelled);
        };
        let screen = self.host.virtual_screen();
        // The plan cuts the rectangle to the screens and to an even size
        let plan = plan_recording(&PlanInput {
            output,
            capture: config.capture.clone(),
            options: config.options.clone(),
            platform: config.platform,
            encoders: config.encoders.clone(),
            rect,
            virtual_screen: screen,
        })
        .map_err(|problem| NotStarted::Problem(problem.text().to_owned()))?;
        // The cut rectangle is what the next "last region" start uses
        {
            let mut s = self.lock();
            s.last_region = Some(plan.rect);
            s.live_rect = Some(plan.rect);
            s.screen = screen;
        }
        // A two-pass recording writes a lossless intermediate first; the final file has the final extension
        let final_path = with_extension(&config.output_path, &plan.final_extension);
        // let target = if plan.two_pass { with_extension(&config.output_path, &plan.extension) } els
        let target = if plan.two_pass {
            with_extension(&config.output_path, &plan.extension)
        } else {
            final_path.clone()
        };
        Ok(Prepared {
            ffmpeg,
            plan,
            target,
            final_path,
            source_kind,
        })
    }

    /// The FFmpeg arguments of one segment: a custom template, or the generated recording arguments.
    fn segment_args(
        &self,
        config: &RecorderConfig,
        prepared: &Prepared,
        options: &FfmpegOptions,
        path: &str,
        (studio, lead): (Option<&StudioRun>, f64),
        (screen, sound): (Option<&ScreenInput>, &Sound),
    ) -> Option<Vec<String>> {
        let plan = &prepared.plan;
        // The region as it is now: a move while waiting or paused changed it
        let area = self.lock().live_rect.unwrap_or(plan.rect);
        // A custom command template replaces the generated argv; it cannot describe the files of the Studio
        if studio.is_none() && options.use_custom_commands && !options.custom_commands.is_empty() {
            return build_custom_command_args(
                &options.custom_commands,
                &CustomCommandValues {
                    fps: f64::from(plan.fps),
                    area: capture_rect(&area),
                    draw_cursor: true,
                    duration: plan.duration_seconds,
                    output: path.to_owned(),
                },
            )
            .ok();
        }
        // macOS records one whole screen and crops: the screen holding the region and the region clipped to it
        let mac = (config.platform == Os::Macos)
            .then(|| resolve_avfoundation_screen(area, &self.host.displays(), &self.host.screens()))
            .flatten();
        let capture_area = mac.map_or(area, |m| m.area);
        let recording = RecordingArgsInput {
            options: options.clone(),
            platform: config.platform,
            is_recording: true,
            // The intermediate of a two-pass recording is lossless
            is_lossless: plan.two_pass,
            input_path: None,
            output_path: path.to_owned(),
            fps: f64::from(screen.map_or(plan.fps, |_| STUDIO_FPS)),
            capture_area: capture_rect(&capture_area),
            draw_cursor: true,
            // The part under the countdown is not part of the wanted length
            duration: (plan.duration_seconds > 0.0).then_some(plan.duration_seconds + lead),
            // Each builder reads only the source of its own OS
            sources: Some(PlatformSources {
                avfoundation: mac.map(|m| m.source),
                x11_display: self.host.x11_display(),
                ..PlatformSources::default()
            }),
            extras: (!sound.inputs.is_empty()).then(|| RecordingExtras {
                audio: sound.inputs.clone(),
                camera: None,
            }),
        };
        // The Studio records the same screen into other files
        match studio {
            Some(studio) => studio_args(&StudioArgsInput {
                recording,
                tracks: studio.setup.tracks.clone(),
                camera: studio.setup.camera.clone().map(|args| (args, camera_path(path))),
                screen: screen.cloned(),
            }),
            None => build_recording_args(&recording),
        }
    }

    /// The screen from the OS for the next segment; `None` when it refuses.
    fn open_screen(
        &self,
        studio: &StudioRun,
        plan: &RecordingPlan,
        stop: &CancelToken,
    ) -> Option<ScreenFeed> {
        let streamer = studio.setup.screen.as_ref()?;
        let area = self.lock().live_rect.unwrap_or(plan.rect);
        let services = (Arc::clone(&studio.setup.time), stop.clone());
        // FFmpeg's own device records then
        ScreenFeed::open(
            &**streamer,
            self.runner.as_ref(),
            (area, &studio.setup.hidden),
            services,
        )
        .inspect_err(|error| tracing::warn!("the OS does not deliver the screen: {error}"))
        .ok()
    }

    /// The start delay: one announced second at a time. A start command skips the rest, a restart counts again, an abort
    /// ends it. `over` ends it as well: the FFmpeg that runs under it is gone.
    fn countdown(&self, seconds: f64, over: &AtomicBool) -> Counted {
        let total = seconds.ceil().max(1.0) as u32;
        let mut remaining = total;
        let mut s = self.lock();
        Self::go(&mut s, RecorderEvent::Countdown);
        // One pass per announced second
        while remaining > 0 {
            // Nothing records any more
            if over.load(Ordering::SeqCst) {
                return Counted::Over;
            }
            Self::tell(&s, Note::Countdown(remaining));
            let deadline = Instant::now() + self.timing.countdown_step;
            // Wait out the second unless a command arrives first
            while s.intent == Intent::None && !over.load(Ordering::SeqCst) {
                let left = deadline.saturating_duration_since(Instant::now());
                // The second is over
                if left.is_zero() {
                    break;
                }
                s = self
                    .wake
                    .wait_timeout(s, left)
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0;
            }
            // A command decides what the countdown does next
            match s.intent {
                Intent::None => remaining -= 1,
                // Start now: the rest of the delay is skipped
                Intent::Stop | Intent::Pause | Intent::Resume => {
                    s.intent = Intent::None;
                    // return Counted::Done
                    return Counted::Done;
                }
                // Restart counts from the start again
                Intent::Restart => {
                    s.intent = Intent::None;
                    Self::go(&mut s, RecorderEvent::Restart);
                    Self::go(&mut s, RecorderEvent::Countdown);
                    remaining = total;
                }
                // Intent::Abort => return Counted::Aborted
                Intent::Abort => return Counted::Aborted,
            }
        }
        Counted::Done
    }

    /// Makes the tokens of the segment that starts now the ones the commands use.
    fn install_tokens(&self, stop: &CancelToken, cancel: &CancelToken) {
        let mut s = self.lock();
        s.stop = stop.clone();
        s.cancel = cancel.clone();
        // A command that came before the segment existed still applies to it
        match s.intent {
            Intent::Stop | Intent::Pause => s.stop.cancel(),
            Intent::Abort | Intent::Restart => s.cancel.cancel(),
            Intent::None | Intent::Resume => {}
        }
    }

    /// Runs `ffmpeg`, with a countdown of `seconds` beside it when there is one. The commands reach the countdown first and
    /// FFmpeg's tokens after it.
    fn run_counted<T>(
        &self,
        seconds: Option<f64>,
        (stop, cancel): (&CancelToken, &CancelToken),
        (warm, area): (&Mutex<Warm<'_>>, Rect<Physical>),
        ffmpeg: impl FnOnce() -> T,
    ) -> T {
        // Without a countdown there is nothing to do beside it
        let Some(seconds) = seconds else {
            return ffmpeg();
        };
        let over = AtomicBool::new(false);
        let count = || {
            // What the end of the seconds means for FFmpeg
            match self.countdown(seconds, &over) {
                Counted::Done => {
                    self.install_tokens(stop, cancel);
                    let mut warm = warm.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    warm.counted = true;
                    self.begin_studio(&mut warm, area);
                }
                Counted::Aborted => cancel.cancel(),
                Counted::Over => {}
            }
        };
        std::thread::scope(|scope| {
            let counting = std::thread::Builder::new()
                .name("countdown".into())
                .spawn_scoped(scope, count);
            // Without a free thread nobody would end the countdown: the recording is given up
            if counting.is_err() {
                cancel.cancel();
            }
            let result = ffmpeg();
            over.store(true, Ordering::SeqCst);
            // Under the lock, so that the countdown is not just about to wait
            drop(self.lock());
            self.wake.notify_all();
            result
        })
    }

    /// The recording proper begins when the first frame is there and the countdown is over, whichever comes last.
    fn begin_studio(&self, warm: &mut Warm<'_>, area: Rect<Physical>) {
        // The other one is still to come
        let Some(first) = warm.first.filter(|_| warm.counted) else {
            return;
        };
        // The telemetry runs before anyone can press Pause
        warm.studio.telemetry_began(&first, area, warm.under_countdown);
        // Now it is known how long the countdown was and whether clicks are heard
        self.write_manifest(warm.prepared, warm.studio);
        let mut s = self.lock();
        s.telemetry.clone_from(&warm.studio.telemetry);
        Self::go(&mut s, RecorderEvent::Started);
        // Said once the recording runs, so that nobody waits for a sound that never comes
        if let Some(missing) = warm.studio.news_of_left_out() {
            Self::tell(&s, Note::LeftOut(missing));
        }
    }

    /// The segment loop, the join, the second pass and the hand-over.
    fn record(
        &self,
        config: &RecorderConfig,
        prepared: &Prepared,
        studio: &mut Option<StudioRun>,
    ) -> Outcome {
        let plan = &prepared.plan;
        let mut options = plan.options.clone();
        let mut sound = config.sound.clone();
        let mut segments: Vec<String> = Vec::new();
        let mut index: u32 = 0;
        let mut recorded = Duration::ZERO;
        // True for the pass after a hardware encoder failed: the start delay has already been counted down
        let mut retry = false;
        let mut own_screen = studio
            .as_ref()
            .is_some_and(|studio| studio.setup.screen.is_some());
        // One pass per segment; a pause, a restart and the end of a segment all come back here
        loop {
            // 1. The start delay, before the first segment only. The Studio records under it, see below
            let delayed = segments.is_empty() && plan.start_delay_seconds > 0.0;
            // Studio counts over a running FFmpeg instead
            if delayed && !retry && studio.is_none() {
                // An abort during the delay ends the recording
                if self.countdown(plan.start_delay_seconds, &AtomicBool::new(false)) == Counted::Aborted {
                    let mut s = self.lock();
                    Self::go(&mut s, RecorderEvent::Abort);
                    // return Outcome::Aborted
                    return Outcome::Aborted;
                }
                // A restart left the state at the countdown; a skip or the end goes on to FFmpeg
            }
            retry = false;
            let path = segment_path(&prepared.target, index);
            // An attempt that failed under the countdown counts again: the seconds belong to the recording that works
            let warm = delayed && studio.is_some();
            let (stop, cancel) = (CancelToken::default(), CancelToken::default());
            // Under the countdown the commands go to the countdown first
            if !warm {
                self.install_tokens(&stop, &cancel);
            }
            // A countdown over a running FFmpeg is part of the segment
            let lead = if warm { plan.start_delay_seconds } else { 0.0 };
            // The OS delivers the screen when it can. It ends with this pass
            let feed = own_screen
                .then(|| self.open_screen(studio.as_ref()?, plan, &stop))
                .flatten();
            // The parts of one recording must be alike, so it is finished with what it has
            if own_screen && feed.is_none() && !segments.is_empty() {
                break;
            }
            own_screen = feed.is_some();
            // The device of FFmpeg cannot leave a window out
            if let Some(studio) = studio.as_mut().filter(|_| !own_screen) {
                studio.records_with_device();
            }
            // The arguments differ per segment
            let screen = feed.as_ref().map(ScreenFeed::input);
            let parts = (studio.as_ref(), lead);
            // No usable source cannot be recorded
            let Some(args) = self.segment_args(config, prepared, &options, &path, parts, (screen, &sound))
            else {
                // Nothing to record fails the run
                return self.finish_failed(&segments, "There is nothing to record.");
            };
            let request = SpawnRequest {
                program: prepared.ffmpeg.clone(),
                args,
                env: Vec::new(),
                cwd: None,
            };
            let began = Instant::now();
            // The first progress line is the first frame: the state becomes Recording
            let area = self.lock().live_rect.unwrap_or(plan.rect);
            let watch = |on_frame: &mut dyn FnMut(&FirstFrame)| {
                run_watched(
                    self.runner.as_ref(),
                    request,
                    &cancel,
                    &stop,
                    None,
                    &mut |_| {},
                    Watch {
                        first_frame: Some(self.timing.first_frame),
                        on_frame,
                    },
                )
            };
            // The Studio's own files begin with the first frame, the classic recording only changes its state
            let result = match studio.as_mut() {
                Some(studio) => {
                    let warmed = Mutex::new(Warm {
                        studio,
                        prepared,
                        first: None,
                        counted: !warm,
                        under_countdown: warm,
                    });
                    let seconds = warm.then_some(plan.start_delay_seconds);
                    self.run_counted(seconds, (&stop, &cancel), (&warmed, area), || {
                        watch(&mut |first: &FirstFrame| {
                            let mut warmed = warmed.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                            warmed.studio.sound_began(first, &path);
                            self.write_manifest(warmed.prepared, warmed.studio);
                            warmed.first = Some(*first);
                            self.begin_studio(&mut warmed, area);
                        })
                    })
                }
                None => watch(&mut |_: &FirstFrame| {
                    let mut s = self.lock();
                    Self::go(&mut s, RecorderEvent::Started);
                    // Said once the recording runs, so that nobody talks into a microphone that is not recorded
                    let missing = std::mem::take(&mut sound.left_out);
                    // Nothing is said when everything is recorded
                    if missing.any() {
                        Self::tell(&s, Note::LeftOut(missing));
                    }
                }),
            };
            // The Studio needs the exact length of the segment
            if let (Some(studio), Ok(done)) = (studio.as_mut(), &result) {
                studio.segment_ended(&done.log, began.elapsed().as_secs_f64() * 1000.0);
            }
            let intent = self.lock().intent;
            // What the segment's end means depends on what was asked
            match (result, intent) {
                (Err(SuperviseError::Cancelled), Intent::Restart) => {
                    // A restart throws everything away and records again from the first segment
                    self.discard(&segments, &path, studio);
                    segments.clear();
                    index = 0;
                    recorded = Duration::ZERO;
                    let mut s = self.lock();
                    s.intent = Intent::None;
                    Self::go(&mut s, RecorderEvent::Restart);
                    // The restarted recording counts its delay down again
                    retry = false;
                }
                (Err(SuperviseError::Cancelled), _) => {
                    // An abort leaves no file behind and reaches no hand-over
                    self.discard(&segments, &path, studio);
                    let mut s = self.lock();
                    Self::go(&mut s, RecorderEvent::Abort);
                    // The abort ends the recording
                    return Outcome::Aborted;
                }
                (Err(SuperviseError::StartFailed), _) => {
                    // The process could not start at all
                    return self.give_up(
                        &segments,
                        &path,
                        studio,
                        "FFmpeg could not be started.".to_owned(),
                    );
                }
                (Err(SuperviseError::NoFrame), _) => {
                    // FFmpeg never captured a frame within the deadline
                    return self.give_up(
                        &segments,
                        &path,
                        studio,
                        "FFmpeg did not start capturing in time.".to_owned(),
                    );
                }
                (Ok(done), intent) => {
                    // A segment FFmpeg could not write is a failure; the code of a stop we asked for is not
                    let failed = self.fs.stat(Path::new(&path)).is_err()
                        || (done.code != Some(0) && intent == Intent::None);
                    // An FFmpeg that cannot use the screen of the OS gets its own device
                    if failed && segments.is_empty() && own_screen {
                        self.discard(&segments, &path, studio);
                        own_screen = false;
                        retry = true;
                        let mut s = self.lock();
                        Self::go(&mut s, RecorderEvent::Restart);
                        // The same segment is recorded again
                        continue;
                    }
                    // A substituted hardware encoder that cannot run is replaced by the configured codec, once
                    if failed && segments.is_empty() && hardware_substituted(config, &options) {
                        self.discard(&segments, &path, studio);
                        options.video_codec = config.options.video_codec.clone();
                        retry = true;
                        let mut s = self.lock();
                        Self::go(&mut s, RecorderEvent::Restart);
                        // The same segment is recorded again
                        continue;
                    }
                    // A sound that cannot be recorded (no permission, a device in use) does not cost the video, once
                    if failed && segments.is_empty() && !sound.inputs.is_empty() {
                        self.discard(&segments, &path, studio);
                        tracing::warn!("recording again without sound: FFmpeg could not record it");
                        sound = Sound {
                            left_out: sound.recorded,
                            ..Sound::default()
                        };
                        retry = true;
                        let mut s = self.lock();
                        Self::go(&mut s, RecorderEvent::Restart);
                        // The same segment is recorded again
                        continue;
                    }
                    // A failed segment names FFmpeg's own last words
                    if failed {
                        return self.give_up(&segments, &path, studio, failure_text(done.code, &done.log));
                    }
                    recorded += began.elapsed();
                    segments.push(path);
                    // Pause keeps the segment and waits for the next command
                    if intent == Intent::Pause {
                        let mut s = self.lock();
                        Self::go(&mut s, RecorderEvent::Pause);
                        // Sleep until a command changes the intent
                        while s.intent == Intent::Pause {
                            s = self
                                .wake
                                .wait(s)
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                        }
                        // What woke the pause decides the next step
                        match s.intent {
                            Intent::Resume => {
                                s.intent = Intent::None;
                                Self::go(&mut s, RecorderEvent::Resume);
                                index += 1;
                            }
                            Intent::Stop => break,
                            Intent::Restart => {
                                drop(s);
                                self.discard(&segments, "", studio);
                                segments.clear();
                                index = 0;
                                recorded = Duration::ZERO;
                                let mut s = self.lock();
                                s.intent = Intent::None;
                                Self::go(&mut s, RecorderEvent::Restart);
                            }
                            Intent::Abort | Intent::None | Intent::Pause => {
                                drop(s);
                                self.discard(&segments, "", studio);
                                let mut s = self.lock();
                                Self::go(&mut s, RecorderEvent::Abort);
                                // The abort ends the recording
                                return Outcome::Aborted;
                            }
                        }
                    } else {
                        // A stop, or the fixed duration that ran out, ends the recording
                        break;
                    }
                }
            }
        }
        // The Studio ends with several files
        match studio {
            Some(studio) => self.finish_studio(prepared, &segments, studio),
            None => self.finish(config, prepared, &segments, recorded),
        }
    }

    /// Joins the segments, runs the second pass of a two-pass or GIF recording, and hands the file on.
    fn finish(
        &self,
        config: &RecorderConfig,
        prepared: &Prepared,
        segments: &[String],
        recorded: Duration,
    ) -> Outcome {
        {
            let mut s = self.lock();
            Self::go(&mut s, RecorderEvent::Stop);
        }
        let output = prepared.target.clone();
        // The output is replaced when it exists
        let _ = self.fs.delete(Path::new(&output));
        // One segment is the file itself; several are joined without re-encoding
        if let [only] = segments {
            // The rename is the whole join
            if self.fs.rename(Path::new(only), Path::new(&output)).is_err() {
                // The segment keeps its own name
                return self.finish_failed(segments, "Saving failed.");
            }
        } else {
            let joined = joined_path(&output);
            let list = format!("{output}.concat.txt");
            // The concat demuxer reads the segments from a list file
            if self
                .fs
                .write_atomic(Path::new(&list), concat_list(segments).as_bytes(), false)
                .is_err()
            {
                // Nothing more to do on this path
                return self.finish_failed(segments, "Joining failed.");
            }
            let request = SpawnRequest {
                program: prepared.ffmpeg.clone(),
                args: concat_args(&list, &joined),
                env: Vec::new(),
                cwd: None,
            };
            let ran = run(
                self.runner.as_ref(),
                request,
                &CancelToken::default(),
                None,
                &mut |_| {},
            );
            let _ = self.fs.delete(Path::new(&list));
            // A failed join keeps nothing half-written
            let joined_ok = matches!(&ran, Ok(done) if done.code == Some(0))
                && self.fs.rename(Path::new(&joined), Path::new(&output)).is_ok();
            // A failed join removes the half-written file
            if !joined_ok {
                let _ = self.fs.delete(Path::new(&joined));
                return self.finish_failed(segments, "Joining failed.");
            }
            self.delete_all(segments, "");
        }
        let mut final_path = output.clone();
        // Two-pass and GIF: the lossless intermediate is encoded into the final format, then dropped
        if prepared.plan.two_pass {
            // match self.encode(config, prepared, recorded)
            match self.encode(config, prepared, recorded) {
                Ok(path) => final_path = path,
                // What was recorded stays; the message says where
                Err(message) => return self.fail(message),
            }
        }
        {
            let mut s = self.lock();
            Self::go(&mut s, RecorderEvent::Finished);
        }
        self.deliver(config, final_path)
    }

    /// Runs FFmpeg to its end; true when it left the file `output`.
    fn makes(&self, ffmpeg: &str, args: Vec<String>, output: &str) -> bool {
        let request = SpawnRequest {
            program: ffmpeg.to_owned(),
            args,
            ..SpawnRequest::default()
        };
        let ran = run(
            self.runner.as_ref(),
            request,
            &CancelToken::default(),
            None,
            &mut |_| {},
        );
        let ok = matches!(&ran, Ok(done) if done.code == Some(0)) && self.fs.stat(Path::new(output)).is_ok();
        // Nothing half-written stays
        if !ok {
            let _ = self.fs.delete(Path::new(output));
        }
        ok
    }

    /// Makes one file of the segments. The segments stay when it fails.
    /// `ends_ms` says where the segments end that others follow.
    fn join(&self, ffmpeg: &str, segments: &[String], ends_ms: &[f64], output: &str) -> bool {
        // One segment is the file itself
        if let [only] = segments {
            let _ = self.fs.delete(Path::new(output));
            return self.fs.rename(Path::new(only), Path::new(output)).is_ok();
        }
        self.concat(ffmpeg, segments, ends_ms, output)
    }

    /// Like [`Self::join`], but also writes a single segment anew: one that FFmpeg could not finish has no length.
    fn concat(&self, ffmpeg: &str, segments: &[String], ends_ms: &[f64], output: &str) -> bool {
        let (joined, list) = (joined_path(output), format!("{output}.concat.txt"));
        let ok = self
            .fs
            .write_atomic(
                Path::new(&list),
                concat_list_until(segments, ends_ms).as_bytes(),
                false,
            )
            .is_ok()
            && self.makes(ffmpeg, studio_concat_args(&list, &joined), &joined)
            && self.fs.rename(Path::new(&joined), Path::new(output)).is_ok();
        let _ = self.fs.delete(Path::new(&list));
        // Only a complete file replaces the segments
        if ok {
            self.delete_all(segments, "");
        }
        ok
    }

    /// Puts the raw system audio `pcm` into its segment. The segment is replaced only by a complete one.
    fn mix(&self, ffmpeg: &str, segment: &str, pcm: &str, kbps: f64) {
        // A source that never delivered anything has no file
        if self.fs.stat(Path::new(pcm)).is_err() {
            return;
        }
        let mixed = joined_path(segment);
        // The raw file begins with the picture
        let args = studio_system_args(segment, pcm, 0.0, kbps, &mixed);
        // Now the sound is in the segment
        if self.makes(ffmpeg, args, &mixed) && self.fs.rename(Path::new(&mixed), Path::new(segment)).is_ok() {
            let _ = self.fs.delete(Path::new(pcm));
        }
    }

    /// Writes the manifest of a running recording. Without it only the recovery of a crash is lost.
    fn write_manifest(&self, prepared: &Prepared, studio: &StudioRun) {
        let manifest = studio.manifest(prepared.source_kind);
        let path = SessionManifest::path_for(&prepared.final_path);
        let written = self
            .fs
            .write_atomic(Path::new(&path), manifest.to_json().as_bytes(), false);
        // The recording itself goes on
        if written.is_err() {
            tracing::warn!("the session manifest could not be written");
        }
    }

    /// Finishes the files of a recording that the app could not finish: `manifest` is its session file. Every file stays when
    /// it fails.
    ///
    /// # Errors
    /// What went wrong, for the user.
    pub fn recover(&self, ffmpeg: &str, manifest: &str) -> Result<(), String> {
        let bytes = self.fs.read(Path::new(manifest)).unwrap_or_default();
        let session = SessionManifest::from_json(&String::from_utf8_lossy(&bytes))
            .ok_or_else(|| "The recording could not be read.".to_owned())?;
        let video = Path::new(manifest)
            .with_file_name(&session.video_file_name)
            .to_string_lossy()
            .into_owned();
        let exists = |path: &str| self.fs.stat(Path::new(path)).is_ok_and(|stat| stat.size > 0);
        // 1. The segments that are there, each with its raw system audio
        let segments: Vec<String> = (0..)
            .map(|index| segment_path(&video, index))
            .take_while(|segment| self.fs.stat(Path::new(segment)).is_ok())
            .filter(|segment| exists(segment))
            .collect();
        // Every segment gets its sound
        for segment in &segments {
            self.mix(
                ffmpeg,
                segment,
                &system_path(segment),
                FfmpegOptions::default().aac_bitrate,
            );
        }
        let parts: Vec<String> = segments
            .iter()
            .map(|segment| camera_path(segment))
            .filter(|part| exists(part))
            .collect();
        // Joining makes the camera begin at zero, so its delay is read before
        let delay = parts.first().map(|part| self.start_of(ffmpeg, part));
        // 2. The video, unless the app ended after it was joined
        let joined = segments.is_empty() || self.concat(ffmpeg, &segments, &[], &video);
        // The raw segments stay when joining failed
        if !joined || !exists(&video) {
            // Nothing is shown as recorded
            return Err("The recording segments could not be joined.".to_owned());
        }
        let camera = camera_path(&video);
        // The camera is worth less than the video: without it the recording still opens
        let filmed = (parts.is_empty() || self.concat(ffmpeg, &parts, &[], &camera)) && exists(&camera);
        // 3. The telemetry up to its last flush
        self.recover_telemetry(&video);
        // 4. From now on the session is an ordinary one
        let session = SessionManifest {
            webcam_file_name: filmed.then(|| file_name(&camera)).flatten(),
            time_offset_ms: delay.unwrap_or(session.time_offset_ms),
            state: SessionState::Done,
            ..session
        };
        self.fs
            .write_atomic(Path::new(manifest), session.to_json().as_bytes(), false)
            .map_err(|_| "The recording could not be saved.".to_owned())
    }

    /// Makes the final telemetry file of the part file, when that is all there is.
    fn recover_telemetry(&self, video: &str) {
        let path = telemetry_path(video);
        let part = format!("{path}.part");
        // A recording without a pointer, or one whose telemetry was finished
        let Ok(bytes) = self.fs.read(Path::new(&part)) else {
            return;
        };
        let text = to_json(&from_lines(&String::from_utf8_lossy(&bytes)));
        // The part is only removed once the final file is there
        if self
            .fs
            .write_atomic(Path::new(&path), text.as_bytes(), false)
            .is_ok()
        {
            let _ = self.fs.delete(Path::new(&part));
        }
    }

    /// The files of a Studio recording: the video with every sound, the camera, the telemetry and the manifest. When
    /// something fails, what was recorded stays on the disk.
    fn finish_studio(&self, prepared: &Prepared, segments: &[String], studio: &mut StudioRun) -> Outcome {
        {
            let mut s = self.lock();
            Self::go(&mut s, RecorderEvent::Stop);
        }
        let video = &prepared.final_path;
        let ffmpeg = prepared.ffmpeg.as_str();
        // 1. The system audio of each segment goes into the segment; a failure leaves the raw file beside the video
        for sound in &studio.sounds {
            self.mix(
                ffmpeg,
                &sound.segment,
                &sound.pcm,
                prepared.plan.options.aac_bitrate,
            );
        }
        // 2. The video, then the camera
        if !self.join(ffmpeg, segments, studio.ends_ms(), video) {
            studio.keep();
            return self.fail("The recording segments could not be joined.".to_owned());
        }
        let camera = studio
            .setup
            .camera
            .as_ref()
            .map(|_| camera_path(video))
            .filter(|camera| {
                let parts: Vec<String> = segments.iter().map(|segment| camera_path(segment)).collect();
                self.join(ffmpeg, &parts, &[], camera)
            });
        // 3. The telemetry; without it the video is still complete, and the part file stays
        if let Some(telemetry) = &studio.telemetry {
            let _ = telemetry.finish();
        }
        // 4. The manifest names the files
        let manifest = SessionManifest {
            webcam_file_name: camera.as_deref().and_then(file_name),
            time_offset_ms: camera
                .as_deref()
                .map_or(0, |camera| self.start_of(ffmpeg, camera)),
            state: SessionState::Done,
            ..studio.manifest(prepared.source_kind)
        };
        let path = SessionManifest::path_for(video);
        // Without the manifest the editor cannot find the parts, the parts themselves are safe
        if self
            .fs
            .write_atomic(Path::new(&path), manifest.to_json().as_bytes(), false)
            .is_err()
        {
            // The editor would have nothing to open
            return self.fail("The recording could not be saved.".to_owned());
        }
        let mut s = self.lock();
        Self::go(&mut s, RecorderEvent::Finished);
        Outcome::Done { path: video.clone() }
    }

    /// When the first picture of a file is shown, in milliseconds: the camera may have started after the screen.
    fn start_of(&self, ffmpeg: &str, path: &str) -> i64 {
        let request = SpawnRequest {
            program: ffmpeg.to_owned(),
            args: ["-hide_banner", "-nostdin", "-i", path]
                .map(str::to_owned)
                .to_vec(),
            ..SpawnRequest::default()
        };
        // Without an output FFmpeg only describes the input and ends with an error code
        let output = self.runner.spawn(request).and_then(|mut process| process.wait());
        output
            .ok()
            .and_then(|output| parse_input_start(&String::from_utf8_lossy(&output.stderr)))
            .map_or(0, |seconds| (seconds * 1000.0).round() as i64)
    }

    /// The second pass: encodes the intermediate into the final file, reporting the percentage as it goes.
    fn encode(
        &self,
        config: &RecorderConfig,
        prepared: &Prepared,
        recorded: Duration,
    ) -> Result<String, String> {
        let plan = &prepared.plan;
        let target = &prepared.target;
        {
            let mut s = self.lock();
            Self::go(&mut s, RecorderEvent::Encode);
            Self::tell(&s, Note::Encoding(0.0));
        }
        // The same name for the final file would overwrite the input: encode beside it and swap afterwards
        let same = prepared.final_path == *target;
        // let written = if same
        let written = if same {
            with_extension(target, &format!("encoded.{}", plan.final_extension))
        } else {
            prepared.final_path.clone()
        };
        let args = build_recording_args(&RecordingArgsInput {
            options: plan.options.clone(),
            platform: config.platform,
            is_recording: false,
            is_lossless: false,
            input_path: Some(target.clone()),
            output_path: written.clone(),
            fps: f64::from(plan.fps),
            capture_area: capture_rect(&plan.rect),
            draw_cursor: false,
            duration: None,
            sources: None,
            extras: None,
        })
        .ok_or_else(|| kept("Conversion failed.", target))?;
        // A fixed duration is the total; otherwise what was recorded
        let total_ms = if plan.duration_seconds > 0.0 {
            (plan.duration_seconds * 1000.0) as u64
        } else {
            recorded.as_millis() as u64
        };
        let request = SpawnRequest {
            program: prepared.ffmpeg.clone(),
            args,
            env: Vec::new(),
            cwd: None,
        };
        let mut on_progress = |percent: f64| {
            let s = self.lock();
            Self::tell(&s, Note::Encoding(percent));
        };
        let ran = run(
            self.runner.as_ref(),
            request,
            &CancelToken::default(),
            Some(total_ms),
            &mut on_progress,
        );
        // The encode must succeed and leave a file
        let ok =
            matches!(&ran, Ok(done) if done.code == Some(0)) && self.fs.stat(Path::new(&written)).is_ok();
        // A failed encode leaves nothing half-written
        if !ok {
            let _ = self.fs.delete(Path::new(&written));
            return Err(kept("Conversion failed.", target));
        }
        // The intermediate is no longer needed; a same-named result replaces it
        let _ = self.fs.delete(Path::new(target));
        // The swap of a same-named result
        if same
            && self
                .fs
                .rename(Path::new(&written), Path::new(&prepared.final_path))
                .is_err()
        {
            // The encoded file is complete, only its name is not the wanted one
            return Err(kept("Saving failed.", &written));
        }
        Ok(prepared.final_path.clone())
    }

    /// The after-capture window, an optional rename, then the file task.
    fn deliver(&self, config: &RecorderConfig, path: String) -> Outcome {
        let mut path = path;
        // The window may rename the file, or cancel to keep it without a task
        if config.after_capture_window {
            let current = PathBuf::from(&path);
            let name = current
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            // Cancel (no name) keeps the file where it is
            let Some(chosen) = self.host.review_after_capture(&name) else {
                // No file task for a cancelled window
                return Outcome::Done { path };
            };
            // A new name is used when nothing has it yet; a taken one keeps the old name
            // A different name means a rename
            if chosen != name {
                let target = current.with_file_name(&chosen);
                // Only a free name is taken
                if self.fs.stat(&target).is_err() && self.fs.rename(&current, &target).is_ok() {
                    path = target.to_string_lossy().into_owned();
                }
            }
        }
        self.host.run_file_job(&path);
        Outcome::Done { path }
    }

    /// Removes the files of a recording that does not go on.
    fn delete_all(&self, segments: &[String], current: &str) {
        // Every finished segment and the one that was being written; a missing file is fine
        for path in segments
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(current))
        {
            // The current path is empty when there is none
            if !path.is_empty() {
                let _ = self.fs.delete(Path::new(path));
            }
        }
    }

    /// Removes the files of a recording that is thrown away or never began.
    fn discard(&self, segments: &[String], current: &str, studio: &mut Option<StudioRun>) {
        // The Studio has more files than the segments
        if let Some(studio) = studio {
            studio.discard(segments, current);
            self.lock().telemetry = None;
        }
        self.delete_all(segments, current);
    }

    /// Ends a recording FFmpeg broke. What a Studio recording already has on the disk stays there for a recovery; a
    /// classic one is removed as in the original.
    fn give_up(
        &self,
        segments: &[String],
        current: &str,
        studio: &mut Option<StudioRun>,
        message: String,
    ) -> Outcome {
        match studio.as_mut().filter(|studio| studio.telemetry.is_some()) {
            Some(studio) => studio.keep(),
            None => self.discard(segments, current, studio),
        }
        self.fail(message)
    }

    fn fail(&self, message: String) -> Outcome {
        let mut s = self.lock();
        Self::go(&mut s, RecorderEvent::Fail);
        Outcome::Failed { message }
    }

    /// Ends a recording whose segments could not be made into one file. The segments stay (convention 11.4: only an abort deletes).
    fn finish_failed(&self, segments: &[String], message: &str) -> Outcome {
        // Without a segment nothing was recorded yet
        let message = segments
            .first()
            .map_or_else(|| message.to_owned(), |first| kept(message, first));
        self.fail(message)
    }

    /// Moves the region by an offset while waiting or paused, keeping it on the screens. `false` when it cannot move now.
    pub fn move_region(&self, dx: f64, dy: f64) -> bool {
        let mut s = self.lock();
        // Only the start delay and a pause let the region move
        if !matches!(s.state, RecorderState::Countdown | RecorderState::Paused) {
            return false;
        }
        // let Some(rect) = s.live_rect else
        let Some(rect) = s.live_rect else {
            // return false
            return false;
        };
        let screen = s.screen;
        // Clamp so the whole region stays on the screens (a region larger than the screens sticks to the origin)
        let x = (rect.x + dx)
            .min(screen.x + screen.width - rect.width)
            .max(screen.x);
        let y = (rect.y + dy)
            .min(screen.y + screen.height - rect.height)
            .max(screen.y);
        let moved = Rect::new(x, y, rect.width, rect.height);
        s.live_rect = Some(moved);
        s.last_region = Some(moved);
        true
    }

    /// Stops and keeps the recording (a stop before the first frame still finishes the file).
    pub fn stop(&self) {
        let mut s = self.lock();
        // Only a running or paused recording can stop
        if is_recording_active(s.state) {
            s.intent = Intent::Stop;
            s.stop.cancel();
            self.wake.notify_all();
        }
    }

    /// Pauses: the segment ends and the next one waits for [`Recorder::resume`].
    pub fn pause(&self) {
        let mut s = self.lock();
        // Only a recording one can pause; a pause before the first frame is ignored
        if s.state == RecorderState::Recording {
            s.intent = Intent::Pause;
            s.stop.cancel();
            // The time of the telemetry stops with the command
            if let Some(telemetry) = &s.telemetry {
                telemetry.pause();
            }
        }
    }

    /// Marks a zoom at the pointer; without a Studio recording nothing happens.
    pub fn mark_zoom(&self) {
        let telemetry = self.lock().telemetry.clone();
        // Only a Studio recording has a telemetry
        if let Some(telemetry) = telemetry {
            telemetry.mark_zoom();
        }
    }

    /// Resumes a paused recording with a new segment.
    pub fn resume(&self) {
        let mut s = self.lock();
        // Only a paused recording resumes
        if s.state == RecorderState::Paused {
            s.intent = Intent::Resume;
            self.wake.notify_all();
        }
    }

    /// Throws away what was recorded and records again from the start.
    pub fn restart(&self) {
        let mut s = self.lock();
        // Restart applies while recording or paused
        if matches!(
            s.state,
            RecorderState::Countdown | RecorderState::Recording | RecorderState::Paused
        ) {
            s.intent = Intent::Restart;
            s.cancel.cancel();
            self.wake.notify_all();
        }
    }

    /// Aborts after asking when the setting says so (`skip_confirm`: the bar already asked). `false` when nothing ran
    /// or the user said no.
    pub fn abort(&self, skip_confirm: bool) -> bool {
        let ask = {
            let s = self.lock();
            // Nothing to abort
            if !is_recording_active(s.state) {
                return false;
            }
            s.confirm_abort && !skip_confirm
        };
        // The question is asked without holding the lock: the answer may take a while
        if ask && !self.host.confirm_abort() {
            return false;
        }
        let mut s = self.lock();
        // It may have ended while the question was open
        if !is_recording_active(s.state) {
            return false;
        }
        s.intent = Intent::Abort;
        s.cancel.cancel();
        self.wake.notify_all();
        true
    }

    /// Starts when idle (the outcome comes back), stops when recording (nothing comes back).
    pub fn toggle(
        &self,
        method: StartMethod,
        output: RecordingOutput,
        config: &RecorderConfig,
    ) -> Option<Outcome> {
        // A running recording is stopped by the second press
        if is_recording_active(self.state()) {
            self.stop();
            return None;
        }
        Some(self.start(method, output, config))
    }

    /// The app wants to exit: `true` = nothing records, go ahead. While recording it asks; Yes aborts, and either way
    /// the app does not exit in this step.
    pub fn request_exit(&self) -> bool {
        // Nothing records: no question
        if !is_recording_active(self.state()) {
            return true;
        }
        // The question is the abort confirmation; Yes aborts without asking again
        if self.host.confirm_abort() {
            self.abort(true);
        }
        false
    }
}
