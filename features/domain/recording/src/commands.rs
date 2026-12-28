//! The recording commands (architect §7.1): one start command per `HotkeyType` recording job, plus stop, pause and
//! abort, and the job completion. A recording is one long job; its state lives in the [`Recorder`], the slice only
//! tells what the last run did. The finished file becomes a `FileCaptured` event, which the tasks feature turns into
//! `tasks.start_file` (never lost, convention §11.4); a run whose flags include the after-capture window starts
//! `tasks.start_file` with `review` itself, so the window opens from the file task.
//!
//! Original: `ScreenRecordManager` and the recording `HotkeyType` jobs. Ported from: `$TS packages/core/src/services/
//! recording-service.ts` (`start`, `toggle`, `stop`, `pause`, `abort`) and the hotkey routing of `app-service.ts`.

use crate::ffmpeg::state::{FfmpegDeps, FfmpegSettings};
use crate::recorder::{
    Listener, NotStarted, Note, Outcome, PickedSource, Recorder, RecorderConfig, RecorderHost, Sound,
    StartMethod,
};
use crate::settings::{RecordingSettings, setup_capture};
use crate::studio::StudioServices;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::events::Event;
use sx_contracts::events::capture::FileCaptured;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::task_list::TaskList;
use sx_geometry::{Physical, Rect};
use sx_kernel::inbox::{InboxItem, InboxSender};
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_recording_model::extras::{ExtrasSettings, LeftOut, build_recording_extras, left_out};
use sx_recording_model::plan::RecordingOutput;
use sx_recording_model::setup_bar::SetupCapture;
use sx_recording_model::state_machine::{RecorderState, is_recording_active};
use sx_studio_model::{SessionManifest, SourceName};

/// What the recorder asks the app, plus the two things the commands need to see of a run: the rectangle of the
/// settings' custom region and the file the recorder handed to the file task.
pub struct Relay {
    app: Arc<dyn RecorderHost>,
    custom: Mutex<Option<Rect<Physical>>>,
    delivered: Mutex<Option<String>>,
    /// The run asked for the after-capture window (`ShowAfterCaptureWindow`): the file task opens it (R-09).
    review: Mutex<bool>,
    /// The effective task settings of the run that is recording, for the file task it ends in (ADR 0023).
    run_settings: Mutex<Option<Value>>,
    /// What the next Studio recording records; it stays for the recordings after it.
    source: Mutex<Option<PickedSource>>,
}

impl Relay {
    /// A relay over the app's host.
    pub fn new(app: Arc<dyn RecorderHost>) -> Self {
        Self {
            app,
            custom: Mutex::default(),
            delivered: Mutex::default(),
            review: Mutex::default(),
            run_settings: Mutex::default(),
            source: Mutex::default(),
        }
    }

    /// Asks the user for the source of the Studio recordings; a cancelled pick keeps the one before.
    fn choose_source(&self) -> Option<PickedSource> {
        let picked = self.app.pick_source()?;
        *self.source.lock().unwrap_or_else(PoisonError::into_inner) = Some(picked.clone());
        Some(picked)
    }

