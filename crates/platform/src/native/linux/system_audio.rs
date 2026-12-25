//! `SystemAudio` on Linux: the monitor of the default output, recorded by `parec` of PulseAudio or PipeWire (R8-02).
//!
//! Original: none (the recorder used a DirectShow loopback device).

use super::LinuxPlatform;
use crate::error::{PlatformError, PlatformResult};
use crate::media::{PcmStream, SystemAudio};
use std::io::Read;
use std::process::{Child, Command, Stdio};

/// A running `parec` and what it writes.
struct MonitorStream {
    child: Child,
}

impl PcmStream for MonitorStream {
    fn read(&mut self, buf: &mut [u8]) -> PlatformResult<usize> {
        // `stop` closed the pipe: the end
        let Some(out) = self.child.stdout.as_mut() else {
            return Ok(0);
        };
        out.read(buf)
            .map_err(|e| PlatformError::Io(format!("system audio: {e}")))
    }

    fn stop(&mut self) -> PlatformResult<()> {
        // Closed first, so a later read is the end of the stream
        self.child.stdout = None;
        // It may have ended by itself; waiting for it twice is fine
        let _ = self.child.kill();
        self.child
            .wait()
            .map(|_| ())
            .map_err(|e| PlatformError::Io(format!("system audio: {e}")))
    }
}

impl Drop for MonitorStream {
    fn drop(&mut self) {
        // Nothing may go on recording after its owner is gone
        let _ = self.stop();
    }
}

impl SystemAudio for LinuxPlatform {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        // Asked first, because `parec` itself only fails after it was started
        let served = Command::new("pactl")
            .arg("info")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        // No sound server: the recording goes on without system audio
        if !served {
            return Err(PlatformError::Unsupported("record.system-audio"));
        }
        // The format every `PcmStream` has
        let child = Command::new("parec")
            .args([
                "--device=@DEFAULT_MONITOR@",
                "--format=s16le",
                "--rate=48000",
                "--channels=2",
                "--latency-msec=50",
                "--raw",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            // The tools come in one package; without `parec` there is no system audio either
            .map_err(|_| PlatformError::Unsupported("record.system-audio"))?;
        Ok(Box::new(MonitorStream { child }))
    }
}
