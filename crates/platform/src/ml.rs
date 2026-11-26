//! `MlRuntime`: load an ONNX model and run it (architect §7.11). Original: none (the background-removal runtime is
//! a labelled rebuild addition). Ported from: `$TS packages/core/src/interfaces/ml.ts`.

use crate::error::PlatformResult;

/// Where a model comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelSource {
    /// Stable id.
    pub id: String,
    /// A file on disk.
    pub path: Option<String>,
    /// A download address.
    pub url: Option<String>,
    /// Expected SHA-256 of the file, lower-case hex.
    pub sha256: Option<String>,
}

/// Which device runs the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MlDevice {
    /// CPU.
    Cpu,
    /// GPU.
    Gpu,
}

/// A float tensor.
#[derive(Clone, Debug, PartialEq)]
pub struct Tensor {
    /// Flat values, row-major.
    pub data: Vec<f32>,
    /// Dimensions; their product is `data.len()`.
    pub dims: Vec<usize>,
}

/// The first input of a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlInput {
    /// Input name.
    pub name: String,
    /// Dimensions; 0 for dynamic ones.
    pub dimensions: Vec<usize>,
}

/// A loaded model.
pub trait MlSession: Send {
    /// The first input, when the runtime can tell.
    fn input(&self) -> Option<MlInput>;
    /// Runs the model; a tensor whose `dims` do not match its data is `Invalid`.
    fn run(&mut self, inputs: &[(String, Tensor)]) -> PlatformResult<Vec<(String, Tensor)>>;
}

/// Loads models.
pub trait MlRuntime: Send + Sync {
    /// Loads `model`; a missing file is `NotFound`, a checksum mismatch `Invalid`.
    fn load(&self, model: &ModelSource, device: MlDevice) -> PlatformResult<Box<dyn MlSession>>;
}