    /// The source picked last.
    fn source(&self) -> Option<PickedSource> {
        self.source.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Keeps the settings of the run that starts now; a run that brought none (null or an empty object) keeps none.
    fn set_run_settings(&self, settings: &Value) {
        // An absent or empty object means the run follows the settings document
        let brought = !(settings.is_null() || settings.as_object().is_some_and(serde_json::Map::is_empty));
        *self.run_settings.lock().unwrap_or_else(PoisonError::into_inner) = brought.then(|| settings.clone());
    }

    /// Takes the settings of the run that ended; the next run starts without them.
    fn take_run_settings(&self) -> Option<Value> {
        self.run_settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Sets the custom region of the run that starts now.
    fn set_custom(&self, rect: Option<Rect<Physical>>) {
        *self.custom.lock().unwrap_or_else(PoisonError::into_inner) = rect;
    }

    /// Takes the file the recorder delivered.
    fn take_delivered(&self) -> Option<String> {
        self.delivered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Takes whether the finished run asked for the after-capture window; the next run starts without the request.
    fn take_review(&self) -> bool {
        std::mem::take(&mut *self.review.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl RecorderHost for Relay {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        self.app.pick_region()
    }
    fn pick_source(&self) -> Option<PickedSource> {
        // A source picked before is recorded where it is now; without one, or when it is gone, the user picks
        self.source()
            .and_then(|picked| self.app.current_source(&picked))
            .or_else(|| self.choose_source())
    }
    fn active_window_rect(&self, client_area: bool) -> Option<Rect<Physical>> {
        self.app.active_window_rect(client_area)
    }
    fn custom_region(&self) -> Option<Rect<Physical>> {
        // The task settings own the custom region; the app's own one is the fallback
        let own = *self.custom.lock().unwrap_or_else(PoisonError::into_inner);
        own.or_else(|| self.app.custom_region())
    }
    fn virtual_screen(&self) -> Rect<Physical> {
        self.app.virtual_screen()
    }
    fn confirm_abort(&self) -> bool {
        self.app.confirm_abort()
    }
    fn review_after_capture(&self, file_name: &str) -> Option<String> {
        // The recorder only asks when the run's flags include the window; the file task shows it (flow 11 section 6)
        *self.review.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.app.review_after_capture(file_name)
    }
    fn run_file_job(&self, path: &str) {
        // The completion command starts the task; remembering the file is all that happens here
        *self.delivered.lock().unwrap_or_else(PoisonError::into_inner) = Some(path.to_owned());
        self.app.run_file_job(path);
    }
    fn displays(&self) -> Vec<sx_recording_model::mac_screen::RecordingDisplay> {
        self.app.displays()
    }
    fn screens(&self) -> Vec<sx_recording_model::devices::CatalogDevice> {
        self.app.screens()
    }
}

/// The host of an app that has none (the CLI, tests of other features): nothing can be picked, nothing is asked.
pub struct HeadlessHost;

impl RecorderHost for HeadlessHost {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        None
    }
    fn active_window_rect(&self, _client_area: bool) -> Option<Rect<Physical>> {
        None
    }
    fn custom_region(&self) -> Option<Rect<Physical>> {
        None
    }
    fn virtual_screen(&self) -> Rect<Physical> {
        Rect::new(0.0, 0.0, 1920.0, 1080.0)
    }
    fn confirm_abort(&self) -> bool {
        true
    }
    fn review_after_capture(&self, file_name: &str) -> Option<String> {
        Some(file_name.to_owned())
    }
    fn run_file_job(&self, _path: &str) {}
}

/// Everything a recording command reaches. Built by the feature; never written.
pub struct RecordingDeps {
    /// The platform pieces of the FFmpeg flow (locator, files, folders).
    pub ffmpeg: Arc<FfmpegDeps>,
    /// The one recorder of the app.
    pub recorder: Arc<Recorder>,
    /// The host the recorder talks to.
    pub relay: Arc<Relay>,
    /// Outcomes of finished runs waiting for their completion command.
    pending: Mutex<HashMap<u64, (Outcome, RecordingOutput)>>,
    next_run: AtomicU64,
    next_task: AtomicU64,
    /// The start the setup bar waits to continue (method, output, task settings).
    setup_pending: Mutex<Option<(StartMethod, RecordingOutput, Value)>>,
    /// What the recorder last told its listener; `recording.refresh` copies it into the state.
    live: Arc<Mutex<Live>>,
    /// Where the device listing comes from when it is not FFmpeg's own (a test, a host with a native listing).
    listing: Mutex<Option<Arc<dyn crate::devices::DeviceListingSource>>>,
    /// What the listing job found, until `recording.devices_done` puts it into the state.
    listed: Mutex<Option<Listed>>,
    /// The services of a Studio recording; `None` in an app without the Studio.
    studio: Option<StudioServices>,
}

/// The answer of a listing job.
struct Listed {
    devices: sx_recording_model::devices::DeviceCatalog,
    encoders: Option<std::collections::HashSet<String>>,
}

/// The newest state, countdown second and second-pass percentage the recorder reported.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Live {
    phase: RecorderState,
    countdown: Option<u32>,
    encoding: Option<f64>,
}

/// The name of a recorder state, as the state view shows it.
fn phase_name(state: RecorderState) -> &'static str {
    // One name per state
    match state {
        RecorderState::Idle => "idle",
        RecorderState::BeforeStart => "before-start",
        RecorderState::Countdown => "countdown",
        RecorderState::Recording => "recording",
        RecorderState::Paused => "paused",
        RecorderState::Stopping => "stopping",
        RecorderState::Encoding => "encoding",
        RecorderState::Done => "done",
        RecorderState::Aborted => "aborted",
        RecorderState::Failed => "failed",
    }
}

impl RecordingDeps {
    /// Deps over the FFmpeg deps and the app's host.
    pub fn new(ffmpeg: Arc<FfmpegDeps>, host: Arc<dyn RecorderHost>) -> Self {
        let relay = Arc::new(Relay::new(host));
        let recorder = Recorder::new(
            Arc::clone(&ffmpeg.process),
            Arc::clone(&ffmpeg.fs),
            Arc::clone(&relay) as Arc<dyn RecorderHost>,
        );
        let live = Arc::new(Mutex::new(Live {
            phase: RecorderState::Idle,
            countdown: None,
            encoding: None,
        }));
        let sink = Arc::clone(&live);
        // The recorder reports from its own thread; the newest report waits here for the next refresh
        recorder.subscribe(Arc::new(move |note| {
            let mut live = sink.lock().unwrap_or_else(PoisonError::into_inner);
            // Each note updates its own field; a new state clears the countdown and the percentage of the last one
            match note {
                Note::State(state) => {
                    live.phase = state;
                    live.countdown = None;
                    live.encoding = None;
                }
                Note::Countdown(left) => live.countdown = Some(left),
                Note::Encoding(percent) => live.encoding = Some(percent),
                // [`left_out_sink`] posts it
                Note::LeftOut(_) => {}
            }
        }));
        Self {
            ffmpeg,
            recorder,
            relay,
            pending: Mutex::default(),
            next_run: AtomicU64::new(1),
            next_task: AtomicU64::new(1),
            setup_pending: Mutex::default(),
            live,
            listing: Mutex::new(None),
            listed: Mutex::new(None),
            studio: None,
        }
    }

    /// Adds what a Studio recording needs besides the recorder.
    #[must_use]
    pub fn with_studio(mut self, services: StudioServices) -> Self {
        self.studio = Some(services);
        self
    }

    /// Asks the injected source, or FFmpeg, which devices there are; `None` when nobody can tell.
    fn catalog(&self, ffmpeg: Option<&str>) -> Option<sx_recording_model::devices::DeviceCatalog> {
        // The listing a host injected, or FFmpeg's own (Linux asks the OS and needs no FFmpeg)
        let injected = self
            .listing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        // Linux lists its devices without FFmpeg
        let program = match ffmpeg {
            Some(program) => Some(program),
            None => (self.ffmpeg.os == sx_contracts::os::Os::Linux).then_some("ffmpeg"),
        };
        // An injected source wins; without any source there is no list
        let source: Arc<dyn crate::devices::DeviceListingSource> = match (injected, program) {
            (Some(source), _) => source,
            (None, Some(program)) => Arc::new(crate::devices::ProcessListingSource::new(
                self.ffmpeg.os,
                Arc::clone(&self.ffmpeg.process),
                Arc::clone(&self.ffmpeg.fs),
                program,
            )),
            // Nobody to ask
            (None, None) => return None,
        };
        let listings = source.listings().ok()?;
        Some(sx_recording_model::devices::build_device_catalog(
            self.ffmpeg.os,
            &listings,
        ))
    }

    /// The sound a recording that is not of the Studio gets: what the settings ask for, as far as there are devices.
    fn sound(&self, output: RecordingOutput, wanted: &SetupCapture, ffmpeg: Option<&str>) -> Sound {
        // An animated picture has no sound, and without a wanted sound no device is asked for
        if output != RecordingOutput::Video || !(wanted.system_audio || wanted.microphone) {
            return Sound::default();
        }
        let devices = self.catalog(ffmpeg);
        let wanted = ExtrasSettings {
            camera: false,
            ..ExtrasSettings::from(wanted)
        };
        let missing = left_out(&wanted, devices.as_ref());
        // Only the chosen device is recorded: another microphone could be in another room
        let found = ExtrasSettings {
            system_audio: wanted.system_audio && !missing.system_audio,
            microphone: wanted.microphone && !missing.microphone,
            ..wanted
        };
        Sound {
            recorded: LeftOut {
                system_audio: found.system_audio,
                microphone: found.microphone,
                ..LeftOut::default()
            },
            inputs: build_recording_extras(&found, devices.as_ref(), self.ffmpeg.os, false)
                .map(|extras| extras.audio)
                .unwrap_or_default(),
            left_out: missing,
        }
    }

    /// Runs one recording to its end on the calling thread.
    fn record(
        &self,
        method: StartMethod,
        output: RecordingOutput,
        config: &RecorderConfig,
        (settings, hides_pill): (&Value, bool),
    ) -> Outcome {
        let wanted = setup_capture(settings);
        // Only the Studio has more to record than the screen and its sound
        let Some(studio) = self.studio.as_ref().filter(|_| output == RecordingOutput::Studio) else {
            let config = RecorderConfig {
                sound: self.sound(output, &wanted, config.ffmpeg.as_deref()),
                ..config.clone()
            };
            // The classic recorder writes one finished file
            return self.recorder.start(method, output, &config);
        };
        // The devices are only asked for when one is wanted
        let devices = (wanted.system_audio || wanted.microphone || wanted.camera)
            .then(|| self.catalog(config.ffmpeg.as_deref()))
            .flatten();
        let setup = studio.setup(&wanted, devices.as_ref(), self.ffmpeg.os, hides_pill);
        self.recorder.start_studio(method, config, setup)
    }

    /// Lists devices from `source` instead of asking FFmpeg.
    pub fn set_listing_source(&self, source: Arc<dyn crate::devices::DeviceListingSource>) {
        *self.listing.lock().unwrap_or_else(PoisonError::into_inner) = Some(source);
    }

    /// The first free `ScreenRecording-N` path in the recordings folder (the extension is the plan's).
    fn output_path(&self) -> PathBuf {
        let folder = self.ffmpeg.paths.documents().join("ShareX").join("Screenshots");
        // The folder may not exist yet; a failure shows later as FFmpeg's own error
        let _ = self.ffmpeg.fs.create_dir_all(&folder);
        // The first number whose every possible extension is free, a kept segment of a failed recording included
        (1..)
            .map(|n| folder.join(format!("ScreenRecording-{n}")))
            .find(|base| {
                [
                    "mp4", "mkv", "webm", "gif", "mov", "m4a", "mp3", "ogg", "wav", "flac",
                ]
                .iter()
                .all(|ext| {
                    [ext.to_string(), format!("part0.{ext}")]
                        .iter()
                        .all(|end| self.ffmpeg.fs.stat(&base.with_extension(end)).is_err())
                })
            })
            .unwrap_or_else(|| folder.join("ScreenRecording"))
    }

    /// The FFmpeg of the task settings, else the one the FFmpeg options window chose; `None` when it does not work.
    fn find_ffmpeg(&self, settings: &RecordingSettings, fallback: &FfmpegSettings) -> Option<String> {
        let own = settings.options.override_cli_path;
        // The user's own FFmpeg goes first
        let chosen = if own {
            &settings.options.cli_path
        } else {
            &fallback.cli_path
        };
        // Only a working FFmpeg is passed on; the recorder reports the rest as "no FFmpeg"
        match self.ffmpeg.locator().check(own || fallback.override_path, chosen) {
            crate::ffmpeg::locate::FfmpegStatus::Ready { path, .. } => Some(path),
            crate::ffmpeg::locate::FfmpegStatus::Missing
            | crate::ffmpeg::locate::FfmpegStatus::Unusable { .. } => None,
        }
    }

    /// The encoders `ffmpeg -encoders` lists; `None` when it cannot be asked.
    fn encoders(&self, ffmpeg: &str) -> Option<std::collections::HashSet<String>> {
        let request = sx_platform::process::SpawnRequest {
            program: ffmpeg.to_owned(),
            args: vec!["-hide_banner".to_owned(), "-encoders".to_owned()],
            env: Vec::new(),
            cwd: None,
        };
        let output = self.ffmpeg.process.spawn(request).ok()?.wait().ok()?;
        // The list is on standard output; a failed run has none
        (output.code == Some(0)).then(|| {
            sx_ffmpeg::parse::parse_encoders(&String::from_utf8_lossy(&output.stdout))
                .into_iter()
                .collect()
        })
    }

    /// The recorder config of one run.
    fn config(&self, ctx_settings: &RecordingSettings, ffmpeg: Option<String>) -> RecorderConfig {
        RecorderConfig {
            ffmpeg,
            options: ctx_settings.options.clone(),
            capture: ctx_settings.capture.clone(),
            platform: self.ffmpeg.os,
            output_path: self.output_path().to_string_lossy().into_owned(),
            confirm_abort: ctx_settings.confirm_abort,
            sound: Sound::default(),
            encoders: None,
            after_capture_window: ctx_settings.after_capture_window,
            client_area: ctx_settings.client_area,
        }
    }
}

/// Holds [`RecordingDeps`] in a slice so a command can reach them. Never written.
#[derive(Clone)]
pub struct RecordingEnv(pub Arc<RecordingDeps>);

impl Serialize for RecordingEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing in the handles is worth showing
        serializer.serialize_unit()
    }
}

