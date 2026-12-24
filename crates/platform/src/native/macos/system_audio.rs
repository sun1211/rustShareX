//! `SystemAudio` on macOS: what the Mac plays, captured with ScreenCaptureKit (D5, macOS 13+).
//!
//! Original: none (the original records the "what you hear" device through NAudio WASAPI loopback). Ported from: `$TS
//! apps/desktop/native/macos/sharex-audio.swift` (48 kHz, 2 channels, signed 16-bit little-endian; the display filter
//! with the tiny, slow video side; planar float samples clipped to 16 bits; a bounded queue of two seconds whose
//! overflow is dropped as whole buffers) and `packages/node/src/system-audio-source.ts`.
//!
//! The helper process of `$TS` becomes this module: the stream runs inside the app and the recorder reads its PCM
//! through [`PcmStream`]. Screen Recording missing is `Permission`, answered BEFORE ScreenCaptureKit is asked, because
//! that call is what opens the system prompt.

use super::MacPlatform;
use super::permissions::screen_recording_granted;
use crate::error::{PlatformError, PlatformResult};
use crate::media::{PcmStream, SystemAudio};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send, sel};
use objc2_core_audio_types::{AudioBuffer, AudioBufferList};
use objc2_core_foundation::CFRetained;
use objc2_core_media::{
    CMBlockBuffer, CMSampleBuffer, CMTime, CMTimeFlags,
    kCMSampleBufferFlag_AudioBufferList_Assure16ByteAlignment,
};
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamDelegate,
    SCStreamOutput, SCStreamOutputType, SCWindow,
};
use std::collections::VecDeque;
use std::ptr::NonNull;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The sample rate of the capture and of the PCM it delivers.
const SAMPLE_RATE: isize = 48_000;
/// Two channels: the PCM is stereo.
const CHANNELS: usize = 2;
/// One frame is `CHANNELS` samples of 16 bits.
const BYTES_PER_FRAME: usize = CHANNELS * 2;
/// The most audio held for a reader that is behind: two seconds (the helper's `maxQueuedBytes`).
const MAX_QUEUED_BYTES: usize = 48_000 * BYTES_PER_FRAME * 2;
/// How long ScreenCaptureKit may take to answer a start (the first use on a cold machine is slow).
const START_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a stop may take: the `$TS` helper is killed this long after it was asked to stop.
const STOP_TIMEOUT: Duration = Duration::from_secs(3);
/// `SCStreamErrorUserDeclined`: the user refused (or never granted) the Screen Recording permission.
const USER_DECLINED: isize = -3801;

/// What the callback thread and the reader share.
struct Shared {
    state: Mutex<State>,
    /// Signalled when audio is queued or the stream ends.
    ready: Condvar,
}

/// The queue between ScreenCaptureKit's callback thread and the reader.
#[derive(Default)]
struct State {
    /// Whole frames of s16le stereo, oldest first.
    queue: VecDeque<u8>,
    /// No more audio will arrive: stopped, or the stream failed.
    ended: bool,
    /// Why the stream ended when the OS ended it (not when the reader stopped it); reported once, after the queue.
    failure: Option<String>,
}

impl Shared {
    /// An empty queue of a running stream.
    fn new() -> Self {
        Self {
            state: Mutex::new(State::default()),
            ready: Condvar::new(),
        }
    }

    /// The state; a poisoned lock only means a thread panicked while holding it, and the queue is still whole bytes.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues one buffer of whole frames; a buffer that would pass the two-second limit is dropped whole (never half a
    /// frame in the stream).
    fn push(&self, pcm: &[u8]) {
        let mut state = self.lock();
        // A stopped stream takes nothing more, and a full queue means the reader is two seconds behind
        if state.ended || state.queue.len() + pcm.len() > MAX_QUEUED_BYTES {
            return;
        }
        state.queue.extend(pcm);
        self.ready.notify_all();
    }

