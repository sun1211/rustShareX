//! `SoundOutput` on macOS: raw PCM to the default speakers through an audio queue of AudioToolbox.
//!
//! Original: none (deviation X19, plan v8 N-01). The few functions are declared here, so no further crate is needed. The system converts
//! the rate and follows the default device when the user changes it.

use crate::error::{PlatformError, PlatformResult};
use crate::sound::SoundOutput;
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger,
    kAudioFormatLinearPCM,
};
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

/// Bytes of one moment: two channels of 16 bits.
const FRAME: u32 = 4;
/// Bytes of one buffer: a tenth of a second at 48 kHz.
const BUFFER: u32 = 4800 * FRAME;
/// So many buffers are with the system at most, so a writer is ahead by half a second.
const BUFFERS: usize = 5;
/// A buffer comes back after a tenth of a second; much later means that the device is gone.
const STUCK: Duration = Duration::from_secs(5);

/// `AudioQueueBuffer` up to the last field that is used here.
#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *mut c_void,
    size: u32,
}

/// An opaque `AudioQueueRef`.
type Queue = *mut c_void;
type Callback = unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(
        format: *const AudioStreamBasicDescription,
        callback: Callback,
        user: *mut c_void,
        run_loop: *const c_void,
        run_loop_mode: *const c_void,
        flags: u32,
        queue: *mut Queue,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: Queue, size: u32, buffer: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(
        queue: Queue,
        buffer: *mut Buffer,
        count: u32,
        descriptions: *const c_void,
    ) -> i32;
    fn AudioQueueStart(queue: Queue, at: *const c_void) -> i32;
    fn AudioQueueDispose(queue: Queue, immediate: u8) -> i32;
}

/// A buffer that nobody plays.
struct Free(NonNull<Buffer>);

// SAFETY: a free buffer belongs to whoever holds it, and the queue allows its use from any thread.
unsafe impl Send for Free {}

/// The queue that plays.
pub struct QueueOutput {
    queue: Queue,
    free: Receiver<Free>,
    /// The other end for the callback. It must live as long as the queue.
    returned: Box<Sender<Free>>,
}

// SAFETY: the functions of an audio queue may be called from any thread; `write`, `start` and `drop` need `&mut self`, so never two at
// a time.
unsafe impl Send for QueueOutput {}

/// `Ok` for status 0.
fn check(status: i32, step: &str) -> PlatformResult<()> {
    // Every other number is an error of the system
    if status == 0 {
        Ok(())
    } else {
        Err(PlatformError::Io(format!("{step}: status {status}")))
    }
}

/// The system has played `buffer`.
unsafe extern "C" fn on_played(user: *mut c_void, _queue: Queue, buffer: *mut Buffer) {
    // SAFETY: `user` is the boxed sender of the `QueueOutput`, which outlives its queue; the callback only reads it.
    let returned = unsafe { &*user.cast::<Sender<Free>>() };
    // The system never hands out a null buffer; if nobody listens any more the buffer goes with the queue
    if let Some(buffer) = NonNull::new(buffer) {
        let _ = returned.send(Free(buffer));
    }
}

impl QueueOutput {
    /// Opens the default speakers.
    pub fn open() -> PlatformResult<Self> {
        let format = AudioStreamBasicDescription {
            mSampleRate: 48_000.0,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
            mBytesPerPacket: FRAME,
            mFramesPerPacket: 1,
            mBytesPerFrame: FRAME,
            mChannelsPerFrame: 2,
            mBitsPerChannel: 16,
            mReserved: 0,
        };
        let (sender, free) = mpsc::channel();
        let returned = Box::new(sender);
        let user = ptr::from_ref::<Sender<Free>>(&returned)
            .cast_mut()
            .cast::<c_void>();
        let mut queue = ptr::null_mut();
        // SAFETY: `format` and `queue` live through the call. `user` points into the box that the returned value keeps until its queue is
        // disposed of. Without a run loop the system calls back on a thread of its own.
        let status =
            unsafe { AudioQueueNewOutput(&format, on_played, user, ptr::null(), ptr::null(), 0, &mut queue) };
        check(status, "open the speakers")?;
        // From here on `drop` disposes of the queue
        let output = Self {
            queue,
            free,
            returned,
        };
        // All of them are free at first
        for _ in 0..BUFFERS {
            let mut buffer = ptr::null_mut();
            // SAFETY: the queue is alive and `buffer` lives through the call.
            let status = unsafe { AudioQueueAllocateBuffer(output.queue, BUFFER, &mut buffer) };
            check(status, "get a buffer")?;
            // Null would be an error, which was checked
            if let Some(buffer) = NonNull::new(buffer) {
                let _ = output.returned.send(Free(buffer));
            }
        }
        Ok(output)
    }
}

impl SoundOutput for QueueOutput {
    fn write(&mut self, pcm: &[u8]) -> PlatformResult<()> {
        // A buffer at a time
        for part in pcm.chunks(BUFFER as usize) {
            let free = self.free.recv_timeout(STUCK);
            let Free(mut buffer) = free.map_err(|_| PlatformError::TimedOut)?;
            // SAFETY: the buffer is free, so only this thread uses it. It holds `BUFFER` bytes and `part` is at most that long; the two
            // never overlap.
            unsafe {
                let buffer = buffer.as_mut();
                ptr::copy_nonoverlapping(part.as_ptr(), buffer.data.cast::<u8>(), part.len());
                buffer.size = u32::try_from(part.len()).unwrap_or(0);
            }
            // SAFETY: the buffer is one of this queue; it is not touched again until the callback returns it. PCM needs no descriptions.
            let status = unsafe { AudioQueueEnqueueBuffer(self.queue, buffer.as_ptr(), 0, ptr::null()) };
            check(status, "play a buffer")?;
        }
        Ok(())
    }

    fn start(&mut self) -> PlatformResult<()> {
        // SAFETY: the queue is alive; without a time it begins at once.
        check(
            unsafe { AudioQueueStart(self.queue, ptr::null()) },
            "start the speakers",
        )
    }
}

impl Drop for QueueOutput {
    fn drop(&mut self) {
        // SAFETY: the queue is alive and never used again. `1` ends it before the call returns, with its buffers and callbacks, so the
        // sender, which is dropped after this, is not used any more.
        let _ = unsafe { AudioQueueDispose(self.queue, 1) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Two seconds of silence take the time that two seconds take, less what the system holds; dropping does not wait for the rest.
    /// On a machine without speakers it says so and stops. Covers: [F-RL-LK-14]
    #[test]
    fn the_speakers_set_the_pace() {
        // Missing on a build server
        let mut output = match QueueOutput::open() {
            Ok(output) => output,
            Err(error) => {
                eprintln!("skipped: {error}");
                // Nothing to measure
                return;
            }
        };
        let tenth = vec![0; BUFFER as usize];
        output.write(&tenth.repeat(3)).unwrap();
        // The device may be missing only now
        if let Err(error) = output.start() {
            eprintln!("skipped: {error}");
            // Nothing to measure
            return;
        }
        let began = Instant::now();
        output.write(&tenth.repeat(17)).unwrap();
        let took = began.elapsed();
        assert!((1200..=2200).contains(&took.as_millis()), "{took:?}");
        let asked = Instant::now();
        drop(output);
        assert!(
            asked.elapsed() < Duration::from_millis(300),
            "{:?}",
            asked.elapsed()
        );
    }
}