/// What the last run did; no path and no user content (convention §13).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingState {
    /// A recording job is running.
    pub running: bool,
    /// The run under way asked for the mouse highlighter (`ScreenRecordMouseHighlighter`); the app holds the highlighter on
    /// while this is set and the recorder is past its start.
    pub highlighter: bool,
    /// Runs that delivered a file.
    pub finished: u32,
    /// Runs the user aborted.
    pub aborted: u32,
    /// Runs that failed.
    pub failed: u32,
    /// Runs that did not start (cancelled region, no FFmpeg, busy).
    pub not_started: u32,
    /// The reason of the last run that did not start: `busy`, `ffmpeg`, `cancelled` or `problem`.
    pub last_not_started: Option<&'static str>,
    /// The recorder's state: `idle`, `before-start`, `countdown`, `recording`, `paused`, `stopping`, `encoding`, ...
    pub phase: &'static str,
    /// Seconds left of the start delay.
    pub countdown: Option<u32>,
    /// How far the second pass of a GIF or two-pass recording is (0..=100).
    pub encoding_percent: Option<u8>,
    /// How often the setup bar was asked for; the window opens when it grows.
    pub setup_opens: u32,
    /// How often the FFmpeg options window was asked for.
    pub options_opens: u32,
    /// The task settings the waiting setup bar edits (the window reads its draft from them).
    #[serde(skip)]
    pub setup_settings: Value,
    /// The text to show for the last failure or refusal (FFmpeg's own words, so it may name a path: not inspectable).
    #[serde(skip)]
    pub notice: Option<String>,
    /// The devices the OS lists, once `recording.devices` has run; every window that offers devices reads this one catalog.
    /// Device names are the user's own, so inspect skips them.
    #[serde(skip)]
    pub devices: Option<sx_recording_model::devices::DeviceCatalog>,
    /// The encoders the FFmpeg in use lists (`ffmpeg -encoders`); `None` before the first listing or without FFmpeg.
    #[serde(skip)]
    pub encoders: Option<std::collections::HashSet<String>>,
    /// A listing is under way.
    pub listing: bool,
    /// How many listings finished (the windows reload their lists when it grows).
    pub device_lists: u32,
    /// The run under way records for the Studio, whose own pill replaces the recorder bar.
    pub studio: bool,
    /// The user is picking the source of the Studio recordings.
    pub picking_source: bool,
    /// The source of the next Studio recording. A window title is the user's own, so inspect skips it.
    #[serde(skip)]
    pub studio_source: Option<SourceName>,
}

