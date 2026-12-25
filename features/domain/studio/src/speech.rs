//! The speech engine: whisper.cpp and its models, downloaded once and checked, and the captions it hears in a recording.
//!
//! Original: none (deviation X19, plan v8 U-37, ADR 0025 D7). Models and sizes are cited from `$RL` `src/shared/captionModels.ts`; the
//! checksums are those the publishers give.

use crate::export::ExportError;
use crate::tool::run_tool;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::cancel::Cancel;
use sx_contracts::os::Os;
use sx_ffmpeg::{SPEECH_RATE, build_speech_args, parse_silences};
use sx_platform::error::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_studio_model::{CaptionCue, parse_speech, restore_times, split_phrases, spoken_spans};

/// The models have hundreds of megabytes: they come in pieces of this size, so that no more is ever in memory.
const PIECE: u64 = 8 * 1024 * 1024;
/// The folder of the unpacked program.
const PROGRAM: &str = "Program";
/// Where Homebrew puts programs; an app started from the Finder does not have these in its `PATH`.
const HOMEBREW: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// The speech models.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Model {
    /// Fast.
    #[default]
    Base,
    /// Better, three times the size.
    Small,
}

/// One file to download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Where it is.
    pub url: String,
    /// The name it gets.
    pub name: String,
    /// Its size.
    pub bytes: u64,
    /// Its SHA-256 in hexadecimal.
    pub sha256: String,
}

impl Part {
    fn new(base: &str, name: &str, bytes: u64, sha256: &str) -> Self {
        Self {
            url: format!("{base}/{name}"),
            name: name.to_owned(),
            bytes,
            sha256: sha256.to_owned(),
        }
    }
}

/// A build of the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The archive.
    pub archive: Part,
    /// The program inside.
    pub file: String,
}

/// The build for this system. `None` where whisper.cpp publishes no program, as for macOS.
pub fn program_for(os: Os, arch: &str) -> Option<Program> {
    let build = |folder: &str, file: &str, name: &str, bytes: u64, sha256: &str| {
        let base = "https://github.com/ggml-org/whisper.cpp/releases/download/b5907";
        Some(Program {
            archive: Part::new(base, name, bytes, sha256),
            file: format!("{folder}/{file}"),
        })
    };
    // Version 1.9.6; one row per published build
    match (os, arch) {
        (Os::Windows, "x86_64") => build(
            "Release",
            "whisper-cli.exe",
            "whisper-bin-x64.zip",
            9_168_428,
            "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
        ),
        (Os::Windows, "aarch64") => build(
            "Release",
            "whisper-cli.exe",
            "whisper-bin-win-cpu-arm64.zip",
            4_379_517,
            "4e522946827dcbc517d3cd7ee8d6cfe760e8143076924ac8513622694aa3ccfd",
        ),
        (Os::Linux, "x86_64") => build(
            "whisper-bin-ubuntu-x64",
            "whisper-cli",
            "whisper-bin-ubuntu-x64.tar.gz",
            10_413_708,
            "a6199027fe5b4239c84171d2bca4c0ff44ec86a515494d5a39b237b212d429bd",
        ),
        (Os::Linux, "aarch64") => build(
            "whisper-bin-ubuntu-arm64",
            "whisper-cli",
            "whisper-bin-ubuntu-arm64.tar.gz",
            4_623_550,
            "da2e86ac058e1db0281167355428665b82c0d92e4506d186a3894bec55ceefef",
        ),
        _ => None,
    }
}

/// Why there are no captions.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SpeechError {
    /// The user stopped it.
    #[error("cancelled")]
    Cancelled,
    /// The server did not give the file.
    #[error("the download failed")]
    Network,
    /// The file is not what the publisher describes.
    #[error("the checksum does not match")]
    Damaged,
    /// The file could not be written or unpacked.
    #[error("the file could not be kept: {0}")]
    Disk(String),
    /// The engine is not installed and cannot be downloaded.
    #[error("there is no program")]
    NoProgram,
    /// The recording has no sound.
    #[error("there is no sound")]
    NoSound,
    /// FFmpeg or the engine failed.
    #[error("the engine failed: {0}")]
    Engine(String),
}

