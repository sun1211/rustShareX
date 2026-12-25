//! `MlRuntime` on macOS: the shared ONNX runtime (`native::common::ml`) with CoreML as the GPU.

use super::MacPlatform;
use crate::error::PlatformResult;
use crate::ml::{MlDevice, MlRuntime, MlSession, ModelSource};

impl MlRuntime for MacPlatform {
    fn load(&self, model: &ModelSource, device: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
        crate::native::common::ml::load(model, device)
    }
}
