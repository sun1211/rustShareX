//! `MlRuntime` on every OS: ONNX models run by ONNX Runtime through the `ort` crate (D5, ADR 0020).
//!
//! Original: none (the background-removal runtime is a labelled rebuild addition; the original's
//! `BackgroundRemovalService.CreateSession` used ONNX Runtime with DirectML). Ported from: `$TS
//! packages/node/src/onnx-ml-runtime.ts` (`createOnnxMlRuntime`, `gpuProviderFor`).
//!
//! The library is not linked: `ort` is built with `load-dynamic`, so the library ([`LIBRARY_NAME`]) is opened at run time from
//! the path in `ORT_DYLIB_PATH` (or, without the variable, found by the dynamic loader under its plain name). A model
//! source is judged before the library is touched, so a missing file, a source without a path and a checksum mismatch
//! never need it.

use crate::error::{PlatformError, PlatformResult};
use crate::ml::{MlDevice, MlInput, MlSession, ModelSource, Tensor};
use ort::environment::Environment;
use ort::session::Session;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, PoisonError};

/// The environment variable `ort` reads to find the ONNX Runtime library (named in ADR 0020).
const LIBRARY_VAR: &str = "ORT_DYLIB_PATH";

/// The library name tried when the variable is unset: the dynamic loader searches its own paths for it.
#[cfg(target_os = "macos")]
const LIBRARY_NAME: &str = "libonnxruntime.dylib";
/// The library name on Windows.
#[cfg(target_os = "windows")]
const LIBRARY_NAME: &str = "onnxruntime.dll";
/// The library name on Linux.
#[cfg(target_os = "linux")]
const LIBRARY_NAME: &str = "libonnxruntime.so";

/// The environment of this process, created by the first load that gets as far as the library and kept for the rest.
///
/// A failed attempt is not kept: the library may be put in place (or the variable set) before the next try.
static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);

/// The library path to open: the variable when it is set and not empty, else the plain library name.
fn library_path() -> String {
    // An empty value is as good as none (`ort` treats it the same way)
    match std::env::var(LIBRARY_VAR) {
        Ok(path) if !path.is_empty() => path,
        _ => LIBRARY_NAME.to_owned(),
    }
}

/// The environment, created on first use.
///
/// `ort` panics in some failure paths of its API set-up (for example a library older than the API it was built for), so
/// the creation runs under `catch_unwind` and a panic becomes an error: a platform call never panics.
fn environment() -> PlatformResult<Environment> {
    // A poisoned lock only means another thread panicked while creating; the slot is still empty or a whole environment
    let mut slot = ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner);
    // Created before: shared
    if let Some(environment) = slot.as_ref() {
        return Ok(environment.clone());
    }
    let path = library_path();
    // Opening the library and creating the environment are the two steps that can fail
    let created = catch_unwind(AssertUnwindSafe(|| {
        let builder = ort::environment::init_from(&path).map_err(|e| e.to_string())?;
        builder.build().map_err(|e| e.to_string())
    }));
    // Three outcomes: created, refused with a reason, or `ort` panicked
    match created {
        Ok(Ok(environment)) => {
            *slot = Some(environment.clone());
            Ok(environment)
        }
        // The text names the library and says why it could not be used
        Ok(Err(why)) => Err(PlatformError::Io(format!(
            "ONNX Runtime library ({path}): {why}; point {LIBRARY_VAR} at {LIBRARY_NAME}"
        ))),
        Err(_) => Err(PlatformError::Io(format!(
            "ONNX Runtime library ({path}) cannot be used by this build; point {LIBRARY_VAR} at a newer {LIBRARY_NAME}"
        ))),
    }
}