impl SpeechError {
    /// The key of the text the user reads.
    pub fn key(&self) -> &'static str {
        // One text per reason
        match self {
            Self::Cancelled => "studio-speech-cancelled",
            Self::Network => "studio-speech-network",
            Self::Damaged => "studio-speech-damaged",
            Self::Disk(_) => "studio-speech-disk",
            Self::NoProgram => "studio-speech-no-program",
            Self::NoSound => "studio-speech-no-sound",
            Self::Engine(_) => "studio-speech-failed",
        }
    }
}

impl From<ExportError> for SpeechError {
    fn from(error: ExportError) -> Self {
        // Everything but the user's Cancel is a failure of the program
        match error {
            ExportError::Cancelled => Self::Cancelled,
            ExportError::Decode(_)
            | ExportError::Draw(_)
            | ExportError::Encoder(_)
            | ExportError::Platform(_) => Self::Engine(error.to_string()),
        }
    }
}

/// A file that could not be written.
fn disk(error: PlatformError) -> SpeechError {
    SpeechError::Disk(error.to_string())
}

/// Where the engine and its models are and come from.
#[derive(Clone)]
pub struct SpeechTools {
    /// Downloads.
    pub http: Arc<dyn HttpClient>,
    /// The build of this system.
    pub program: Option<Program>,
    /// The files of [`Model::Base`] and [`Model::Small`].
    pub models: [Part; 2],
    /// The folder of the downloads.
    pub folder: PathBuf,
    /// Where an installed engine can be.
    pub places: Vec<PathBuf>,
    /// The file name of the engine on this system.
    name: &'static str,
}

impl SpeechTools {
    /// The published files for this system; `folder` keeps them, `path_env` is the `PATH` of the app.
    pub fn new(http: Arc<dyn HttpClient>, (os, arch): (Os, &str), folder: PathBuf, path_env: &str) -> Self {
        // Windows programs have an ending
        let name = if os == Os::Windows {
            "whisper-cli.exe"
        } else {
            "whisper-cli"
        };
        let mut places: Vec<PathBuf> = std::env::split_paths(path_env)
            .filter(|folder| !folder.as_os_str().is_empty())
            .map(|folder| folder.join(name))
            .collect();
        // The Finder starts apps with a short path
        if os == Os::Macos {
            places.extend(HOMEBREW.map(|folder| Path::new(folder).join(name)));
        }
        let base = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
        Self {
            http,
            program: program_for(os, arch),
            models: [
                Part::new(
                    base,
                    "ggml-base.bin",
                    147_951_465,
                    "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
                ),
                Part::new(
                    base,
                    "ggml-small.bin",
                    487_601_967,
                    "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
                ),
            ],
            folder,
            places,
            name,
        }
    }

    /// Looks first for the program the app brings along in the folder it was started from (`cargo xtask whisper`).
    #[must_use]
    pub fn with_bundled(mut self, app_folder: Option<&Path>) -> Self {
        self.places
            .splice(..0, app_folder.map(|folder| folder.join(self.name)));
        self
    }

    /// The file of a model.
    pub fn part(&self, model: Model) -> &Part {
        let [base, small] = &self.models;
        // As they are listed
        match model {
            Model::Base => base,
            Model::Small => small,
        }
    }

    /// Where a model is kept.
    pub fn model_path(&self, model: Model) -> PathBuf {
        self.folder.join(&self.part(model).name)
    }

    /// Whether a model is there. Its name is given only after its checksum was right.
    pub fn has_model(&self, fs: &dyn FileSystem, model: Model) -> bool {
        fs.stat(&self.model_path(model)).is_ok_and(|stat| !stat.is_dir)
    }

    /// The engine: the downloaded one, or else an installed one.
    pub fn find_program(&self, fs: &dyn FileSystem) -> Option<PathBuf> {
        let own = self
            .program
            .iter()
            .map(|program| self.folder.join(PROGRAM).join(&program.file));
        own.chain(self.places.iter().cloned())
            .find(|path| fs.stat(path).is_ok_and(|stat| !stat.is_dir))
    }

    /// Downloads `part` to `path`, which exists only when everything was right. `on_bytes` hears how many bytes are there.
    fn download(
        &self,
        fs: &dyn FileSystem,
        (part, path): (&Part, &Path),
        cancel: &(dyn Cancel + Sync),
        on_bytes: &(dyn Fn(u64) + Sync),
    ) -> Result<(), SpeechError> {
        fs.create_dir_all(&self.folder).map_err(disk)?;
        let unfinished = self.folder.join(format!("{}.part", part.name));
        // What a crash left is begun again
        let _ = fs.delete(&unfinished);
        let done = self
            .fetch(fs, (part, &unfinished), cancel, on_bytes)
            .and_then(|()| fs.rename(&unfinished, path).map_err(disk));
        // Nothing half stays behind
        if done.is_err() {
            let _ = fs.delete(&unfinished);
        }
        done
    }

