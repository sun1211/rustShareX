//! `SystemAudio` on Windows: WASAPI loopback of the default output, as s16le stereo 48 kHz (R8-02).
//!
//! Original: the `virtual-audio-capturer` DirectShow device; ADR 0020 replaces it by the OS's own capture. A thread polls the
//! loopback client; Windows converts the format. Windows delivers nothing while nothing plays, so silence is filled in by the
//! clock: the recording's sound must not run ahead of its picture.

use super::WindowsPlatform;
use super::support::{Apartment, os_error};
use crate::error::{PlatformError, PlatformResult};
use crate::media::{PcmStream, SystemAudio};
use std::collections::VecDeque;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_SERVICE_NOT_RUNNING, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance};

/// Frames per second of the delivered PCM.
const SAMPLE_RATE: u32 = 48_000;
/// One frame is two samples of 16 bits.
const BYTES_PER_FRAME: usize = 4;
/// The most audio held for a reader that is behind: two seconds, as on macOS.
const MAX_QUEUED_BYTES: usize = SAMPLE_RATE as usize * BYTES_PER_FRAME * 2;
/// The buffer Windows fills between two polls: 200 ms, in units of 100 ns.
const BUFFER_DURATION: i64 = 2_000_000;
/// The time between two polls.
const POLL: Duration = Duration::from_millis(10);
/// Frames the filled silence stays behind the clock (100 ms), so sound that starts late still fits.
const SILENCE_MARGIN: u64 = SAMPLE_RATE as u64 / 10;
/// How long nothing must have come before silence is filled in: a gap inside running sound is only a late packet.
const IDLE: Duration = Duration::from_millis(50);

/// What the capture thread and the reader share.
#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Signalled when audio is queued or the stream ends.
    ready: Condvar,
}

/// The queue between the capture thread and the reader.
#[derive(Default)]
struct State {
    /// Whole frames, oldest first.
    queue: VecDeque<u8>,
    /// No more audio will arrive.
    ended: bool,
    /// Why Windows ended the stream; reported once, after the queue.
    failure: Option<String>,
}

impl Shared {
    /// The state; the queue is whole frames even after a panic elsewhere.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues whole frames; a block that would pass the limit is dropped whole.
    fn push(&self, frames: impl ExactSizeIterator<Item = u8>) {
        let mut state = self.lock();
        // A stopped stream takes nothing more, and a full queue means the reader is two seconds behind
        if state.ended || state.queue.len() + frames.len() > MAX_QUEUED_BYTES {
            return;
        }
        state.queue.extend(frames);
        self.ready.notify_all();
    }

    /// Ends the stream; `failure` is Windows' reason when it was not the reader who stopped it.
    fn end(&self, failure: Option<String>) {
        let mut state = self.lock();
        // The first reason stays
        if !state.ended {
            state.ended = true;
            state.failure = failure;
        }
        self.ready.notify_all();
    }
}

/// The frames of silence missing after `elapsed` with `delivered` frames queued so far.
fn silence_due(elapsed: Duration, delivered: u64) -> u64 {
    let wanted = u64::try_from(elapsed.as_millis())
        .unwrap_or(u64::MAX)
        .saturating_mul(u64::from(SAMPLE_RATE))
        / 1000;
    let missing = wanted.saturating_sub(delivered);
    // Filled in steps of a margin, up to a margin behind the clock
    if missing < 2 * SILENCE_MARGIN {
        return 0;
    }
    missing - SILENCE_MARGIN
}

/// Why the capture could not start: without an output device or audio service there is no system sound to record.
fn start_error(error: &windows::core::Error) -> PlatformError {
    // The recording goes on without system audio after `Unsupported`
    if [ERROR_NOT_FOUND.to_hresult(), AUDCLNT_E_SERVICE_NOT_RUNNING].contains(&error.code()) {
        return PlatformError::Unsupported("record.systemAudio");
    }
    os_error("system audio", error)
}

/// A running loopback of the default output.
struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
}