/// The state, countdown or second-pass percentage of the recording changed; the recorder bar redraws from it.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordingProgress {
    /// The recorder's state name.
    pub phase: &'static str,
    /// Seconds left of the start delay.
    pub countdown: Option<u32>,
    /// Second-pass percentage.
    pub encoding_percent: Option<u8>,
}

impl Event for RecordingProgress {}

/// Copies the recorder's newest report into the state and tells the listeners when it changed.
pub struct Refresh;

impl Command for Refresh {
    const ID: &'static str = "recording.refresh";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.refresh")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        let live = *deps.live.lock().unwrap_or_else(PoisonError::into_inner);
        let percent = live.encoding.map(|p| p.clamp(0.0, 100.0).round() as u8);
        let phase = phase_name(live.phase);
        // Only a change is written and announced
        let changed = ctx.write::<RecordingState, _>(|s| {
            let same = s.phase == phase && s.countdown == live.countdown && s.encoding_percent == percent;
            s.phase = phase;
            s.countdown = live.countdown;
            s.encoding_percent = percent;
            !same
        })?;
        // The bar redraws from the event
        if changed {
            ctx.emit(RecordingProgress {
                phase,
                countdown: live.countdown,
                encoding_percent: percent,
            });
        }
        Ok(())
    }
}

/// The recorder's listener that posts `recording.left_out`: the recorder runs on a thread of its own.
pub fn left_out_sink(sender: InboxSender) -> Listener {
    Arc::new(move |note| {
        // Every other note is for the windows
        if let Note::LeftOut(missing) = note {
            sender.post(InboxItem {
                request: CommandRequest {
                    id: LeftOutTip::ID.into(),
                    params: json!({
                        "systemAudio": missing.system_audio,
                        "microphone": missing.microphone,
                        "camera": missing.camera,
                        "pillShows": missing.pill_shows,
                    }),
                },
                origin: Origin::Job,
                stamp: None,
            });
        }
    })
}

/// Parameters of `recording.left_out`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftOutParams {
    /// The sound of the computer is missing.
    system_audio: bool,
    /// The microphone is missing.
    microphone: bool,
    /// The camera is missing.
    camera: bool,
    /// The pill is in the video.
    pill_shows: bool,
}

/// Tells the user what a recording goes on without. One toast with a line per source, because a second toast would
/// replace the first.
pub struct LeftOutTip;

impl Command for LeftOutTip {
    const ID: &'static str = "recording.left_out";
    type Params = LeftOutParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.recording.left_out")
        }
    }

    fn run(ctx: &mut Ctx, p: LeftOutParams) -> Result<(), CommandError> {
        let lines = [
            (
                p.system_audio,
                "Computer audio is not available. Recording without it.",
            ),
            (
                p.microphone,
                "The microphone is not available. Recording without it.",
            ),
            (p.camera, "The camera is not available. Recording without it."),
            (
                p.pill_shows,
                "The recording bar cannot be hidden here. Keep it outside the recorded area.",
            ),
        ];
        let text: Vec<&str> = lines
            .into_iter()
            .filter_map(|(missing, line)| missing.then_some(line))
            .collect();
        ctx.enqueue(CommandRequest {
            id: "notifications.show_tip".into(),
            params: json!({ "text": text.join("\n") }),
        });
        Ok(())
    }
}

/// Parameters of `recording.recover`.
#[derive(Deserialize, Serialize)]
pub struct RecoverParams {
    /// The session file of the recording.
    pub path: String,
}