    /// Writes the pieces of `part` one after the other and compares the checksum of all of them.
    fn fetch(
        &self,
        fs: &dyn FileSystem,
        (part, unfinished): (&Part, &Path),
        cancel: &(dyn Cancel + Sync),
        on_bytes: &(dyn Fn(u64) + Sync),
    ) -> Result<(), SpeechError> {
        let mut digest = Sha256::new();
        let mut at = 0;
        // Until all of it is there
        while at < part.bytes {
            let end = (at + PIECE).min(part.bytes);
            let request = HttpRequest {
                method: "GET".to_owned(),
                url: part.url.clone(),
                headers: vec![("Range".to_owned(), format!("bytes={at}-{}", end - 1))],
                follow_redirects: true,
                ..HttpRequest::default()
            };
            let hear = |bytes: u64, _: Option<u64>| on_bytes(at + bytes.min(end - at));
            let options = HttpOptions {
                on_download_progress: Some(&hear),
                cancel: Some(cancel),
                ..HttpOptions::default()
            };
            let answer = self.http.request(&request, &options).map_err(|error| {
                // The user's Cancel is no failure
                if error == PlatformError::Cancelled {
                    SpeechError::Cancelled
                } else {
                    SpeechError::Network
                }
            })?;
            // 206: this piece. A server without pieces would send everything at once
            if answer.status != 206 {
                return Err(SpeechError::Network);
            }
            // Too much or too little cannot be the file
            if answer.body.len() as u64 != end - at {
                return Err(SpeechError::Damaged);
            }
            digest.update(&answer.body);
            fs.append(unfinished, &answer.body).map_err(disk)?;
            at = end;
        }
        let found: String = digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        // A file of somebody else must not run or be read
        if found == part.sha256 {
            Ok(())
        } else {
            Err(SpeechError::Damaged)
        }
    }

    /// Downloads what is missing for `model`. `on_percent` hears how far it is.
    ///
    /// # Errors
    /// [`SpeechError`].
    pub fn install(
        &self,
        (runner, fs): (&Arc<dyn ProcessRunner>, &dyn FileSystem),
        model: Model,
        cancel: &(dyn Cancel + Sync),
        on_percent: &(dyn Fn(u32) + Sync),
    ) -> Result<(), SpeechError> {
        let program = self.program.as_ref();
        let program = program.filter(|_| self.find_program(fs).is_none());
        let part = (!self.has_model(fs, model)).then(|| self.part(model));
        let before = program.map_or(0, |program| program.archive.bytes);
        let total = before + part.map_or(0, |part| part.bytes);
        let percent = |bytes: u64| {
            let share = (bytes * 100).checked_div(total).unwrap_or(100);
            on_percent(u32::try_from(share).unwrap_or(100));
        };
        // The small one first
        if let Some(program) = program {
            let archive = self.folder.join(&program.archive.name);
            self.download(fs, (&program.archive, &archive), cancel, &percent)?;
            let unpacked = self.unpack(runner, fs, &archive, cancel);
            let _ = fs.delete(&archive);
            unpacked?;
        }
        // It may be there already
        if let Some(part) = part {
            let path = self.model_path(model);
            self.download(fs, (part, &path), cancel, &|bytes| percent(before + bytes))?;
        }
        Ok(())
    }

    /// Unpacks the program beside its place, so that half of it is never found.
    fn unpack(
        &self,
        runner: &Arc<dyn ProcessRunner>,
        fs: &dyn FileSystem,
        archive: &Path,
        cancel: &dyn Cancel,
    ) -> Result<(), SpeechError> {
        let new = self.folder.join(format!("{PROGRAM}.new"));
        fs.create_dir_all(&new).map_err(disk)?;
        // The `tar` of Windows reads zip files as well
        let request = SpawnRequest {
            program: "tar".to_owned(),
            args: vec![
                "-xf".to_owned(),
                archive.to_string_lossy().into_owned(),
                "-C".to_owned(),
                new.to_string_lossy().into_owned(),
            ],
            ..SpawnRequest::default()
        };
        let unpacked = run_tool(runner, request, cancel);
        // The user's Cancel stays one
        if matches!(unpacked, Err(ExportError::Cancelled)) {
            return Err(SpeechError::Cancelled);
        }
        unpacked.map_err(|error| SpeechError::Disk(error.to_string()))?;
        fs.rename(&new, &self.folder.join(PROGRAM)).map_err(disk)
    }

