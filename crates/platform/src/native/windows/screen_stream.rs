//! `ScreenStreamer` on Windows: there is none, so the recorder uses FFmpeg's own screen device (`gdigrab`) (ADR 0025).

use super::WindowsPlatform;
use crate::capture::{ScreenStream, ScreenStreamRequest, ScreenStreamer};
use crate::error::{PlatformError, PlatformResult};

impl ScreenStreamer for WindowsPlatform {
    fn start(&self, _request: &ScreenStreamRequest) -> PlatformResult<Box<dyn ScreenStream>> {
        Err(PlatformError::Unsupported("capture.stream"))
    }
}