impl Loopback {
    /// Opens and starts it.
    fn open() -> windows::core::Result<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: SAMPLE_RATE * BYTES_PER_FRAME as u32,
            nBlockAlign: BYTES_PER_FRAME as u16,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        // SAFETY: the thread is in a COM apartment; `format` is complete and outlives the call that reads it
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let output = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = output.Activate(CLSCTX_ALL, None)?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK
                    | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                BUFFER_DURATION,
                0,
                &raw const format,
                None,
            )?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Self { client, capture })
        }
    }

    /// Queues everything Windows has now; the number of frames it was.
    fn drain(&self, shared: &Shared) -> windows::core::Result<u64> {
        let mut total = 0;
        // SAFETY: the interface is live; 0 means there is no packet
        while unsafe { self.capture.GetNextPacketSize() }? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0_u32, 0_u32);
            // SAFETY: the pointers are valid for the call; the buffer is given back below
            unsafe {
                self.capture
                    .GetBuffer(&raw mut data, &raw mut frames, &raw mut flags, None, None)
            }?;
            let len = frames as usize * BYTES_PER_FRAME;
            // A packet marked silent has undefined bytes
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                shared.push(std::iter::repeat_n(0, len));
            } else {
                // SAFETY: Windows gives `frames` frames of the format asked for, valid until the release
                let bytes = unsafe { std::slice::from_raw_parts(data, len) };
                shared.push(bytes.iter().copied());
            }
            // SAFETY: gives back exactly the packet taken above
            unsafe { self.capture.ReleaseBuffer(frames) }?;
            total += u64::from(frames);
        }
        Ok(total)
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        // SAFETY: the interface is live; a client that already stopped only says so
        let _ = unsafe { self.client.Stop() };
    }
}

/// Moves audio into the queue until the reader stops or Windows fails.
fn pump(loopback: &Loopback, shared: &Shared) -> windows::core::Result<()> {
    let started = Instant::now();
    let mut heard = started;
    let mut delivered = 0_u64;
    // Until the reader stopped the stream
    while !shared.lock().ended {
        let frames = loopback.drain(shared)?;
        delivered += frames;
        // Sound resets the idle time; a longer pause is filled with silence
        if frames > 0 {
            heard = Instant::now();
        } else if heard.elapsed() >= IDLE {
            let silence = silence_due(started.elapsed(), delivered);
            shared.push(std::iter::repeat_n(0, silence as usize * BYTES_PER_FRAME));
            delivered += silence;
        }
        std::thread::sleep(POLL);
    }
    Ok(())
}