    /// Writes the captions of a recording: those of the microphone, or of the next track when nobody speaks into it. `tracks` are the
    /// names of its sounds.
    ///
    /// # Errors
    /// [`SpeechError`].
    pub fn listen(
        &self,
        (runner, fs): (&Arc<dyn ProcessRunner>, &dyn FileSystem),
        ffmpeg: &str,
        (video, tracks): (&str, &[String]),
        (model, language): (Model, &str),
        cancel: &dyn Cancel,
    ) -> Result<Vec<CaptionCue>, SpeechError> {
        // Nothing to listen to
        if tracks.is_empty() {
            return Err(SpeechError::NoSound);
        }
        let program = self.find_program(fs).ok_or(SpeechError::NoProgram)?;
        fs.create_dir_all(&self.folder).map_err(disk)?;
        let sound = self.folder.join("listening.wav");
        let raw = sound.with_extension("pcm");
        let mut order: Vec<usize> = (0..tracks.len()).collect();
        order.sort_by_key(|track| tracks.get(*track).is_none_or(|name| name != "mic"));
        let mut heard = Ok(Vec::new());
        // The microphone first
        for track in order {
            let input = SpawnRequest {
                program: ffmpeg.to_owned(),
                args: build_speech_args(video, track, &raw.to_string_lossy()),
                ..SpawnRequest::default()
            };
            heard = run_tool(runner, input, cancel)
                .map_err(SpeechError::from)
                .and_then(|said| {
                    let silences = parse_silences(&String::from_utf8_lossy(&said.stderr));
                    let spans = cut_silences(fs, (&raw, &sound), &silences)?;
                    // Nobody speaks on this track
                    if spans.is_empty() {
                        return Ok(Vec::new());
                    }
                    let request = self.request(&program, &sound, model, language);
                    let mut cues = read_captions(runner, fs, request, &sound, cancel)?;
                    restore_times(&mut cues, &spans);
                    Ok(split_phrases(cues))
                });
            // Somebody spoke, or it failed
            if heard.as_ref().map_or(true, |cues| !cues.is_empty()) {
                break;
            }
        }
        // The sound of the user does not stay
        let _ = fs.delete(&raw);
        let _ = fs.delete(&sound);
        let _ = fs.delete(&sound.with_extension("json"));
        heard
    }

    /// The call of the engine; it writes a JSON file beside the sound.
    fn request(&self, program: &Path, sound: &Path, model: Model, language: &str) -> SpawnRequest {
        let model = self.model_path(model);
        let output = sound.with_extension("");
        SpawnRequest {
            program: program.to_string_lossy().into_owned(),
            args: [
                "-m",
                &model.to_string_lossy(),
                "-f",
                &sound.to_string_lossy(),
                "-l",
                language,
                "-np",
                // What was heard before must not colour what comes
                "-mc",
                "0",
                "-ojf",
                "-of",
                &output.to_string_lossy(),
            ]
            .map(str::to_owned)
            .to_vec(),
            ..SpawnRequest::default()
        }
    }
}

/// Writes the values of `raw` without the silences as the WAV file `sound`; answers the parts that are in it.
fn cut_silences(
    fs: &dyn FileSystem,
    (raw, sound): (&Path, &Path),
    silences: &[(i64, i64)],
) -> Result<Vec<(i64, i64)>, SpeechError> {
    let values = fs.read(raw).map_err(disk)?;
    // Two bytes a value
    let per_ms = i64::from(SPEECH_RATE) / 1000 * 2;
    let total = i64::try_from(values.len()).unwrap_or(0) / per_ms;
    let spans = spoken_spans(silences, total);
    let at = |ms: i64| usize::try_from(ms * per_ms).unwrap_or(0);
    let parts = spans
        .iter()
        .filter_map(|(from, to)| values.get(at(*from)..at(*to)));
    fs.write_atomic(sound, &wav_of(&parts.collect::<Vec<_>>().concat()), false)
        .map_err(disk)?;
    Ok(spans)
}