    /// Ends the stream; `failure` is the OS's reason when it was not the reader who stopped it.
    fn end(&self, failure: Option<String>) {
        let mut state = self.lock();
        // The first reason stays
        if !state.ended {
            state.ended = true;
            state.failure = failure;
        }
        self.ready.notify_all();
    }

    /// True once the stream ended.
    fn is_ended(&self) -> bool {
        self.lock().ended
    }
}

/// The instance variables of the sink: the queue it fills.
struct SinkIvars {
    shared: Arc<Shared>,
}

define_class!(
    // SAFETY: the superclass NSObject has no subclassing requirements and the sink does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "ShareXSystemAudioSink"]
    #[ivars = SinkIvars]
    struct AudioSink;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for AudioSink {}

    // SAFETY: the signature is the one of the protocol's optional method.
    unsafe impl SCStreamOutput for AudioSink {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn stream_did_output_sample_buffer_of_type(
            &self,
            _stream: &SCStream,
            sample_buffer: &CMSampleBuffer,
            kind: SCStreamOutputType,
        ) {
            // Only audio is wanted; the tiny video side is delivered and ignored
            if kind != SCStreamOutputType::Audio {
                return;
            }
            // A buffer that cannot be read is skipped, like the helper's `guard status == noErr`
            if let Some(pcm) = pcm_of(sample_buffer) {
                self.ivars().shared.push(&pcm);
            }
        }
    }

    // SAFETY: the signature is the one of the protocol's optional method.
    unsafe impl SCStreamDelegate for AudioSink {
        #[unsafe(method(stream:didStopWithError:))]
        fn stream_did_stop_with_error(&self, _stream: &SCStream, error: &NSError) {
            // The OS ended the stream (the helper exits with code 4): the reader gets what is queued, then the reason
            self.ivars()
                .shared
                .end(Some(error.localizedDescription().to_string()));
        }
    }
);

impl AudioSink {
    /// A sink that fills `shared`.
    fn new(shared: Arc<Shared>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(SinkIvars { shared });
        // SAFETY: `init` of NSObject takes no arguments and returns the initialised object.
        unsafe { msg_send![super(this), init] }
    }
}

/// An object handed from ScreenCaptureKit's callback thread to the caller of `start`.
struct Handoff<T>(T);

// SAFETY: the values handed over are ScreenCaptureKit objects (a content filter) that the framework documents as
// usable from any thread; they are created on the callback thread and used on one other thread afterwards.
unsafe impl<T> Send for Handoff<T> {}

/// The s16le stereo PCM of a sample buffer, or `None` when the buffer is invalid or cannot be read.
///
/// ScreenCaptureKit delivers planar 32-bit float: one buffer per channel. A mono source is duplicated into both
/// channels; samples are clipped to [-1, 1] and scaled to 16 bits.
fn pcm_of(sample_buffer: &CMSampleBuffer) -> Option<Vec<u8>> {
    // SAFETY: a query of the buffer with no side effects.
    if !unsafe { sample_buffer.is_valid() } {
        return None;
    }
    let mut size = 0_usize;
    // 1. First ask how big the audio buffer list is
    // SAFETY: only `size` is written; the list pointer is null with size 0, which the call allows.
    let status = unsafe {
        sample_buffer.audio_buffer_list_with_retained_block_buffer(
            &raw mut size,
            std::ptr::null_mut(),
            0,
            None,
            None,
            0,
            std::ptr::null_mut(),
        )
    };
    // Nothing to read, or a size too small to hold a list
    if status != 0 || size < std::mem::size_of::<AudioBufferList>() {
        return None;
    }
    // 2. Then fetch the list into aligned memory, with the block buffer that owns the samples
    let mut storage = vec![0_u64; size.div_ceil(std::mem::size_of::<u64>())];
    let list = storage.as_mut_ptr().cast::<AudioBufferList>();
    let mut block: *mut CMBlockBuffer = std::ptr::null_mut();
    // SAFETY: `list` points to `storage`, which is at least `size` bytes and 8-byte aligned (the alignment of the
    // list); `block` receives a retained block buffer.
    let status = unsafe {
        sample_buffer.audio_buffer_list_with_retained_block_buffer(
            std::ptr::null_mut(),
            list,
            size,
            None,
            None,
            kCMSampleBufferFlag_AudioBufferList_Assure16ByteAlignment,
            &raw mut block,
        )
    };
    // SAFETY: the call returned the block buffer with a +1 retain count (or null); the holder releases it once the
    // samples are read, whatever the status says.
    let _block = NonNull::new(block).map(|block| unsafe { CFRetained::from_raw(block) });
    // A failed fetch has no samples to convert
    if status != 0 {
        return None;
    }
    // 3. The samples of each channel buffer
    // SAFETY: the call filled `list`: `mNumberBuffers` buffers follow the count, inside `storage`.
    let planes = unsafe { channel_planes(list, size) }?;
    Some(to_s16le_stereo(&planes))
}