/// Finishes the files of a Studio recording the app could not finish, and opens it.
pub struct Recover;

impl Command for Recover {
    const ID: &'static str = "recording.recover";
    type Params = RecoverParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.recover")
    }

    fn run(ctx: &mut Ctx, p: RecoverParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        let config = ctx.read::<AppConfigView>().ok().cloned().unwrap_or_default();
        let settings = RecordingSettings::from_json(&json!({
            "CaptureSettings": { "FFmpegOptions": config.ffmpeg_options }
        }));
        let fallback = ctx.read::<FfmpegSettings>().cloned().unwrap_or_default();
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "recording.recover",
            run: Box::new(move |_env| {
                // Without FFmpeg the files stay as they are, and the next start offers them again
                let result = deps
                    .find_ffmpeg(&settings, &fallback)
                    .ok_or_else(|| "FFmpeg was not found.".to_owned())
                    .and_then(|ffmpeg| deps.recorder.recover(&ffmpeg, &p.path));
                CommandRequest {
                    id: "recording.recovered".into(),
                    params: json!({ "path": p.path, "error": result.err() }),
                }
            }),
            failure: CommandRequest {
                id: "recording.recovered".into(),
                params: json!({ "path": "", "error": "The recording could not be recovered." }),
            },
        });
        Ok(())
    }
}

/// Parameters of `recording.recovered`.
#[derive(Deserialize, Serialize)]
pub struct RecoveredParams {
    /// The session file.
    path: String,
    /// Why it failed.
    error: Option<String>,
}

/// Opens the recovered recording, or says why there is none.
pub struct Recovered;

impl Command for Recovered {
    const ID: &'static str = "recording.recovered";
    type Params = RecoveredParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.recording.recovered")
        }
    }

    fn run(ctx: &mut Ctx, p: RecoveredParams) -> Result<(), CommandError> {
        // A failure keeps every file
        let request = match p.error {
            None => CommandRequest {
                id: "studio.open".into(),
                params: json!({ "path": p.path }),
            },
            Some(error) => CommandRequest {
                id: "notifications.show_tip".into(),
                params: json!({ "text": format!("{error} The files of the recording were kept.") }),
            },
        };
        ctx.enqueue(request);
        Ok(())
    }
}

/// Origins of a completion command: only the job that ends.
const JOB_ONLY: &[Origin] = &[Origin::Job];

/// Parameters of every start command.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartParams {
    /// The effective task settings; a job request names them `taskSettings`.
    #[serde(default, alias = "taskSettings")]
    pub settings: Value,
}

/// No parameters.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// The answer of a start command.
#[derive(Serialize)]
pub struct Started {
    /// Key of the run; `None` when a toggle only stopped the running recording.
    pub run: Option<u64>,
}

/// Starts (or, for a toggle while recording, stops) one recording.
fn start(
    ctx: &mut Ctx,
    method: StartMethod,
    output: RecordingOutput,
    toggle: bool,
    p: StartParams,
) -> Result<Started, CommandError> {
    start_inner(ctx, method, output, toggle, p, false)
}

/// Whether the task settings ask for the setup bar before the recording (`ScreenRecordShowBar` set explicitly).
fn wants_setup_bar(settings: &Value) -> bool {
    settings
        .pointer("/CaptureSettings/ScreenRecordShowBar")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// [`start`], where `skip_setup` is set once the setup bar has been answered.
fn start_inner(
    ctx: &mut Ctx,
    method: StartMethod,
    output: RecordingOutput,
    toggle: bool,
    p: StartParams,
    skip_setup: bool,
) -> Result<Started, CommandError> {
    let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
    // The second press of a toggle hotkey stops the running recording
    if toggle && is_recording_active(deps.recorder.state()) {
        deps.recorder.stop();
        return Ok(Started { run: None });
    }
    // The setup bar comes first when the settings ask for it; Record continues the start. The Studio has its own (U-05)
    if !skip_setup
        && output != RecordingOutput::Studio
        && wants_setup_bar(&p.settings)
        && !is_recording_active(deps.recorder.state())
    {
        let shown = p.settings.clone();
        *deps.setup_pending.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((method, output, p.settings));
        ctx.write::<RecordingState, _>(|s| {
            s.setup_settings = shown;
            s.setup_opens = s.setup_opens.saturating_add(1);
        })?;
        // The recording starts when the bar answers Record
        return Ok(Started { run: None });
    }
    let settings = RecordingSettings::from_json(&p.settings);
    // The run's own settings go with its file
    let run_settings = p.settings.clone();
    let fallback = ctx.read::<FfmpegSettings>().cloned().unwrap_or_default();
    let run = deps.next_run.fetch_add(1, Ordering::Relaxed);
    // On unless the settings say otherwise
    let hides_pill = ctx
        .read::<AppConfigView>()
        .ok()
        .and_then(|config| config.menu_settings.get("StudioHideHud")?.as_bool())
        .unwrap_or(true);
    // The run says whether it wants the mouse highlighter, for as long as it lasts
    let wants_highlighter = settings.mouse_highlighter;
    ctx.write::<RecordingState, _>(|s| {
        s.running = true;
        s.highlighter = wants_highlighter;
        s.studio = output == RecordingOutput::Studio;
    })?;
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "recording.run",
        run: Box::new(move |_env| {
            // Found here, where the probe may take a moment
            let path = deps.find_ffmpeg(&settings, &fallback);
            deps.relay.set_custom(settings.custom_region);
            deps.relay.set_run_settings(&run_settings);
            let mut config = deps.config(&settings, path);
            // The hardware encoders this FFmpeg lists are only needed when the settings ask for one
            if settings.capture.require_hardware_encoder {
                config.encoders = config.ffmpeg.as_deref().and_then(|ffmpeg| deps.encoders(ffmpeg));
            }
            // Blocks until the recording ends
            let outcome = deps.record(method, output, &config, (&run_settings, hides_pill));
            deps.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(run, (outcome, output));
            CommandRequest {
                id: "recording.done".into(),
                params: json!({ "run": run }),
            }
        }),
        failure: CommandRequest {
            id: "recording.done".into(),
            params: json!({ "run": 0 }),
        },
    });
    Ok(Started { run: Some(run) })
}

