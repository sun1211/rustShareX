//! Test doubles shared by the FFmpeg tests: a process runner that answers by program path, and one that plays the
//! system `tar` and `chmod` against the in-memory file system.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;
use sx_platform::process::{Process, ProcessOutput, ProcessRunner, SpawnRequest};

/// A finished process with a fixed output.
pub struct Done(pub ProcessOutput);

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

/// What a scripted program does: prints a banner and exits 0, or fails with exit code 1.
pub type Script = Option<&'static str>;

/// Answers `-version` by program path; a path that is not scripted cannot be started.
pub struct ScriptedRunner {
    scripts: HashMap<String, Script>,
    probed: Mutex<Vec<String>>,
}

impl ScriptedRunner {
    pub fn new(entries: &[(&str, Script)]) -> Arc<Self> {
        Arc::new(Self {
            scripts: entries.iter().map(|(p, s)| ((*p).to_owned(), *s)).collect(),
            probed: Mutex::default(),
        })
    }

    /// The programs that were started, in order.
    pub fn probed(&self) -> Vec<String> {
        self.probed.lock().unwrap().clone()
    }
}

impl ProcessRunner for ScriptedRunner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        self.probed.lock().unwrap().push(request.program.clone());
        // Unscripted programs do not exist
        let Some(script) = self.scripts.get(&request.program) else {
            return Err(PlatformError::NotFound(request.program));
        };
        // A banner is a working FFmpeg, no banner is a program that exits 1
        Ok(Box::new(Done(match script {
            Some(banner) => ProcessOutput {
                code: Some(0),
                stdout: banner.as_bytes().to_vec(),
                stderr: Vec::new(),
            },
            None => ProcessOutput {
                code: Some(1),
                ..ProcessOutput::default()
            },
        })))
    }
}

/// Sends `tar` and `chmod` to the archive runner and everything else (the `-version` probes) to the scripted one.
pub struct Both {
    pub scripted: Arc<ScriptedRunner>,
    pub archive: Arc<ArchiveRunner>,
}

impl ProcessRunner for Both {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        // System tools are the archive runner's, FFmpeg itself is the scripted one's
        match request.program.as_str() {
            "tar" | "chmod" => self.archive.spawn(request),
            _ => self.scripted.spawn(request),
        }
    }
}

/// Plays `tar -xf <archive> -C <dir>` (unpacks `files` into the folder) and records every other call.
pub struct ArchiveRunner {
    fs: MemoryFileSystem,
    files: Vec<(&'static str, &'static [u8])>,
    tar_code: i32,
    calls: Mutex<Vec<Vec<String>>>,
}

impl ArchiveRunner {
    pub fn new(fs: &MemoryFileSystem, files: Vec<(&'static str, &'static [u8])>, tar_code: i32) -> Arc<Self> {
        Arc::new(Self {
            fs: fs.clone(),
            files,
            tar_code,
            calls: Mutex::default(),
        })
    }

    /// Every call as `program, args…`.
    pub fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}

impl ProcessRunner for ArchiveRunner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        let mut call = vec![request.program.clone()];
        call.extend(request.args.clone());
        self.calls.lock().unwrap().push(call);
        // Pick the fake program by name
        let code = match request.program.as_str() {
            // `tar -xf archive -C dir`: the archive must exist, then the files appear in the folder
            "tar" => {
                let archive = request.args.get(1).cloned().unwrap_or_default();
                let dest = request.args.get(3).cloned().unwrap_or_default();
                self.fs.read(Path::new(&archive))?;
                // A failing tar unpacks nothing
                if self.tar_code == 0 {
                    // Every archived file appears under the destination
                    for (name, bytes) in &self.files {
                        self.fs.seed(&Path::new(&dest).join(name), bytes);
                    }
                }
                self.tar_code
            }
            "chmod" => 0,
            // Any other program does not exist here
            other => return Err(PlatformError::NotFound(other.to_owned())),
        };
        Ok(Box::new(Done(ProcessOutput {
            code: Some(code),
            ..ProcessOutput::default()
        })))
    }
}