/// The float samples of every buffer of `list` (`size` bytes were allocated for it).
///
/// # Safety
///
/// `list` must point to an `AudioBufferList` that CoreMedia filled, inside an allocation of `size` bytes whose
/// buffers stay valid while the returned slices are used.
unsafe fn channel_planes<'a>(list: *const AudioBufferList, size: usize) -> Option<Vec<&'a [f32]>> {
    // SAFETY: `list` is valid for reads of the count (caller).
    let count = unsafe { (*list).mNumberBuffers } as usize;
    // The entries start at `mBuffers`; a list whose entries do not fit the allocation is not trusted
    let entries_end =
        std::mem::offset_of!(AudioBufferList, mBuffers) + count * std::mem::size_of::<AudioBuffer>();
    // An empty list or one that overruns the allocation has nothing to read
    if count == 0 || entries_end > size {
        return None;
    }
    // SAFETY: the entries start at `mBuffers` and `count` of them fit the allocation (checked above).
    let first = unsafe { (&raw const (*list).mBuffers).cast::<AudioBuffer>() };
    let mut planes = Vec::with_capacity(count);
    // One slice per buffer
    for index in 0..count {
        // SAFETY: `index < count` entries fit the allocation (checked above).
        let buffer = unsafe { &*first.add(index) };
        // A buffer without data is skipped
        if buffer.mData.is_null() {
            continue;
        }
        let samples = buffer.mDataByteSize as usize / std::mem::size_of::<f32>();
        // SAFETY: `mData` holds `mDataByteSize` bytes of 16-byte-aligned float samples owned by the block buffer.
        planes.push(unsafe { std::slice::from_raw_parts(buffer.mData.cast::<f32>(), samples) });
    }
    // No readable buffer
    if planes.is_empty() {
        return None;
    }
    Some(planes)
}

/// Planar float channels to interleaved s16le stereo: channel `c` of a frame reads plane `min(c, planes - 1)` (a mono
/// source fills both), clipped to [-1, 1] and scaled by 32767 like the helper.
fn to_s16le_stereo(planes: &[&[f32]]) -> Vec<u8> {
    // The shortest plane decides the frame count, so no plane is read past its end
    let frames = planes.iter().map(|plane| plane.len()).min().unwrap_or(0);
    let mut pcm = Vec::with_capacity(frames * BYTES_PER_FRAME);
    // One frame at a time, left then right
    for frame in 0..frames {
        // Both channels of the frame
        for channel in 0..CHANNELS {
            let plane = planes.get(channel.min(planes.len() - 1));
            let sample = plane.and_then(|plane| plane.get(frame)).copied().unwrap_or(0.0);
            // `as` truncates toward zero, as Swift's `Int16(...)` of the scaled value does
            let value = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
            pcm.extend_from_slice(&value.to_le_bytes());
        }
    }
    pcm
}

