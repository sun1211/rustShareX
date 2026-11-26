//! Finding a working FFmpeg: where to look, how to probe a candidate, and the one-line problem text.
//!
//! Original: `FFmpegOptions.FFmpegPath`/`CLIPath`. Ported from: `$TS packages/core/src/services/ffmpeg-service.ts`
//! (`ffmpegCandidates`, `check`, `ffmpegProblemText`). Probing runs `ffmpeg -version` through `ProcessRunner`.

use crate::ffmpeg::source::ffmpeg_file_name;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_ffmpeg::parse::parse_ffmpeg_version;
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};

/// Where a found FFmpeg lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Location {
    /// The path the user chose.
    Custom,
    /// The copy the app downloaded.
    App,
    /// A folder on `PATH`.
    Path,
}

/// One place to look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// Full path of the program.
    pub path: String,
    /// Where it comes from.
    pub location: Location,
}

/// What the search found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum FfmpegStatus {
    /// A working FFmpeg.
    Ready {
        /// Full path of the program.
        path: String,
        /// Version token from the banner.
        version: String,
        /// Where it was found.
        location: Location,
    },
    /// Nothing usable exists.
    Missing,
    /// The custom path exists but does not work.
    Unusable {
        /// The custom path.
        path: String,
        /// Why it cannot be used.
        reason: String,
    },
}

/// The candidates in search order: the custom path (only with the override on and a path set), the app copy, then
/// every folder on `PATH`.
pub fn candidates(
    os: Os,
    override_cli: bool,
    cli_path: &str,
    app_folder: &str,
    path_env: &str,
) -> Vec<Candidate> {
    // Windows uses backslashes and `;`, the others slashes and `:`
    let (sep, delimiter) = match os {
        Os::Windows => ('\\', ';'),
        Os::Macos | Os::Linux => ('/', ':'),
    };
    let name = ffmpeg_file_name(os);
    let mut out = Vec::new();
    // 1. The custom path, only when the override is on and the path is not blank
    if override_cli && !cli_path.trim().is_empty() {
        out.push(Candidate {
            path: cli_path.to_owned(),
            location: Location::Custom,
        });
    }
    // 2. The app's own copy; a trailing separator on the folder is dropped first
    out.push(Candidate {
        path: format!("{}{sep}{name}", app_folder.trim_end_matches(['/', '\\'])),
        location: Location::App,
    });
    // 3. One candidate per non-empty PATH entry
    for folder in path_env.split(delimiter) {
        // Empty entries (`a::b`) mean nothing
        if folder.trim().is_empty() {
            continue;
        }
        out.push(Candidate {
            path: format!("{}{sep}{name}", folder.trim_end_matches(['/', '\\'])),
            location: Location::Path,
        });
    }
    out
}

/// The one-sentence problem for a status; empty when FFmpeg is ready.
pub fn problem_text(status: &FfmpegStatus) -> String {
    match status {
        FfmpegStatus::Ready { .. } => String::new(),
        FfmpegStatus::Missing => "FFmpeg could not be found.".to_owned(),
        FfmpegStatus::Unusable { path, reason } => format!("FFmpeg at {path} cannot be used: {reason}"),
    }
}

/// What probing one file showed.
enum Probe {
    /// An FFmpeg banner with this version.
    Version(String),
    /// Why it cannot be used.
    Failed(&'static str),
}

/// Looks for FFmpeg through the file system and the process runner.
pub struct Locator {
    fs: Arc<dyn FileSystem>,
    process: Arc<dyn ProcessRunner>,
    os: Os,
    app_folder: String,
    path_env: String,
}

impl Locator {
    /// A locator over these platform handles; `path_env` is the value of `PATH` the composition root read.
    pub fn new(
        fs: Arc<dyn FileSystem>,
        process: Arc<dyn ProcessRunner>,
        os: Os,
        app_folder: String,
        path_env: String,
    ) -> Self {
        Self {
            fs,
            process,
            os,
            app_folder,
            path_env,
        }
    }

    fn candidates(&self, override_cli: bool, cli_path: &str) -> Vec<Candidate> {
        candidates(self.os, override_cli, cli_path, &self.app_folder, &self.path_env)
    }

    /// True when `path` is a file that exists.
    fn is_file(&self, path: &str) -> bool {
        self.fs.stat(Path::new(path)).is_ok_and(|s| !s.is_dir)
    }

    /// Runs `path -version` and reads the banner.
    fn probe(&self, path: &str) -> Probe {
        // No shell: the program and its single argument go straight to the runner
        let spawned = self.process.spawn(SpawnRequest {
            program: path.to_owned(),
            args: vec!["-version".to_owned()],
            env: Vec::new(),
            cwd: None,
        });
        // A program that cannot start did not run
        let Ok(mut process) = spawned else {
            // Reported with the same reason as a failed run
            return Probe::Failed("it did not run");
        };
        // A program that cannot finish or exits non-zero did not run
        let Ok(output) = process.wait() else {
            return Probe::Failed("it did not run");
        };
        // Only a clean exit counts as a run
        if output.code != Some(0) {
            // Same reason as above
            return Probe::Failed("it did not run");
        }
        // It ran: only an FFmpeg banner counts
        match parse_ffmpeg_version(&String::from_utf8_lossy(&output.stdout)) {
            Some(v) => Probe::Version(v.version),
            None => Probe::Failed("it is not FFmpeg"),
        }
    }

    /// Takes the first candidate that exists and answers like FFmpeg. A custom path that exists but fails is
    /// reported as unusable only when nothing else works.
    pub fn check(&self, override_cli: bool, cli_path: &str) -> FfmpegStatus {
        let mut unusable_custom = None;
        // One iteration per place to look, in priority order
        for c in self.candidates(override_cli, cli_path) {
            // Files that are not there cost no process
            if !self.is_file(&c.path) {
                continue;
            }
            // Probe the candidate: the first working one wins
            match self.probe(&c.path) {
                Probe::Version(version) => {
                    // Found
                    return FfmpegStatus::Ready {
                        path: c.path,
                        version,
                        location: c.location,
                    };
                }
                // Remember the first broken custom file; other broken copies are just skipped
                Probe::Failed(reason) => {
                    // Only the custom candidate is reported
                    if c.location == Location::Custom && unusable_custom.is_none() {
                        unusable_custom = Some(FfmpegStatus::Unusable {
                            path: c.path,
                            reason: reason.to_owned(),
                        });
                    }
                }
            }
        }
        unusable_custom.unwrap_or(FfmpegStatus::Missing)
    }

    /// The fast path for a known-good copy: when the first existing candidate is still the copy found last time,
    /// it is not probed again; anything else is a full check.
    pub fn still_ready(&self, last: &FfmpegStatus, override_cli: bool, cli_path: &str) -> FfmpegStatus {
        // Only a ready status has something to keep
        if let FfmpegStatus::Ready { path, .. } = last {
            // The first candidate that exists decides
            if let Some(first) = self
                .candidates(override_cli, cli_path)
                .into_iter()
                .find(|c| self.is_file(&c.path))
            {
                // The same copy: keep the answer without running it
                if first.path == *path {
                    return last.clone();
                }
            }
        }
        self.check(override_cli, cli_path)
    }
}
