//! `ScreenStreamer` on Linux: there is none, so the recorder uses FFmpeg's own screen device (`x11grab`) (ADR 0025).

use super::LinuxPlatform;
use crate::capture::{ScreenStream, ScreenStreamRequest, ScreenStreamer};
use crate::error::{PlatformError, PlatformResult};

impl ScreenStreamer for LinuxPlatform {
    fn start(&self, _request: &ScreenStreamRequest) -> PlatformResult<Box<dyn ScreenStream>> {
        Err(PlatformError::Unsupported("capture.stream"))
    }
}