/// The text of an `NSError` behind a pointer ScreenCaptureKit passed to a completion handler.
fn error_text(error: *mut NSError) -> (isize, String) {
    // SAFETY: the pointer is the handler's argument: nil or a valid error for the duration of the call.
    match unsafe { error.as_ref() } {
        Some(error) => (error.code(), error.localizedDescription().to_string()),
        None => (0, "no reason given".to_owned()),
    }
}

/// The platform error of a refused start or stop.
fn start_error(code: isize, text: &str) -> PlatformError {
    // The permission failure lets the recording go on without system audio
    if code == USER_DECLINED {
        PlatformError::Permission(format!("Screen Recording is not granted: {text}"))
    } else {
        PlatformError::Io(format!("system audio capture failed: {text}"))
    }
}

/// Hands a completion handler to `call` and waits for what it is told: `None` is success.
fn completion(
    timeout: Duration,
    call: impl FnOnce(&RcBlock<dyn Fn(*mut NSError)>),
) -> PlatformResult<Option<(isize, String)>> {
    let (sender, receiver) = mpsc::channel::<Option<(isize, String)>>();
    let block = RcBlock::new(move |error: *mut NSError| {
        // Nil is success
        let answer = if error.is_null() {
            None
        } else {
            Some(error_text(error))
        };
        // The caller may have given up on its deadline; nobody listens then
        let _ = sender.send(answer);
    });
    call(&block);
    receiver
        .recv_timeout(timeout)
        .map_err(|_| PlatformError::TimedOut)
}

/// Starts `stream` and waits until it runs.
pub(super) fn start_stream(stream: &SCStream) -> PlatformResult<()> {
    // SAFETY: the block lives until the call returns and ScreenCaptureKit copies it if it keeps it.
    let answer = completion(START_TIMEOUT, |block| unsafe {
        stream.startCaptureWithCompletionHandler(Some(block));
    })?;
    // Refused with a reason
    match answer {
        None => Ok(()),
        Some((code, text)) => Err(start_error(code, &text)),
    }
}

/// Stops `stream` and waits until it has ended.
pub(super) fn stop_stream(stream: &SCStream) -> PlatformResult<()> {
    // SAFETY: the block lives until the call returns and ScreenCaptureKit copies it if it keeps it.
    let answer = completion(STOP_TIMEOUT, |block| unsafe {
        stream.stopCaptureWithCompletionHandler(Some(block));
    })?;
    // Refused with a reason
    match answer {
        None => Ok(()),
        Some((_, text)) => Err(PlatformError::Io(format!("the stream did not stop: {text}"))),
    }
}

/// True when this macOS has the audio side of ScreenCaptureKit (13+; `capturesAudio` was added there).
fn supports_audio_capture() -> bool {
    // The class exists on 12.3+; the audio property only on 13+
    let Some(class) = AnyClass::get(c"SCStreamConfiguration") else {
        return false;
    };
    class.instance_method(sel!(setCapturesAudio:)).is_some()
}

/// The windows in `content` that belong to this process and have one of the `titles`.
fn own_windows(content: &SCShareableContent, titles: &[String]) -> Retained<NSArray<SCWindow>> {
    let process = std::process::id().cast_signed();
    // SAFETY: `windows` is a getter returning an array of the content's windows.
    let all = unsafe { content.windows() };
    let is_wanted = |window: &SCWindow| {
        // SAFETY: getters of a window and of its application.
        let (title, owner) = unsafe {
            (
                window.title(),
                window.owningApplication().map(|app| app.processID()),
            )
        };
        owner == Some(process) && title.is_some_and(|title| titles.contains(&title.to_string()))
    };
    let own: Vec<Retained<SCWindow>> = all.iter().filter(|window| is_wanted(window)).collect();
    NSArray::from_retained_slice(&own)
}

