//! `MlRuntime` on Windows: the shared ONNX runtime (`native::common::ml`) with DirectML as the GPU.

use super::WindowsPlatform;
use crate::error::PlatformResult;
use crate::ml::{MlDevice, MlRuntime, MlSession, ModelSource};

impl MlRuntime for WindowsPlatform {
    fn load(&self, model: &ModelSource, device: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
        crate::native::common::ml::load(model, device)
    }
}