/// The body of the capture thread: opens the loopback, tells `start` how it went, then runs until the end.
fn capture_thread(shared: &Shared, ready: &Sender<PlatformResult<()>>) {
    let opened = Apartment::enter(COINIT_MULTITHREADED)
        .and_then(|apartment| Ok((apartment, Loopback::open().map_err(|e| start_error(&e))?)));
    // Locals drop in reverse, so the loopback is released before its apartment is left
    let (_apartment, loopback) = match opened {
        Ok(opened) => opened,
        Err(error) => {
            let _ = ready.send(Err(error));
            // The caller reports why
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let ended = pump(&loopback, shared);
    // The output device was unplugged, or the audio service stopped
    shared.end(ended.err().map(|e| e.to_string()));
}

/// The stream the recorder reads.
struct Capture {
    shared: Arc<Shared>,
    /// The capture thread until it was joined.
    thread: Option<JoinHandle<()>>,
}

impl PcmStream for Capture {
    fn read(&mut self, buf: &mut [u8]) -> PlatformResult<usize> {
        let mut state = self.shared.lock();
        // Wait until there is audio, or the stream is over
        loop {
            // What is queued is delivered even after the end
            if !state.queue.is_empty() {
                let count = buf.len().min(state.queue.len());
                // The oldest bytes into the caller's buffer
                for (slot, byte) in buf.iter_mut().zip(state.queue.drain(..count)) {
                    *slot = byte;
                }
                // Whatever is there, at most the buffer
                return Ok(count);
            }
            // Over: Windows' reason once, then the end of the source
            if state.ended {
                // A failure is taken, so the next read is the plain end
                return match state.failure.take() {
                    Some(reason) => Err(PlatformError::Io(format!("system audio stopped: {reason}"))),
                    None => Ok(0),
                };
            }
            state = self
                .shared
                .ready
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn stop(&mut self) -> PlatformResult<()> {
        self.shared.end(None);
        // The thread sees the end within one poll; a second stop has no thread left to wait for
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        Ok(())
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // A stream that was never stopped must not leave its thread recording
        let _ = self.stop();
    }
}

impl SystemAudio for WindowsPlatform {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        let shared = Arc::new(Shared::default());
        let (ready, answer) = channel();
        let queue = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("sx-system-audio".to_owned())
            .spawn(move || capture_thread(&queue, &ready))
            .map_err(|e| PlatformError::Io(format!("the system audio thread could not start: {e}")))?;
        // The thread always answers once; no answer means it died first
        answer
            .recv()
            .map_err(|_| PlatformError::Io("the system audio thread ended early".into()))??;
        Ok(Box::new(Capture {
            shared,
            thread: Some(thread),
        }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A stream over a queue without a capture thread.
    fn stream(shared: &Arc<Shared>) -> Capture {
        Capture {
            shared: Arc::clone(shared),
            thread: None,
        }
    }

    /// Covers: [F-REC-18] silence keeps up with the clock, 100 ms behind it, and never runs ahead
    #[test]
    fn silence_follows_the_clock() {
        // One second without sound: 48000 frames less the margin of 4800
        assert_eq!(silence_due(Duration::from_secs(1), 0), 43_200);
        // Just filled: nothing until 200 ms are missing again
        assert_eq!(silence_due(Duration::from_millis(1099), 43_200), 0);
        assert_eq!(silence_due(Duration::from_millis(1100), 43_200), 4_800);
        // More sound than time (a buffered start) needs none
        assert_eq!(silence_due(Duration::from_millis(10), 48_000), 0);
    }

    /// Covers: [F-REC-18] queued audio is read in order, also after the end; then the end stays the end
    #[test]
    fn queued_audio_is_delivered_before_the_end() {
        // Eight bytes are two frames
        let shared = Arc::new(Shared::default());
        let mut capture = stream(&shared);
        shared.push([1, 2, 3, 4, 5, 6, 7, 8].into_iter());
        capture.stop().unwrap();
        capture.stop().unwrap();
        // Audio after the stop is not taken
        shared.push([9; 4].into_iter());
        let mut buf = [0_u8; 5];
        assert_eq!(capture.read(&mut buf).unwrap(), 5);
        assert_eq!(buf, [1, 2, 3, 4, 5]);
        assert_eq!(capture.read(&mut buf).unwrap(), 3);
        assert_eq!(buf[..3], [6, 7, 8]);
        assert_eq!(capture.read(&mut buf).unwrap(), 0);
        assert_eq!(capture.read(&mut buf).unwrap(), 0);
    }

    /// Covers: [F-REC-18] Windows' reason is reported once, and a block beyond the limit is dropped whole
    #[test]
    fn a_failure_is_reported_once_and_the_queue_is_bounded() {
        // Two seconds are the most that is held
        let shared = Arc::new(Shared::default());
        shared.push(std::iter::repeat_n(0, MAX_QUEUED_BYTES));
        shared.push([1; 4].into_iter());
        assert_eq!(shared.lock().queue.len(), MAX_QUEUED_BYTES);
        shared.lock().queue.clear();
        shared.end(Some("device gone".to_owned()));
        let mut capture = stream(&shared);
        assert!(matches!(capture.read(&mut [0; 4]), Err(PlatformError::Io(_))));
        assert_eq!(capture.read(&mut [0; 4]).unwrap(), 0);
    }
}
