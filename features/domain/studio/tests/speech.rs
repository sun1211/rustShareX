//! Captions from speech (plan v8 U-37): the download over a server of the test, and the real engine where one is given with
//! `SHAREX_TEST_WHISPER` (the program) and `SHAREX_TEST_WHISPER_MODEL` (`ggml-base.bin`). Without FFmpeg or the engine the tests say so.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::cancel::CancelToken;
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::speech::{Model, SpeechError, SpeechTools, program_for};
use sx_feature_studio::{Studio, StudioState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_platform::process::ProcessRunner;

/// A server that gives pieces of one file, as the real ones do.
#[derive(Default)]
struct Server {
    file: Mutex<Vec<u8>>,
    asked: Mutex<Vec<String>>,
    /// Hangs at the first piece until the user cancels.
    slow: bool,
    served: AtomicU64,
}

impl HttpClient for Server {
    fn request(&self, request: &HttpRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        let range = request.headers.iter().find(|(name, _)| name == "Range").unwrap();
        self.asked.lock().unwrap().push(range.1.clone());
        let (from, to) = range.1.strip_prefix("bytes=").unwrap().split_once('-').unwrap();
        let (from, to): (usize, usize) = (from.parse().unwrap(), to.parse().unwrap());
        self.served.fetch_add(1, Ordering::SeqCst);
        // The user is faster than this server
        if self.slow {
            let begun = Instant::now();
            // As the native client does
            while !options.cancel.unwrap().is_cancelled() {
                assert!(begun.elapsed() < Duration::from_secs(20), "nobody cancelled");
                std::thread::sleep(Duration::from_millis(5));
            }
            return Err(PlatformError::Cancelled); // no body comes
        }
        Ok(HttpResponse {
            status: 206,
            body: self.file.lock().unwrap()[from..=to].to_vec(),
            ..HttpResponse::default()
        })
    }
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("sx-speech-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The tools with `file` as the base model of the server, and a program that is there.
fn tools(server: &Arc<Server>, folder: &Path, file: &[u8]) -> SpeechTools {
    *server.file.lock().unwrap() = file.to_vec();
    // macOS has no program to download, so an installed one is needed
    let http: Arc<dyn HttpClient> = Arc::clone(server) as _;
    let mut tools = SpeechTools::new(http, (Os::Macos, "aarch64"), folder.join("Whisper"), "");
    tools.models[0].bytes = file.len() as u64;
    tools.models[0].sha256 = sha(file);
    let program = folder.join("whisper-cli");
    std::fs::write(&program, "").unwrap();
    tools.places = vec![program];
    tools
}

fn files(folder: &Path) -> Vec<String> {
    let list = std::fs::read_dir(folder).map(|list| list.map(|one| one.unwrap().file_name()));
    let mut names: Vec<_> = list
        .unwrap()
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A model of 20 MB comes in three pieces and is whole; one changed byte and nothing is kept. Covers: [F-RL-LK-13]
#[test]
fn a_model_is_downloaded_in_pieces_and_checked() {
    let folder = folder("pieces");
    let server = Arc::new(Server::default());
    let file: Vec<u8> = (0..20_000_000_u32).map(|n| (n % 251) as u8).collect();
    let tools = tools(&server, &folder, &file);
    let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
    let install = |tools: &SpeechTools| {
        tools.install(
            (&runner, &NativeFileSystem),
            Model::Base,
            &CancelToken::default(),
            &|_| (),
        )
    };
    // Somebody changed the file on the server
    server.file.lock().unwrap()[19_999_999] ^= 1;
    assert_eq!(install(&tools), Err(SpeechError::Damaged));
    assert!(files(&tools.folder).is_empty() && !tools.has_model(&NativeFileSystem, Model::Base));
    server.file.lock().unwrap()[19_999_999] ^= 1;
    server.asked.lock().unwrap().clear();
    install(&tools).unwrap();
    assert_eq!(
        *server.asked.lock().unwrap(),
        [
            "bytes=0-8388607",
            "bytes=8388608-16777215",
            "bytes=16777216-19999999"
        ]
    );
    assert!(std::fs::read(tools.model_path(Model::Base)).unwrap() == file);
    assert_eq!(files(&tools.folder), ["ggml-base.bin"]);
    // It is there now: nothing is asked for again
    install(&tools).unwrap();
    assert_eq!(server.asked.lock().unwrap().len(), 3);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The engine is unpacked where it is found afterwards. Covers: [F-RL-LK-13]
#[test]
fn the_program_is_unpacked_and_found() {
    let folder = folder("program");
    // An archive like the published ones
    let build = folder.join("Release");
    std::fs::create_dir_all(&build).unwrap();
    std::fs::write(build.join("whisper-cli"), "engine").unwrap();
    std::fs::write(build.join("library"), "library").unwrap();
    let archive = folder.join("pkg.tar.gz");
    let done = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(&folder)
        .arg("Release")
        .status();
    assert!(done.unwrap().success());
    let bytes = std::fs::read(&archive).unwrap();
    let server = Arc::new(Server::default());
    let mut tools = tools(&server, &folder, &bytes);
    tools.places.clear();
    // The model is there, the program is not
    std::fs::create_dir_all(&tools.folder).unwrap();
    std::fs::write(tools.model_path(Model::Base), "model").unwrap();
    // The table with the size and checksum of this archive
    let mut program = program_for(Os::Linux, "x86_64").unwrap();
    program.archive.bytes = bytes.len() as u64;
    program.archive.sha256 = sha(&bytes);
    program.file = "Release/whisper-cli".to_owned();
    tools.program = Some(program);
    assert_eq!(tools.find_program(&NativeFileSystem), None);
    let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
    tools
        .install(
            (&runner, &NativeFileSystem),
            Model::Base,
            &CancelToken::default(),
            &|_| (),
        )
        .unwrap();
    let found = tools.find_program(&NativeFileSystem).unwrap();
    assert_eq!(std::fs::read_to_string(&found).unwrap(), "engine");
    assert!(found.with_file_name("library").is_file());
    assert_eq!(files(&tools.folder), ["Program", "ggml-base.bin"]);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// U-37: the program the app brings along is used before one that somebody installed, and without it that one still is.
/// Covers: [F-RL-LK-13]
#[test]
fn the_program_of_the_app_goes_first() {
    let folder = folder("bundled");
    let app = folder.join("app");
    std::fs::create_dir_all(&app).unwrap();
    let server = Arc::new(Server::default());
    let tools = tools(&server, &folder, b"model").with_bundled(Some(&app));
    // Nothing came with the app: the installed one
    let installed = folder.join("whisper-cli");
    assert_eq!(tools.find_program(&NativeFileSystem), Some(installed));
    let own = app.join("whisper-cli");
    std::fs::write(&own, "").unwrap();
    assert_eq!(tools.find_program(&NativeFileSystem), Some(own));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The builds that are published; macOS has none. Covers: [F-RL-LK-13]
#[test]
fn every_published_build_has_a_checksum() {
    // Each system the app runs on
    for (os, arch, there) in [
        (Os::Windows, "x86_64", true),
        (Os::Windows, "aarch64", true),
        (Os::Linux, "x86_64", true),
        (Os::Linux, "aarch64", true),
        (Os::Macos, "aarch64", false),
        (Os::Windows, "x86", false),
    ] {
        let program = program_for(os, arch);
        assert_eq!(program.is_some(), there, "{os:?} {arch}");
        assert!(program.is_none_or(|one| one.archive.sha256.len() == 64 && one.archive.bytes > 4_000_000));
    }
}

struct Rig {
    k: TestKernel,
    folder: PathBuf,
}

impl Rig {
    /// Starts a command; its jobs may go on.
    fn start(&mut self, id: &str, params: Value) {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap();
    }

    fn run(&mut self, id: &str, params: Value) {
        self.start(id, params);
        self.k.settle().unwrap();
    }

    fn state(&self) -> StudioState {
        self.k.view().get::<StudioState>().unwrap().clone()
    }
}

fn find_ffmpeg() -> Option<String> {
    let found = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    if found.is_none() {
        eprintln!("skipped: no FFmpeg installed");
    }
    found.map(str::to_owned)
}

/// The feature with an open recording. `None` without FFmpeg.
fn rig(folder: PathBuf, video: &Path, tools: SpeechTools) -> Option<Rig> {
    let ffmpeg = find_ffmpeg()?;
    // Real files and a real FFmpeg
    let hub = StudioHub::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(move |_| Some(ffmpeg.clone())),
    );
    let k = TestKernel::with(KernelBuilder::new().add(Studio::new(hub).with_speech(tools)))
        .platform(fake_platform())
        .start()
        .unwrap();
    let mut rig = Rig { k, folder };
    rig.run("studio.open", json!({ "path": video }));
    assert_eq!(serde_json::to_value(rig.state().status).unwrap(), "ready");
    Some(rig)
}

/// E-U37-3: the download waits for the user's yes, stops when they cancel, and the model can be deleted. Covers: [F-RL-LK-13]
#[test]
fn the_user_is_asked_and_can_cancel_and_delete() {
    let folder = folder("ask");
    let server = Arc::new(Server {
        slow: true,
        ..Server::default()
    });
    let tools = tools(&server, &folder, b"model");
    let model = tools.model_path(Model::Base);
    let own = tools.folder.clone();
    let video = folder.join("take.mkv");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio");
    std::fs::copy(fixtures.join("screen-720p30-10s.mkv"), &video).unwrap();
    // Nothing to test without FFmpeg
    let Some(mut r) = rig(folder, &video, tools) else {
        return;
    };
    r.run("studio.speech_make", json!({}));
    let speech = r.state().speech;
    assert_eq!(
        speech.asked.map(|asked| (asked.bytes, asked.program)),
        Some((5, false))
    );
    assert!(!speech.running && server.asked.lock().unwrap().is_empty());
    // No
    r.run("studio.speech_cancel", json!({}));
    assert_eq!(r.state().speech.asked, None);
    // Yes, and Cancel during the download
    r.start("studio.speech_make", json!({ "download": true }));
    assert!(r.state().speech.running);
    let begun = Instant::now();
    // Until the download hangs
    while server.served.load(Ordering::SeqCst) == 0 {
        assert!(begun.elapsed() < Duration::from_secs(10), "no request came");
        std::thread::sleep(Duration::from_millis(5));
    }
    r.run("studio.speech_cancel", json!({}));
    let state = r.state();
    assert_eq!(state.notice, Some("studio-speech-cancelled"));
    assert!(!state.speech.running && !state.can_undo && files(&own).is_empty());
    // A model that is there can be deleted
    std::fs::write(&model, "model").unwrap();
    r.run("studio.tool", json!({ "tool": "captions" }));
    assert_eq!(r.state().speech.models, [true, false]);
    r.run("studio.speech_delete", json!({}));
    assert!(!model.exists() && r.state().speech.models == [false, false]);
    std::fs::remove_dir_all(&r.folder).unwrap();
}

/// Without a program that could be downloaded the user is told, before hundreds of megabytes come. Covers: [F-RL-LK-13]
#[test]
fn a_missing_program_is_told_first() {
    let folder = folder("missing");
    let server = Arc::new(Server::default());
    let mut tools = tools(&server, &folder, b"model");
    tools.places.clear();
    let video = folder.join("take.mkv");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio");
    std::fs::copy(fixtures.join("screen-720p30-10s.mkv"), &video).unwrap();
    // Nothing to test without FFmpeg
    let Some(mut r) = rig(folder, &video, tools) else {
        return;
    };
    // Even after a yes
    r.run("studio.speech_make", json!({ "download": true }));
    assert_eq!(r.state().notice, Some("studio-speech-no-program"));
    assert!(server.asked.lock().unwrap().is_empty());
    std::fs::remove_dir_all(&r.folder).unwrap();
}

/// IT-U37-1 with the real engine: speech in the microphone track becomes captions with the times of its words, one undo takes them
/// back, and nothing of the sound stays on the disk. Covers: [F-RL-LK-13]
#[cfg(target_os = "macos")]
#[test]
fn real_speech_becomes_captions() {
    let given = |name| std::env::var(name).ok();
    // The skip must be visible in the log
    let (Some(program), Some(model)) = (given("SHAREX_TEST_WHISPER"), given("SHAREX_TEST_WHISPER_MODEL"))
    else {
        eprintln!("skipped: SHAREX_TEST_WHISPER and SHAREX_TEST_WHISPER_MODEL are not set");
        return; // nothing to test
    };
    // It makes the recording
    let Some(ffmpeg) = find_ffmpeg() else {
        return; // said by the search
    };
    let folder = folder("real");
    let voice = folder.join("voice.aiff");
    let said = "Welcome to this short recording. Now the window is blue.";
    assert!(
        Command::new("say")
            .arg("-o")
            .arg(&voice)
            .arg(said)
            .status()
            .unwrap()
            .success()
    );
    // A silent system track, and a microphone that begins to speak after two seconds
    let video = folder.join("take.mkv");
    let made = Command::new(ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=320x180:r=30:d=7",
        ])
        .args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo:d=7", "-i"])
        .arg(&voice)
        .args([
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:a",
            "-filter:a:1",
            "adelay=2000:all=1",
        ])
        .args([
            "-metadata:s:a:0",
            "title=system",
            "-metadata:s:a:1",
            "title=mic",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
        ])
        .arg(&video)
        .status();
    assert!(made.unwrap().success());
    let server = Arc::new(Server::default());
    let mut tools = tools(&server, &folder, b"model");
    tools.places = vec![program.into()];
    std::fs::create_dir_all(&tools.folder).unwrap();
    std::fs::copy(model, tools.model_path(Model::Base)).unwrap();
    let own = tools.folder.clone();
    let mut r = rig(folder, &video, tools).unwrap();
    r.run("studio.speech_make", json!({}));
    let state = r.state();
    assert_eq!(state.notice, None);
    let editor = &state.project.as_ref().unwrap().editor;
    assert!(editor.caption_settings.enabled);
    let words: Vec<_> = editor.captions.iter().flat_map(|cue| &cue.words).collect();
    // Capitals and commas are the engine's choice, the words are not
    let plain = |word: &str| word.trim_matches(['.', ',']).to_lowercase();
    let heard: Vec<_> = words.iter().map(|word| plain(&word.text)).collect();
    assert_eq!(
        heard.join(" "),
        "welcome to this short recording now the window is blue"
    );
    assert!(
        words
            .windows(2)
            .all(|pair| pair[0].start_ms < pair[0].end_ms && pair[0].end_ms <= pair[1].start_ms)
    );
    // `say` alone gives these ends for the text up to each word, and the voice begins at two seconds
    let ends = [514, 776, 865, 1180, 1639, 2253, 2492, 2701, 2927, 3123].map(|ms| ms + 2000);
    let off = words
        .iter()
        .zip(ends)
        .map(|(word, end)| (word.end_ms - end).abs())
        .max()
        .unwrap();
    eprintln!("largest distance to the spoken word: {off} ms");
    assert!(off <= 300, "{off} ms");
    assert_eq!(files(&own), ["ggml-base.bin"]);
    r.run("studio.undo", json!({}));
    assert!(r.state().project.unwrap().editor.captions.is_empty());
    std::fs::remove_dir_all(&r.folder).unwrap();
}
