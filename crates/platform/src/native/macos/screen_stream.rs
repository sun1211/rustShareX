//! `ScreenStreamer` on macOS: the screen as a stream of ScreenCaptureKit, without the pointer.
//!
//! Original: none (deviation X19, plan v8 U-46). FFmpeg's avfoundation device draws the resting pointer on macOS 27 whatever it is told, so a
//! Studio recording takes its pictures here. The values follow the spec: no pointer, 4:2:0 pictures for the hardware encoder.

use super::MacPlatform;
use super::permissions::screen_recording_granted;
use super::support::{Screen, screens};
use super::system_audio::{display_filter, start_stream, stop_stream};
use crate::capture::{ScreenStream, ScreenStreamRequest, ScreenStreamer, StreamPicture};
use crate::error::{PlatformError, PlatformResult};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{kCGColorSpaceSRGB, kCGDisplayStreamYCbCrMatrix_ITU_R_709_2};
use objc2_core_media::{CMSampleBuffer, CMTime, CMTimeFlags};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane,
    CVPixelBufferGetHeightOfPlane, CVPixelBufferGetPlaneCount, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
};
use objc2_foundation::{NSError, NSObject, NSObjectProtocol};
use objc2_screen_capture_kit::{
    SCStream, SCStreamConfiguration, SCStreamDelegate, SCStreamOutput, SCStreamOutputType,
};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use sx_geometry::{Physical, Rect};

/// So many pictures wait for a reader that is behind; the oldest make room.
const WAITING: usize = 4;
/// Pictures ScreenCaptureKit prepares at once.
const DEPTH: isize = 6;

/// What the callback thread and the reader share.
#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Signalled when a picture comes or the stream ends.
    ready: Condvar,
}

#[derive(Default)]
struct State {
    pictures: VecDeque<StreamPicture>,
    /// Why the OS ended the stream.
    failure: Option<String>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn push(&self, picture: StreamPicture) {
        let mut state = self.lock();
        // A late picture is worth less than a new one
        if state.pictures.len() >= WAITING {
            state.pictures.pop_front();
        }
        state.pictures.push_back(picture);
        drop(state);
        self.ready.notify_all();
    }

    fn fail(&self, reason: String) {
        self.lock().failure.get_or_insert(reason);
        self.ready.notify_all();
    }
}

/// The instance variables of the sink.
struct SinkIvars {
    shared: Arc<Shared>,
    size: (usize, usize),
}

define_class!(
    // SAFETY: the superclass NSObject has no subclassing requirements and the sink does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "ShareXScreenSink"]
    #[ivars = SinkIvars]
    struct ScreenSink;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for ScreenSink {}

    // SAFETY: the signature is the one of the protocol's optional method.
    unsafe impl SCStreamOutput for ScreenSink {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn stream_did_output_sample_buffer_of_type(
            &self,
            _stream: &SCStream,
            sample_buffer: &CMSampleBuffer,
            _kind: SCStreamOutputType,
        ) {
            // A buffer without a picture only says that nothing changed
            if let Some(picture) = picture_of(sample_buffer, self.ivars().size) {
                self.ivars().shared.push(picture);
            }
        }
    }

    // SAFETY: the signature is the one of the protocol's optional method.
    unsafe impl SCStreamDelegate for ScreenSink {
        #[unsafe(method(stream:didStopWithError:))]
        fn stream_did_stop_with_error(&self, _stream: &SCStream, error: &NSError) {
            self.ivars().shared.fail(error.localizedDescription().to_string());
        }
    }
);

impl ScreenSink {
    fn new(shared: Arc<Shared>, size: (usize, usize)) -> Retained<Self> {
        let this = Self::alloc().set_ivars(SinkIvars { shared, size });
        // SAFETY: `init` of NSObject takes no arguments and returns the initialised object.
        unsafe { msg_send![super(this), init] }
    }
}

/// The picture in `sample_buffer` and its time; `None` without one.
fn picture_of(sample_buffer: &CMSampleBuffer, size: (usize, usize)) -> Option<StreamPicture> {
    // SAFETY: two getters of a valid buffer.
    let (image, time) = unsafe {
        (
            sample_buffer.image_buffer()?,
            sample_buffer.presentation_time_stamp(),
        )
    };
    // A time without a scale is no time
    if time.timescale <= 0 {
        return None;
    }
    Some(StreamPicture {
        nv12: read_nv12(&image, size)?,
        time_ms: time.value as f64 * 1000.0 / f64::from(time.timescale),
    })
}

/// Copies both planes of `image` without the gaps between their lines; `None` when it is not a picture of `size`.
fn read_nv12(image: &CVPixelBuffer, (width, height): (usize, usize)) -> Option<Vec<u8>> {
    // SAFETY: the buffer is valid; the lock is released below, on every way out.
    let locked = unsafe { CVPixelBufferLockBaseAddress(image, CVPixelBufferLockFlags::ReadOnly) };
    // Without the lock the memory must not be read
    if locked != 0 {
        return None;
    }
    let mut nv12 = Vec::with_capacity(width * height * 3 / 2);
    let mut whole = CVPixelBufferGetPlaneCount(image) == 2;
    // Brightness, then the colours: half as many lines of the same length
    for (plane, lines) in [(0, height), (1, height / 2)] {
        let start = CVPixelBufferGetBaseAddressOfPlane(image, plane)
            .cast::<u8>()
            .cast_const();
        let stride = CVPixelBufferGetBytesPerRowOfPlane(image, plane);
        whole &= !start.is_null() && stride >= width && CVPixelBufferGetHeightOfPlane(image, plane) >= lines;
        // Another size than asked for
        if !whole {
            break;
        }
        // Line by line
        for line in 0..lines {
            // SAFETY: the plane has at least `lines` lines of `stride` bytes (checked above) and stays mapped while it is locked; `width`
            // bytes of a line fit its stride.
            nv12.extend_from_slice(unsafe { std::slice::from_raw_parts(start.add(line * stride), width) });
        }
    }
    // SAFETY: the lock above succeeded and nothing refers to the memory any more.
    unsafe { CVPixelBufferUnlockBaseAddress(image, CVPixelBufferLockFlags::ReadOnly) };
    whole.then_some(nv12)
}