/// Declares the start command of one recording job.
macro_rules! start_command {
    ($name:ident, $id:literal, $label:literal, $method:expr, $output:expr, $toggle:expr) => {
        #[doc = concat!("Records `", $id, "`.")]
        pub struct $name;

        impl Command for $name {
            const ID: &'static str = $id;
            type Params = StartParams;
            type Output = Started;

            fn metadata() -> CommandMeta {
                CommandMeta::new($label)
            }

            fn run(ctx: &mut Ctx, p: StartParams) -> Result<Started, CommandError> {
                start(ctx, $method, $output, $toggle, p)
            }
        }
    };
}

start_command!(
    Screen,
    "recording.screen",
    "cmd.recording.screen",
    StartMethod::Region,
    RecordingOutput::Video,
    false
);
start_command!(
    ScreenActiveWindow,
    "recording.screen_active_window",
    "cmd.recording.screen_active_window",
    StartMethod::ActiveWindow,
    RecordingOutput::Video,
    false
);
start_command!(
    ScreenCustomRegion,
    "recording.screen_custom_region",
    "cmd.recording.screen_custom_region",
    StartMethod::CustomRegion,
    RecordingOutput::Video,
    false
);
start_command!(
    ScreenStart,
    "recording.screen_start",
    "cmd.recording.screen_start",
    StartMethod::LastRegion,
    RecordingOutput::Video,
    true
);
start_command!(
    Gif,
    "recording.gif",
    "cmd.recording.gif",
    StartMethod::Region,
    RecordingOutput::Gif,
    false
);
start_command!(
    GifActiveWindow,
    "recording.gif_active_window",
    "cmd.recording.gif_active_window",
    StartMethod::ActiveWindow,
    RecordingOutput::Gif,
    false
);
start_command!(
    GifCustomRegion,
    "recording.gif_custom_region",
    "cmd.recording.gif_custom_region",
    StartMethod::CustomRegion,
    RecordingOutput::Gif,
    false
);
start_command!(
    GifStart,
    "recording.gif_start",
    "cmd.recording.gif_start",
    StartMethod::LastRegion,
    RecordingOutput::Gif,
    true
);

start_command!(
    StudioRecord,
    "recording.studio_record",
    "cmd.recording.studio_record",
    StartMethod::Region,
    RecordingOutput::Studio,
    false
);

/// The Studio job: opens the pill of the Studio, or stops the running recording (X19, plan v8 U-05).
pub struct Studio;

impl Command for Studio {
    const ID: &'static str = "recording.studio";
    type Params = StartParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.studio")
    }

    fn run(ctx: &mut Ctx, p: StartParams) -> Result<(), CommandError> {
        let recorder = Arc::clone(&ctx.read::<RecordingEnv>()?.0.recorder);
        // The second press stops the running recording
        if is_recording_active(recorder.state()) {
            recorder.stop();
            return Ok(());
        }
        ctx.enqueue(CommandRequest {
            id: "studio.hud_open".into(),
            params: json!({ "settings": p.settings }),
        });
        Ok(())
    }
}

/// Asks for the source of the Studio recordings.
pub struct StudioPick;

impl Command for StudioPick {
    const ID: &'static str = "recording.studio_pick";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.studio_pick")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        // One pick at a time, and none while something records
        if ctx.read::<RecordingState>()?.picking_source || is_recording_active(deps.recorder.state()) {
            return Ok(());
        }
        ctx.write::<RecordingState, _>(|s| s.picking_source = true)?;
        let done = || CommandRequest {
            id: StudioPicked::ID.into(),
            params: json!({}),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "recording.studio_pick",
            // Blocks until the user picked or cancelled
            run: Box::new(move |_env| {
                deps.relay.choose_source();
                done()
            }),
            failure: done(),
        });
        Ok(())
    }
}

/// The pick ended: the state shows the source.
pub struct StudioPicked;

impl Command for StudioPicked {
    const ID: &'static str = "recording.studio_picked";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.recording.studio_picked")
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let source = ctx.read::<RecordingEnv>()?.0.relay.source();
        ctx.write::<RecordingState, _>(|s| {
            s.picking_source = false;
            s.studio_source = source.map(|picked| picked.name);
        })
    }
}

/// Throws away what was recorded and records the same source again.
pub struct Restart;

impl Command for Restart {
    const ID: &'static str = "recording.restart";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.restart")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.read::<RecordingEnv>()?.0.recorder.restart();
        Ok(())
    }
}

/// Stops the running recording and keeps the file.
pub struct Stop;

/// The refusal of a command that needs a running recording.
fn not_recording() -> CommandError {
    CommandError::Disabled(sx_contracts::message::Message {
        key: "recorder.not_recording".to_owned(),
        args: Vec::new(),
    })
}

impl Command for Stop {
    const ID: &'static str = "recording.stop";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.stop")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let recorder = Arc::clone(&ctx.read::<RecordingEnv>()?.0.recorder);
        // Nothing to stop: the hotkey says so
        if recorder.state() == RecorderState::Idle {
            return Err(not_recording());
        }
        recorder.stop();
        Ok(())
    }
}

/// Pauses a recording, or resumes a paused one (the original hotkey is a toggle).
pub struct Pause;

impl Command for Pause {
    const ID: &'static str = "recording.pause";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.pause")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let recorder = Arc::clone(&ctx.read::<RecordingEnv>()?.0.recorder);
        // Nothing to pause: the hotkey says so
        if recorder.state() == RecorderState::Idle {
            return Err(not_recording());
        }
        // One hotkey does both: a paused recording resumes, a recording one pauses
        if recorder.state() == RecorderState::Paused {
            recorder.resume();
        } else {
            recorder.pause();
        }
        Ok(())
    }
}

