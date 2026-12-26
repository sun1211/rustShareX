//! `MlRuntime` on Linux: the shared ONNX runtime (`native::common::ml`) with CUDA as the GPU.

use super::LinuxPlatform;
use crate::error::PlatformResult;
use crate::ml::{MlDevice, MlRuntime, MlSession, ModelSource};

impl MlRuntime for LinuxPlatform {
    fn load(&self, model: &ModelSource, device: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
        crate::native::common::ml::load(model, device)
    }
}