/// The display that holds most of `area`.
fn display_of(area: &Rect<Physical>) -> PlatformResult<Screen> {
    let share = |screen: &Screen| {
        let common = area.intersect(&screen.info.bounds);
        common.width.max(0.0) * common.height.max(0.0)
    };
    screens()?
        .into_iter()
        .max_by(|a, b| share(a).total_cmp(&share(b)))
        .filter(|screen| share(screen) > 0.0)
        .ok_or_else(|| PlatformError::NotFound("a display with that area".to_owned()))
}

/// What ScreenCaptureKit delivers for `area` of `screen` in `size` pixels.
fn configuration(
    screen: &Screen,
    area: &Rect<Physical>,
    size: (usize, usize),
    fps: u32,
) -> Retained<SCStreamConfiguration> {
    let scale = screen.info.scale_factor;
    let bounds = &screen.info.bounds;
    // The OS counts in points from the corner of the display
    let source = CGRect::new(
        CGPoint::new((area.x - bounds.x) / scale, (area.y - bounds.y) / scale),
        CGSize::new(size.0 as f64 / scale, size.1 as f64 / scale),
    );
    // SAFETY: `new` returns a configuration with defaults; the setters take plain values and strings that live as long as the process.
    unsafe {
        let configuration = SCStreamConfiguration::new();
        configuration.setSourceRect(source);
        configuration.setWidth(size.0);
        configuration.setHeight(size.1);
        configuration.setMinimumFrameInterval(CMTime {
            value: 1,
            timescale: fps.clamp(1, 240).cast_signed(),
            flags: CMTimeFlags::Valid,
            epoch: 0,
        });
        configuration.setPixelFormat(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange);
        configuration.setColorMatrix(kCGDisplayStreamYCbCrMatrix_ITU_R_709_2);
        configuration.setColorSpaceName(kCGColorSpaceSRGB);
        configuration.setQueueDepth(DEPTH);
        configuration.setShowsCursor(false);
        configuration
    }
}

/// A running stream.
struct Stream {
    stream: Retained<SCStream>,
    /// Kept alive: ScreenCaptureKit holds its outputs weakly.
    _sink: Retained<ScreenSink>,
    shared: Arc<Shared>,
    size: (u32, u32),
}

// SAFETY: `SCStream` is thread-safe (its start and stop take completion handlers and the framework serialises them); the sink has
// thread-safe instance variables. The stream is used by one thread at a time (`&mut self`).
unsafe impl Send for Stream {}

impl ScreenStreamer for MacPlatform {
    fn start(&self, request: &ScreenStreamRequest) -> PlatformResult<Box<dyn ScreenStream>> {
        // Asking ScreenCaptureKit without the grant opens the system prompt, so it is refused before
        if !screen_recording_granted() {
            return Err(PlatformError::Permission("screen recording".to_owned()));
        }
        let screen = display_of(&request.area)?;
        let area = request.area.intersect(&screen.info.bounds);
        // Colours are stored for two by two pixels
        let even = |side: f64| (side.max(0.0) as usize) & !1;
        let size = (even(area.width), even(area.height));
        // Nothing to see
        if size.0 == 0 || size.1 == 0 {
            return Err(PlatformError::Invalid("the area is empty".to_owned()));
        }
        let filter = display_filter(Some(screen.cg_id), &request.hidden)?;
        let shared = Arc::new(Shared::default());
        let sink = ScreenSink::new(Arc::clone(&shared), size);
        // SAFETY: the filter and the configuration are valid; the delegate is kept alive by the stream below.
        let stream = unsafe {
            SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                &filter,
                &configuration(&screen, &area, size, request.fps),
                Some(ProtocolObject::from_ref(&*sink)),
            )
        };
        let output = ProtocolObject::from_ref(&*sink);
        // SAFETY: the sink implements the output protocol; a nil queue means ScreenCaptureKit's own serial queue.
        unsafe {
            stream.addStreamOutput_type_sampleHandlerQueue_error(output, SCStreamOutputType::Screen, None)
        }
        .map_err(|error| PlatformError::Io(format!("screen output: {}", error.localizedDescription())))?;
        let running = Stream {
            stream,
            _sink: sink,
            shared,
            size: (size.0 as u32, size.1 as u32),
        };
        start_stream(&running.stream)?;
        Ok(Box::new(running))
    }
}

impl ScreenStream for Stream {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn next(&mut self, timeout: Duration) -> PlatformResult<Option<StreamPicture>> {
        let is_quiet = |state: &mut State| state.pictures.is_empty() && state.failure.is_none();
        let waited = self
            .shared
            .ready
            .wait_timeout_while(self.shared.lock(), timeout, is_quiet);
        let mut state = waited.unwrap_or_else(PoisonError::into_inner).0;
        // What came before the end is still worth having
        match (state.pictures.pop_front(), &state.failure) {
            (Some(picture), _) => Ok(Some(picture)),
            (None, Some(reason)) => Err(PlatformError::Io(format!("the screen stream ended: {reason}"))),
            (None, None) => Ok(None),
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // One that the OS ended needs no stop; an error leaves nothing to do
        if self.shared.lock().failure.is_none() {
            let _ = stop_stream(&self.stream);
        }
    }
}