/// Marks a zoom at the pointer in the running Studio recording (X19, plan v8 U-03).
pub struct MarkZoom;

impl Command for MarkZoom {
    const ID: &'static str = crate::telemetry::MARK_ZOOM_ID;
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Hotkey],
            ..CommandMeta::new("cmd.recording.mark_zoom")
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.read::<RecordingEnv>()?.0.recorder.mark_zoom();
        Ok(())
    }
}

/// Aborts the running recording and deletes every file; asks first when the setting says so.
pub struct Abort;

impl Command for Abort {
    const ID: &'static str = "recording.abort";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.abort")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let recorder = Arc::clone(&ctx.read::<RecordingEnv>()?.0.recorder);
        // The question may stay open for a while, so it is asked on a job and not on the kernel's thread
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "recording.abort",
            run: Box::new(move |_env| {
                recorder.abort(false);
                // Run 0 never exists: the completion only closes the job
                CommandRequest {
                    id: "recording.done".into(),
                    params: json!({ "run": 0 }),
                }
            }),
            failure: CommandRequest {
                id: "recording.done".into(),
                params: json!({ "run": 0 }),
            },
        });
        Ok(())
    }
}

/// Parameters of the completion command.
#[derive(Deserialize, Serialize)]
pub struct DoneParams {
    /// Key of the run.
    pub run: u64,
}

/// The answer of `recording.done`.
#[derive(Serialize)]
pub struct Done {
    /// The task the file became; `None` when nothing was delivered.
    pub task: Option<u64>,
}

/// The reason text of a run that did not start.
fn reason(why: &NotStarted) -> &'static str {
    match why {
        NotStarted::Busy => "busy",
        NotStarted::Ffmpeg => "ffmpeg",
        NotStarted::Cancelled => "cancelled",
        NotStarted::Problem(_) => "problem",
    }
}

/// Opens the setup bar's window.
pub struct OpenSetup;

impl Command for OpenSetup {
    const ID: &'static str = "recording.open_setup";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.open_setup")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<RecordingState, _>(|s| s.setup_opens = s.setup_opens.saturating_add(1))
    }
}

/// Opens the FFmpeg options window.
pub struct OpenOptions;

impl Command for OpenOptions {
    const ID: &'static str = "recording.open_options";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.open_options")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<RecordingState, _>(|s| s.options_opens = s.options_opens.saturating_add(1))
    }
}

/// The setup bar's Record: the waiting start continues.
pub struct SetupRecord;

impl Command for SetupRecord {
    const ID: &'static str = "recording.setup_record";
    type Params = NoParams;
    type Output = Started;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.setup_record")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Started, CommandError> {
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        let pending = deps
            .setup_pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        // Nothing waits (the bar was opened by hand): the default region recording starts
        let (method, output, settings) =
            pending.unwrap_or((StartMethod::Region, RecordingOutput::Video, Value::Null));
        start_inner(ctx, method, output, false, StartParams { settings }, true)
    }
}

/// The setup bar's Cancel (or Escape): the waiting start is dropped.
pub struct SetupCancel;

impl Command for SetupCancel {
    const ID: &'static str = "recording.setup_cancel";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.setup_cancel")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        *deps.setup_pending.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}

/// The recording job ended: a delivered file becomes a `FileCaptured` event.
pub struct RecordingDone;

impl Command for RecordingDone {
    const ID: &'static str = "recording.done";
    type Params = DoneParams;
    type Output = Done;

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.recording.done")
        }
    }

    fn run(ctx: &mut Ctx, p: DoneParams) -> Result<Done, CommandError> {
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        let outcome = deps
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&p.run);
        // Run 0 (a closed control job) and a panicked job have no outcome: only the flag goes down
        let Some((outcome, output)) = outcome else {
            // The flag stays up while a recording still runs (an abort job can end before it)
            let idle = !is_recording_active(deps.recorder.state());
            ctx.write::<RecordingState, _>(|s| {
                s.running = s.running && !idle;
                // The highlighter's hold goes with the run
                s.highlighter = s.highlighter && s.running;
            })?;
            // Nothing to report for this key
            return Ok(Done { task: None });
        };
        let delivered = deps.relay.take_delivered();
        // Taken for every outcome, so a request of this run never reaches the next one
        let review = deps.relay.take_review();
        // Taken for every outcome too, so the settings of this run never reach the next one
        let run_settings = deps.relay.take_run_settings();
        let mut task = None;
        // Only a finished file starts a task; the other outcomes only count
        match &outcome {
            // The Studio's files are complete on the disk: the editor opens on them, no file task runs
            Outcome::Done { path } if output == RecordingOutput::Studio => ctx.enqueue(CommandRequest {
                id: "studio.open".into(),
                params: json!({ "path": SessionManifest::path_for(path) }),
            }),
            Outcome::Done { .. } => {
                // The after-capture window's Cancel keeps the file but starts no task
                if let Some(path) = delivered {
                    // Above every id the list shows and every id given before
                    let listed = ctx
                        .read::<TaskList>()
                        .ok()
                        .and_then(|l| l.rows.iter().map(|r| r.id.0).max());
                    let id = deps
                        .next_task
                        .load(Ordering::Relaxed)
                        .max(listed.map_or(1, |m| m.saturating_add(1)))
                        .max(1);
                    deps.next_task.store(id.saturating_add(1), Ordering::Relaxed);
                    // A run that asked for the after-capture window starts the file task with the window first: it
                    // asks, renames the file and plans the work with the flags the user chose (flow 11 section 6)
                    if review {
                        ctx.enqueue(CommandRequest {
                            id: "tasks.start_file".into(),
                            params: json!({ "task": id, "path": path, "review": true }),
                        });
                    } else {
                        ctx.emit(FileCaptured {
                            task: TaskId(id),
                            path,
                            // The settings of this run decide how its file task runs (ADR 0023)
                            task_settings: run_settings,
                        });
                    }
                    task = Some(id);
                }
            }
            Outcome::Aborted | Outcome::Failed { .. } | Outcome::NotStarted(_) => {}
        }
        // A failure or a refusal with a reason is shown to the user
        let notice = match &outcome {
            Outcome::Failed { message } | Outcome::NotStarted(NotStarted::Problem(message)) => {
                Some(message.clone())
            }
            Outcome::Done { .. } | Outcome::Aborted | Outcome::NotStarted(_) => None,
        };
        // The notifications feature shows the text (`showOutput` of the original)
        if let Some(message) = &notice {
            ctx.enqueue(CommandRequest {
                id: "notifications.show_tip".into(),
                params: json!({ "text": message }),
            });
        }
        // No FFmpeg: the prompt offers the download or a file (S-NEW-06)
        if matches!(outcome, Outcome::NotStarted(NotStarted::Ffmpeg)) {
            crate::ffmpeg::commands::ensure(ctx)?;
        }
        // Record may have asked for the source on its own thread
        let source = deps.relay.source().map(|picked| picked.name);
        ctx.write::<RecordingState, _>(|s| {
            s.running = false;
            s.studio_source = source;
            s.highlighter = false;
            s.notice = notice;
            // Each outcome has its own counter
            match &outcome {
                Outcome::Done { .. } => s.finished = s.finished.saturating_add(1),
                Outcome::Aborted => s.aborted = s.aborted.saturating_add(1),
                Outcome::Failed { .. } => s.failed = s.failed.saturating_add(1),
                Outcome::NotStarted(why) => {
                    s.not_started = s.not_started.saturating_add(1);
                    s.last_not_started = Some(reason(why));
                }
            }
        })?;
        Ok(Done { task })
    }
}

