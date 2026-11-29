//! Test doubles for the video converter and thumbnailer: a scripted FFmpeg that plays the details print, a conversion
//! and a frame grab against the in-memory file system, a recording sheet composer and a locator.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_feature_tools_video::handles::FfmpegLocator;
use sx_feature_tools_video::video_tools::{SheetComposer, SheetRequest, VideoDeps};
use sx_platform::error::PlatformResult;
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;
use sx_platform::process::{Process, ProcessOutput, ProcessRunner, SpawnRequest};

/// What `ffmpeg -i clip.mp4` prints for a 10 s clip with a video and an audio stream.
pub const INFO: &str = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'clip.mp4':
  Duration: 00:00:10.00, start: 0.000000, bitrate: 800 kb/s
  Stream #0:0(und): Video: h264 (High) (avc1 / 0x31637661), yuv420p, 640x360, 700 kb/s, 25 fps, 25 tbr, 12800 tbn (default)
  Stream #0:1(und): Audio: aac (LC) (mp4a / 0x6d703461), 44100 Hz, stereo, fltp, 96 kb/s (default)
At least one output file must be specified";

/// How the scripted FFmpeg behaves.
#[derive(Clone, Copy, Default)]
pub struct Script {
    /// A conversion ends with exit code 1 and an error line.
    pub fail: bool,
    /// The details print says the file is no media.
    pub unreadable: bool,
    /// Only this many frame grabs write their file; `None` writes all.
    pub frames_written: Option<usize>,
}

/// A finished process with a fixed output.
struct Done(ProcessOutput);

impl Process for Done {
    fn write_stdin(&mut self, _bytes: &[u8]) -> PlatformResult<()> {
        Ok(())
    }
    fn next_line(
        &mut self,
        _timeout: std::time::Duration,
    ) -> PlatformResult<Option<sx_platform::process::OutputLine>> {
        // The scripted output is handed out line by line, standard output first like a live read
        let text = String::from_utf8_lossy(&self.0.stdout).into_owned();
        let lines: Vec<&str> = text.lines().collect();
        // Lines already handed out are cut from the front of the scripted output
        let Some(first) = lines.first() else {
            return Ok(None);
        };
        let rest = lines[1..].join("\n");
        let line = sx_platform::process::OutputLine {
            stream: sx_platform::process::OutputStream::Stdout,
            text: (*first).to_owned(),
        };
        self.0.stdout = rest.into_bytes();
        Ok(Some(line))
    }
    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        Ok(self.0.clone())
    }
    fn kill_tree(&mut self) -> PlatformResult<()> {
        Ok(())
    }
}

/// The scripted FFmpeg.
pub struct FakeFfmpeg {
    fs: MemoryFileSystem,
    script: Script,
    argvs: Mutex<Vec<Vec<String>>>,
    grabs: Mutex<usize>,
}

impl FakeFfmpeg {
    pub fn new(fs: &MemoryFileSystem, script: Script) -> Arc<Self> {
        Arc::new(Self {
            fs: fs.clone(),
            script,
            argvs: Mutex::default(),
            grabs: Mutex::default(),
        })
    }

    /// Every argv it was started with, in order.
    pub fn argvs(&self) -> Vec<Vec<String>> {
        self.argvs.lock().unwrap().clone()
    }
}

impl ProcessRunner for FakeFfmpeg {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        self.argvs.lock().unwrap().push(request.args.clone());
        let args = &request.args;
        let last = args.last().cloned().unwrap_or_default();
        // `-i file` alone prints the details and ends with exit code 1 like the real one
        let output = if args.len() == 3 && args[1] == "-i" {
            let text = if self.script.unreadable {
                "x: Invalid data found when processing input"
            } else {
                INFO
            };
            ProcessOutput {
                code: Some(1),
                stdout: Vec::new(),
                stderr: text.as_bytes().to_vec(),
            }
        } else if args.iter().any(|a| a == "-vframes") {
            // A frame grab writes its file unless the script ran out of frames
            let mut grabs = self.grabs.lock().unwrap();
            *grabs += 1;
            // Frames up to the scripted limit get their file
            if self.script.frames_written.is_none_or(|n| *grabs <= n) {
                self.fs.write_atomic(Path::new(&last), b"frame", false)?;
            }
            ProcessOutput {
                code: Some(0),
                ..ProcessOutput::default()
            }
        } else if self.script.fail {
            // A failing conversion explains itself on standard error
            ProcessOutput {
                code: Some(1),
                stdout: Vec::new(),
                stderr: b"Error opening output file".to_vec(),
            }
        } else {
            // A conversion prints progress and writes its output
            self.fs.write_atomic(Path::new(&last), b"out", false)?;
            ProcessOutput {
                code: Some(0),
                stdout: b"out_time_us=2500000\nprogress=continue\nout_time_us=5000000\nprogress=continue\nprogress=end\n".to_vec(),
                stderr: Vec::new(),
            }
        };
        Ok(Box::new(Done(output)))
    }
}

/// Finds FFmpeg at a fixed path, or nowhere.
pub struct Located(pub Option<&'static str>);

impl FfmpegLocator for Located {
    fn ensure(&self) -> Option<String> {
        self.0.map(str::to_owned)
    }
}

/// One composed sheet as the composer saw it.
#[derive(Debug, PartialEq)]
pub struct Composed {
    pub frames: usize,
    pub stamps: Vec<u64>,
    pub info: Option<String>,
}

/// Records what it was asked to compose and returns a few bytes.
#[derive(Default)]
pub struct Composer {
    pub seen: Mutex<Vec<Composed>>,
    pub fail: bool,
}

impl SheetComposer for Composer {
    fn compose(&self, request: &SheetRequest) -> Result<Vec<u8>, String> {
        self.seen.lock().unwrap().push(Composed {
            frames: request.frames.len(),
            stamps: request.timestamps_seconds.clone(),
            info: request.info_text.clone(),
        });
        // A composer that cannot draw reports it
        if self.fail {
            return Err("no canvas".to_owned());
        }
        Ok(b"sheet".to_vec())
    }
}

/// Everything a test needs.
pub struct Rig {
    pub deps: VideoDeps,
    pub fs: MemoryFileSystem,
    pub ffmpeg: Arc<FakeFfmpeg>,
    pub composer: Arc<Composer>,
}

/// A rig with the given script and FFmpeg location (`None` is a missing FFmpeg).
pub fn rig(script: Script, located: Option<&'static str>) -> Rig {
    rig_with(script, located, Composer::default())
}

/// A rig with a chosen composer.
pub fn rig_with(script: Script, located: Option<&'static str>, composer: Composer) -> Rig {
    let fs = MemoryFileSystem::new();
    let ffmpeg = FakeFfmpeg::new(&fs, script);
    let composer = Arc::new(composer);
    let deps = VideoDeps {
        fs: Arc::new(fs.clone()),
        process: ffmpeg.clone(),
        ffmpeg: Arc::new(Located(located)),
        composer: composer.clone(),
        // The middle of every slice, so random frames are predictable
        random: Arc::new(|| 0.5),
        expand: Arc::new(str::to_owned),
    };
    Rig {
        deps,
        fs,
        ffmpeg,
        composer,
    }
}