/// The content filter of a display without the windows of this app titled as in `hidden`: the one with the number `wanted`, else the first (the helper's
/// `content.displays.first`).
pub(super) fn display_filter(
    wanted: Option<u32>,
    hidden: &[String],
) -> PlatformResult<Retained<SCContentFilter>> {
    let (sender, receiver) = mpsc::channel::<Result<Handoff<Retained<SCContentFilter>>, PlatformError>>();
    let hidden = hidden.to_vec();
    let block = RcBlock::new(move |content: *mut SCShareableContent, error: *mut NSError| {
        // SAFETY: the pointer is the handler's argument: nil or a valid object for the duration of the call.
        let answer = match unsafe { content.as_ref() } {
            // The first display, as the helper takes it
            Some(content) => {
                // SAFETY: `displays` is a getter returning an array of the content's displays.
                let displays = unsafe { content.displays() };
                // SAFETY: a getter of a display of this content.
                let has_number = |display: &SCDisplay| Some(unsafe { display.displayID() }) == wanted;
                // The one that is asked for, or the first
                let display = match wanted {
                    Some(_) => displays.iter().find(|display| has_number(display)),
                    None => displays.firstObject(),
                };
                // A Mac without a display has nothing to attach the stream to
                match display {
                    Some(display) => {
                        let own = own_windows(content, &hidden);
                        // SAFETY: the filter is built from a display and windows of this content.
                        let filter = unsafe {
                            SCContentFilter::initWithDisplay_excludingWindows(
                                SCContentFilter::alloc(),
                                &display,
                                &own,
                            )
                        };
                        Ok(Handoff(filter))
                    }
                    None => Err(PlatformError::NotFound("a display to capture".to_owned())),
                }
            }
            // No content: the error says why (declined permission is -3801)
            None => {
                let (code, text) = error_text(error);
                Err(start_error(code, &text))
            }
        };
        // The caller may have given up on its deadline; nobody listens then
        let _ = sender.send(answer);
    });
    // SAFETY: the block lives until the call returns and ScreenCaptureKit copies it if it keeps it.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            // Also the windows that are off the screen now: one of them may come back while the stream runs
            false, false, &block,
        );
    }
    // The answer of the callback, or nothing within the deadline
    match receiver.recv_timeout(START_TIMEOUT) {
        Ok(answer) => answer.map(|handoff| handoff.0),
        Err(_) => Err(PlatformError::TimedOut),
    }
}

/// The stream configuration of the helper: 48 kHz stereo audio, the current process excluded, a 2x2 picture once a
/// second (the video side is not used: as small and slow as possible).
fn configuration() -> Retained<SCStreamConfiguration> {
    // SAFETY: `new` returns a configuration with defaults; the setters take plain values.
    unsafe {
        let configuration = SCStreamConfiguration::new();
        configuration.setCapturesAudio(true);
        configuration.setSampleRate(SAMPLE_RATE);
        configuration.setChannelCount(CHANNELS as isize);
        configuration.setExcludesCurrentProcessAudio(true);
        configuration.setWidth(2);
        configuration.setHeight(2);
        configuration.setMinimumFrameInterval(CMTime {
            value: 1,
            timescale: 1,
            flags: CMTimeFlags::Valid,
            epoch: 0,
        });
        configuration
    }
}

/// A running capture: the stream, its sink and the queue they fill.
struct Capture {
    stream: Retained<SCStream>,
    /// Kept alive: ScreenCaptureKit holds its outputs weakly.
    _sink: Retained<AudioSink>,
    shared: Arc<Shared>,
    /// `stop` ran: a second one is fine and does nothing.
    stopped: bool,
}

// SAFETY: `SCStream` is thread-safe (its start and stop take completion handlers and the framework serialises them);
// the sink has thread-safe instance variables. The capture is used by one thread at a time (`&mut self`).
unsafe impl Send for Capture {}