/// A WAV file of 16-bit values, one channel.
fn wav_of(values: &[u8]) -> Vec<u8> {
    let length = u32::try_from(values.len()).unwrap_or(u32::MAX);
    let mut file = Vec::with_capacity(values.len() + 44);
    file.extend(b"RIFF");
    file.extend(length.saturating_add(36).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // PCM, one channel
    file.extend([1, 0, 1, 0]);
    file.extend(SPEECH_RATE.to_le_bytes());
    file.extend((SPEECH_RATE * 2).to_le_bytes());
    // Two bytes a value, 16 bits
    file.extend([2, 0, 16, 0]);
    file.extend(b"data");
    file.extend(length.to_le_bytes());
    file.extend(values);
    file
}

/// Runs the engine and reads what it wrote.
fn read_captions(
    runner: &Arc<dyn ProcessRunner>,
    fs: &dyn FileSystem,
    request: SpawnRequest,
    sound: &Path,
    cancel: &dyn Cancel,
) -> Result<Vec<CaptionCue>, SpeechError> {
    let written = sound.with_extension("json");
    // The answer for another track must not be read again
    let _ = fs.delete(&written);
    run_tool(runner, request, cancel)?;
    let output = fs
        .read(&written)
        .map_err(|error| SpeechError::Engine(error.to_string()))?;
    // Half letters become a mark the reader knows
    parse_speech(&String::from_utf8_lossy(&output))
        .ok_or_else(|| SpeechError::Engine("its answer cannot be read".to_owned()))
}

/// The languages of the models with their codes (`g_lang` of whisper.cpp; Cantonese needs a larger model).
pub const LANGUAGES: [(&str, &str); 99] = [
    ("af", "Afrikaans"),
    ("sq", "Albanian"),
    ("am", "Amharic"),
    ("ar", "Arabic"),
    ("hy", "Armenian"),
    ("as", "Assamese"),
    ("az", "Azerbaijani"),
    ("ba", "Bashkir"),
    ("eu", "Basque"),
    ("be", "Belarusian"),
    ("bn", "Bengali"),
    ("bs", "Bosnian"),
    ("br", "Breton"),
    ("bg", "Bulgarian"),
    ("ca", "Catalan"),
    ("zh", "Chinese"),
    ("hr", "Croatian"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("nl", "Dutch"),
    ("en", "English"),
    ("et", "Estonian"),
    ("fo", "Faroese"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("gl", "Galician"),
    ("ka", "Georgian"),
    ("de", "German"),
    ("el", "Greek"),
    ("gu", "Gujarati"),
    ("ht", "Haitian Creole"),
    ("ha", "Hausa"),
    ("haw", "Hawaiian"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hu", "Hungarian"),
    ("is", "Icelandic"),
    ("id", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("jw", "Javanese"),
    ("kn", "Kannada"),
    ("kk", "Kazakh"),
    ("km", "Khmer"),
    ("ko", "Korean"),
    ("lo", "Lao"),
    ("la", "Latin"),
    ("lv", "Latvian"),
    ("ln", "Lingala"),
    ("lt", "Lithuanian"),
    ("lb", "Luxembourgish"),
    ("mk", "Macedonian"),
    ("mg", "Malagasy"),
    ("ms", "Malay"),
    ("ml", "Malayalam"),
    ("mt", "Maltese"),
    ("mi", "Maori"),
    ("mr", "Marathi"),
    ("mn", "Mongolian"),
    ("my", "Myanmar"),
    ("ne", "Nepali"),
    ("no", "Norwegian"),
    ("nn", "Nynorsk"),
    ("oc", "Occitan"),
    ("ps", "Pashto"),
    ("fa", "Persian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("pa", "Punjabi"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sa", "Sanskrit"),
    ("sr", "Serbian"),
    ("sn", "Shona"),
    ("sd", "Sindhi"),
    ("si", "Sinhala"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("so", "Somali"),
    ("es", "Spanish"),
    ("su", "Sundanese"),
    ("sw", "Swahili"),
    ("sv", "Swedish"),
    ("tl", "Tagalog"),
    ("tg", "Tajik"),
    ("ta", "Tamil"),
    ("tt", "Tatar"),
    ("te", "Telugu"),
    ("th", "Thai"),
    ("bo", "Tibetan"),
    ("tr", "Turkish"),
    ("tk", "Turkmen"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("uz", "Uzbek"),
    ("vi", "Vietnamese"),
    ("cy", "Welsh"),
    ("yi", "Yiddish"),
    ("yo", "Yoruba"),
];
