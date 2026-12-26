//! Ends FFmpeg when the app is gone (plan v8 row N-02). FFmpeg does not look at the end of its standard input, so after a
//! crash or a kill of the app it would record the screen for ever.
//!
//! Original: none (labelled addition, the owner's yes of 2026-12-25). Between the app and FFmpeg stands a second, small
//! process of the same program ([`GUARD_ARG`]). It hands the input on. The OS closes that input when the app ends, however
//! it ends; the guard then sends `q`, so FFmpeg also completes its file.

use super::process::{NativeProcessRunner, kill_id};
use crate::error::{PlatformError, PlatformResult};
use crate::process::{Feed, PipedProcess, Process, ProcessRunner, SpawnRequest};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// The first argument that makes the app a guard; the program and its arguments follow.
pub const GUARD_ARG: &str = "--end-with-app";
/// How long the program may take to complete its file before it is killed.
const GRACE: Duration = Duration::from_secs(10);
/// The exit code when the program could not start or was killed.
const NO_CODE: i32 = 255;

/// Starts processes; those of `spawn_guarded` through a guard.
pub struct GuardedRunner {
    /// This app, which understands [`GUARD_ARG`].
    pub guard: String,
}

impl ProcessRunner for GuardedRunner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        NativeProcessRunner.spawn(request)
    }

    fn spawn_guarded(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        // The guard always starts, so a program that is not there is told here
        if Path::new(&request.program).is_absolute() && !Path::new(&request.program).exists() {
            return Err(PlatformError::NotFound(request.program));
        }
        let mut args = vec![GUARD_ARG.to_owned(), request.program];
        args.extend(request.args);
        NativeProcessRunner.spawn(SpawnRequest {
            program: self.guard.clone(),
            args,
            ..request
        })
    }

    fn open_feed(&self) -> PlatformResult<Box<dyn Feed>> {
        NativeProcessRunner.open_feed()
    }

    fn spawn_piped(&self, request: SpawnRequest) -> PlatformResult<PipedProcess> {
        NativeProcessRunner.spawn_piped(request)
    }
}

/// The guard: runs `args` (a program and its arguments) on the output of this process, hands `input` on and sends `q` when
/// `input` ends. Returns the exit code of the program.
pub fn run(args: &[String], mut input: impl Read + Send + 'static) -> i32 {
    // Only the app writes this command line
    let Some((program, args)) = args.split_first() else {
        return NO_CODE;
    };
    let started = super::hide_console(&mut Command::new(program))
        .args(args)
        .stdin(Stdio::piped())
        .spawn();
    // The app sees an end without a picture
    let Ok(mut child) = started else {
        return NO_CODE;
    };
    let pipe = child.stdin.take();
    std::thread::spawn(move || {
        // The pipe is there, it was asked for
        if let Some(mut pipe) = pipe {
            let _ = std::io::copy(&mut input, &mut pipe);
            let _ = pipe.write_all(b"q");
        }
        // This process ends with the program; when it is still here, the program did not listen
        std::thread::sleep(GRACE);
        let _ = kill_id(std::process::id());
    });
    child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(NO_CODE)
}