impl SystemAudio for MacPlatform {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        // 1. Without the grant the refusal comes BEFORE ScreenCaptureKit is asked: asking is what opens the prompt
        if !screen_recording_granted() {
            return Err(PlatformError::Permission(
                "Screen Recording is not granted; system audio needs it".to_owned(),
            ));
        }
        // 2. macOS 12 has the framework but not the audio side
        if !supports_audio_capture() {
            return Err(PlatformError::Unsupported("record.systemAudio"));
        }
        // 3. The display to attach to, then the stream with the sink as delegate and as audio and screen output
        let filter = display_filter(None, &[])?;
        let shared = Arc::new(Shared::new());
        let sink = AudioSink::new(shared.clone());
        let delegate = ProtocolObject::from_ref(&*sink);
        // SAFETY: the filter and configuration are valid; the delegate is kept alive by the capture.
        let stream = unsafe {
            SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                &filter,
                &configuration(),
                Some(delegate),
            )
        };
        let output = ProtocolObject::from_ref(&*sink);
        // Audio is wanted; the screen output only exists so ScreenCaptureKit does not log a dropped frame per picture
        for kind in [SCStreamOutputType::Audio, SCStreamOutputType::Screen] {
            // SAFETY: the sink implements the output protocol; a nil queue means ScreenCaptureKit's own serial queue.
            unsafe { stream.addStreamOutput_type_sampleHandlerQueue_error(output, kind, None) }.map_err(
                |e| PlatformError::Io(format!("system audio output: {}", e.localizedDescription())),
            )?;
        }
        let capture = Capture {
            stream,
            _sink: sink,
            shared,
            stopped: false,
        };
        // 4. A declined permission arrives here; the drop of `capture` stops a stream that never answered
        start_stream(&capture.stream)?;
        Ok(Box::new(capture))
    }
}

impl PcmStream for Capture {
    fn read(&mut self, buf: &mut [u8]) -> PlatformResult<usize> {
        let mut state = self.shared.lock();
        // Wait until there is audio, or the stream is over
        loop {
            // Audio first: what is queued is delivered even after the end
            if !state.queue.is_empty() {
                let count = buf.len().min(state.queue.len());
                // The oldest bytes into the caller's buffer
                for (slot, byte) in buf.iter_mut().zip(state.queue.drain(..count)) {
                    *slot = byte;
                }
                // The bytes taken from the queue
                return Ok(count);
            }
            // Over: the OS's reason once, then the end of the source
            if state.ended {
                // The reason, when the OS ended it, is reported once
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
        // Stopping twice is fine
        if self.stopped {
            return Ok(());
        }
        self.stopped = true;
        // A stream the OS already ended has nothing to stop; asking would only produce an error
        if self.shared.is_ended() {
            return Ok(());
        }
        let answer = stop_stream(&self.stream);
        // Whatever ScreenCaptureKit said, the reader gets what is queued and then the end
        self.shared.end(None);
        answer
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // A capture that is dropped without a stop must not leave the stream running
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::to_s16le_stereo;

    /// The samples of an s16le stream as numbers.
    fn samples(pcm: &[u8]) -> Vec<i16> {
        pcm.chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
    }

    /// Covers: [D5][F-REC-18] `sharex-audio.swift`: planar float channels become interleaved s16le, clipped to [-1, 1]
    /// and scaled by 32767.
    #[test]
    fn planar_float_becomes_interleaved_s16le_clipped() {
        let left = [0.0_f32, 0.5, -0.5, 2.0];
        let right = [1.0_f32, -1.0, -3.0, 0.25];
        let pcm = to_s16le_stereo(&[&left, &right]);
        // Left then right per frame; 0.5 * 32767 truncates to 16383; the out-of-range values clip to the ends
        assert_eq!(
            samples(&pcm),
            vec![0, 32767, 16383, -32767, -16383, -32767, 32767, 8191]
        );
    }

    /// Covers: [D5][F-REC-18] `sharex-audio.swift`: "A mono source is duplicated into both channels".
    #[test]
    fn a_mono_source_fills_both_channels() {
        let mono = [0.5_f32, -0.5];
        let pcm = to_s16le_stereo(&[&mono]);
        assert_eq!(samples(&pcm), vec![16383, 16383, -16383, -16383]);
    }
}