/// The lower-case hex SHA-256 of the file at `path`, read in blocks so a large model is never held whole.
fn file_sha256(path: &str) -> PlatformResult<String> {
    let mut file = std::fs::File::open(path).map_err(|e| io_error(path, &e))?;
    let mut hasher = Sha256::new();
    let mut block = vec![0_u8; 1024 * 1024];
    // Feed the hasher until the end of the file
    loop {
        let read = file.read(&mut block).map_err(|e| io_error(path, &e))?;
        // `0` is the end of the file
        if read == 0 {
            break;
        }
        hasher.update(block.get(..read).unwrap_or_default());
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// The platform error of a failed file call: a missing file is `NotFound`, anything else `Io`.
fn io_error(path: &str, error: &std::io::Error) -> PlatformError {
    // The name of the file is the only user-specific part and the caller already holds it
    if error.kind() == std::io::ErrorKind::NotFound {
        PlatformError::NotFound(format!("model file {path}"))
    } else {
        PlatformError::Io(format!("model file {path}: {error}"))
    }
}

/// Judges a source before the library is needed and returns the file path to load.
///
/// Only files on disk are loaded (`$TS`: "needs a model file path"); a pinned digest must be the file's.
fn checked_path(model: &ModelSource) -> PlatformResult<&str> {
    // 1. No path: a download address is no file either, and nothing is fetched here
    let Some(path) = model.path.as_deref() else {
        return Err(PlatformError::Invalid(
            "a model needs a file path; only files on disk are loaded".to_owned(),
        ));
    };
    // 2. The file must exist (also when no digest is pinned)
    if !std::path::Path::new(path).is_file() {
        return Err(PlatformError::NotFound(format!("model file {path}")));
    }
    // 3. A pinned digest must match the file's
    if let Some(want) = model.sha256.as_deref() {
        let got = file_sha256(path)?;
        // Lower-case hex is the contract; a capital letter in the pin is still the same digest
        if !got.eq_ignore_ascii_case(want) {
            return Err(PlatformError::Invalid(format!(
                "checksum of {} differs from the pinned one",
                model.id
            )));
        }
    }
    Ok(path)
}

/// The GPU provider of this OS (`$TS` `gpuProviderFor`): CoreML, DirectML or CUDA.
fn gpu_provider() -> ort::ep::ExecutionProviderDispatch {
    #[cfg(target_os = "macos")]
    let provider = ort::ep::CoreML::default().build();
    #[cfg(target_os = "windows")]
    let provider = ort::ep::DirectML::default().build();
    #[cfg(target_os = "linux")]
    let provider = ort::ep::CUDA::default().build();
    provider.error_on_failure()
}

/// The execution providers of the device: the CPU one is the default, the GPU one is [`gpu_provider`].
///
/// A GPU provider that cannot start must fail the load (`error_on_failure`), as the `$TS` GPU request does, so the
/// caller's `Auto` can fall back to the CPU; without it `ort` would silently run on the CPU and report a GPU.
fn session_for(environment: &Environment, path: &str, device: MlDevice) -> Result<Session, ort::Error> {
    let mut builder = Session::builder(environment)?;
    // Only the GPU request names a provider
    if device == MlDevice::Gpu {
        builder = builder.with_execution_providers([gpu_provider()])?;
    }
    builder.commit_from_file(path)
}

/// Loads `model` for `device`; the platform unit of each OS answers `MlRuntime::load` with it.
pub fn load(model: &ModelSource, device: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
    // 1. The source is judged first: none of these refusals needs the library
    let path = checked_path(model)?;
    // 2. The library, then the model
    let environment = environment()?;
    // A model the runtime rejects (not an ONNX file, an unsupported operator) is a bad request, not an I/O failure
    let session = catch_unwind(AssertUnwindSafe(|| session_for(&environment, path, device)))
        .map_err(|_| PlatformError::Io(format!("ONNX Runtime stopped while loading {}", model.id)))?
        .map_err(|e| PlatformError::Invalid(format!("model {} cannot be loaded: {e}", model.id)))?;
    Ok(Box::new(OrtSession { session }))
}

/// A model loaded by ONNX Runtime.
struct OrtSession {
    session: Session,
}

impl MlSession for OrtSession {
    fn input(&self) -> Option<MlInput> {
        let first = self.session.inputs().first()?;
        // A dynamic dimension is -1 for `ort`; the trait says 0 (like the original's non-positive values)
        let dimensions = first
            .dtype()
            .tensor_shape()
            .map(|shape| {
                shape
                    .iter()
                    .map(|dim| usize::try_from(*dim).unwrap_or(0))
                    .collect()
            })
            .unwrap_or_default();
        Some(MlInput {
            name: first.name().to_owned(),
            dimensions,
        })
    }

    fn run(&mut self, inputs: &[(String, Tensor)]) -> PlatformResult<Vec<(String, Tensor)>> {
        // 1. One float tensor per named input; a tensor whose dims do not fill its data is refused before the runtime
        let mut feeds = Vec::with_capacity(inputs.len());
        // Every input is checked and converted before anything runs
        for (name, tensor) in inputs {
            // The product of the dims is the number of values
            if tensor.dims.iter().product::<usize>() != tensor.data.len() {
                return Err(PlatformError::Invalid(format!(
                    "input {name}: {} values do not fill the dims {:?}",
                    tensor.data.len(),
                    tensor.dims
                )));
            }
            let value = ort::value::Tensor::from_array((tensor.dims.clone(), tensor.data.clone()))
                .map_err(|e| PlatformError::Invalid(format!("input {name}: {e}")))?;
            feeds.push((name.clone(), value));
        }
        // 2. Run; the runtime's own refusal (unknown input name, wrong rank) is an invalid request
        let outputs = self
            .session
            .run(feeds)
            .map_err(|e| PlatformError::Invalid(format!("the model did not run: {e}")))?;
        // 3. Float outputs come back by name; other element types have no tensor of this contract
        let mut answers = Vec::new();
        // Outputs come in the model's order
        for (name, value) in &outputs {
            // `$TS` reads every output as float32 data
            let Ok((shape, data)) = value.try_extract_tensor::<f32>() else {
                continue;
            };
            answers.push((
                name.to_owned(),
                Tensor {
                    data: data.to_vec(),
                    dims: shape
                        .iter()
                        .map(|dim| usize::try_from(*dim).unwrap_or(0))
                        .collect(),
                },
            ));
        }
        Ok(answers)
    }
}