/// Parameters of `recording.devices`.
#[derive(Deserialize, Serialize)]
pub struct DevicesParams {
    /// List again even when a catalog exists (the Refresh buttons).
    #[serde(default)]
    pub fresh: bool,
}

/// Lists the devices (and the encoders) once, for every window that offers them (`$TS` `media-device-service`).
pub struct Devices;

impl Command for Devices {
    const ID: &'static str = "recording.devices";
    type Params = DevicesParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recording.devices")
    }

    fn run(ctx: &mut Ctx, p: DevicesParams) -> Result<(), CommandError> {
        let state = ctx.read::<RecordingState>()?;
        // A listing under way answers every ask; a catalog that exists answers all but a refresh
        if state.listing || (state.devices.is_some() && !p.fresh) {
            return Ok(());
        }
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        let fallback = ctx.read::<FfmpegSettings>().cloned().unwrap_or_default();
        ctx.write::<RecordingState, _>(|s| s.listing = true)?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "recording.devices",
            run: Box::new(move |_env| {
                // FFmpeg is found here, where the probe may take a moment (the FFmpeg options window's path)
                let status = deps
                    .ffmpeg
                    .locator()
                    .check(fallback.override_path, &fallback.cli_path);
                // Only a working FFmpeg is passed on
                let ffmpeg = match status {
                    crate::ffmpeg::locate::FfmpegStatus::Ready { path, .. } => Some(path),
                    crate::ffmpeg::locate::FfmpegStatus::Missing
                    | crate::ffmpeg::locate::FfmpegStatus::Unusable { .. } => None,
                };
                // Without a source or with a failing one nothing is left behind, and the done command only ends the listing
                if let Some(devices) = deps.catalog(ffmpeg.as_deref()) {
                    let encoders = ffmpeg.as_deref().and_then(|program| deps.encoders(program));
                    *deps.listed.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some(Listed { devices, encoders });
                }
                CommandRequest {
                    id: "recording.devices_done".into(),
                    params: json!({}),
                }
            }),
            // A crashed job ends the listing the same way
            failure: CommandRequest {
                id: "recording.devices_done".into(),
                params: json!({}),
            },
        });
        Ok(())
    }
}

/// The listing job ended: its catalog becomes the state every window reads.
pub struct DevicesDone;

impl Command for DevicesDone {
    const ID: &'static str = "recording.devices_done";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.recording.devices_done")
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<RecordingEnv>()?.0);
        let listed = deps.listed.lock().unwrap_or_else(PoisonError::into_inner).take();
        ctx.write::<RecordingState, _>(|s| {
            s.listing = false;
            // A failed listing keeps what the windows had
            if let Some(listed) = listed {
                s.devices = Some(listed.devices);
                s.encoders = listed.encoders;
                s.device_lists = s.device_lists.saturating_add(1);
            }
        })
    }
}

/// Registers every command of the recording runs.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The eight start commands, one per recording job (video and GIF)
    ins.command::<Screen>()?;
    ins.command::<ScreenActiveWindow>()?;
    ins.command::<ScreenCustomRegion>()?;
    ins.command::<ScreenStart>()?;
    ins.command::<Gif>()?;
    ins.command::<GifActiveWindow>()?;
    ins.command::<GifCustomRegion>()?;
    ins.command::<GifStart>()?;
    // Not in the original: the Studio recording (X19)
    ins.command::<Studio>()?;
    ins.command::<StudioRecord>()?;
    ins.command::<StudioPick>()?;
    ins.command::<StudioPicked>()?;
    // The controls of the running recording
    ins.command::<Stop>()?;
    ins.command::<Pause>()?;
    ins.command::<Restart>()?;
    ins.command::<MarkZoom>()?;
    ins.command::<Abort>()?;
    // The completion only the job may send
    ins.command::<RecordingDone>()?;
    ins.command::<LeftOutTip>()?;
    ins.command::<Recover>()?;
    ins.command::<Recovered>()?;
    ins.command::<OpenSetup>()?;
    ins.command::<OpenOptions>()?;
    ins.command::<SetupRecord>()?;
    ins.command::<SetupCancel>()?;
    ins.command::<Refresh>()?;
    // The device catalog the windows share
    ins.command::<Devices>()?;
    ins.command::<DevicesDone>()?;
    Ok(())
}
