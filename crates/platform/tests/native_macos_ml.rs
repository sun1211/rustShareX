//! D5: the native macOS `Platform` has a real ONNX runtime (`ort` with `load-dynamic`, ADR 0014).
//!
//! Spec (cited per test): `docs/adr/0014-ocr-engines-per-os.md` ("ONNX (`ort`) loaded dynamically (`load-dynamic`) for
//! background removal"), the `MlRuntime` / `MlSession` traits in `crates/platform/src/ml.rs`, the contract suite
//! `contract::ml_runtime` and the `$TS` runtime contract (`git show 6f1119d1:packages/node/src/onnx-ml-runtime.ts`,
//! `git show 6f1119d1:packages/node/test/onnx-ml-runtime.test.ts`), run on `fixtures/models/tiny-mask.onnx`.
//!
//! The ONNX Runtime library is not linked: `ort`'s `load-dynamic` feature loads `libonnxruntime.dylib` at run time from
//! the path in the environment variable `ORT_DYLIB_PATH` (named in the RS6 spike, `git show
//! c3201780^:spikes/rs6-ocr-ml/src/bin/bgremove.rs`, and in the `ort` documentation). The tests that run the model need
//! it and FAIL with a clear message when the variable is unset or the file is absent; they never download it. The three
//! source refusals (no path, missing file, checksum mismatch) need no library: the runtime must judge the model source
//! before it touches the library.
//!
//! Needs a macOS desktop session. Run: `ORT_DYLIB_PATH=/path/to/libonnxruntime.dylib cargo test -p sx-platform
//! --features native-tests --test native_macos_ml`.
#![cfg(all(target_os = "macos", feature = "native-tests"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sha2::{Digest, Sha256};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use sx_platform::bundle::Platform;
use sx_platform::contract;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::ml::{MlDevice, MlInput, MlRuntime, MlSession, ModelSource, Tensor};
use sx_platform::native::platform::{NativeConfig, platform};

/// The environment variable `ort` (`load-dynamic`) reads to find `libonnxruntime.dylib`.
const LIBRARY_VAR: &str = "ORT_DYLIB_PATH";

/// The `$TS` fixture model (`packages/node/test/fixtures/tiny-mask.onnx`, 139 bytes): input `input` 1x3x8x8, one
/// `ReduceMean` over the channel axis, output `mask` 1x1x8x8.
const MODEL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/models/tiny-mask.onnx"
);

/// SHA-256 of the fixture file, lower-case hex (`shasum -a 256 fixtures/models/tiny-mask.onnx`).
const MODEL_SHA256: &str = "ae0d613d73da2370f5aa9e3b5e14eaa5da9dd5130f2bb786b523896183eaa89d";

/// The same digest with its last digit changed: a near miss, so only a full comparison tells them apart.
const WRONG_SHA256: &str = "ae0d613d73da2370f5aa9e3b5e14eaa5da9dd5130f2bb786b523896183eaa89e";

/// The bundle is built once: only one global hotkey manager can exist in a process.
static PLATFORM: OnceLock<Platform> = OnceLock::new();

/// The ONNX runtime of the native macOS platform bundle.
fn native() -> &'static dyn MlRuntime {
    // The immutable bundle is cached (one hotkey manager per process, so it cannot be rebuilt per test)
    let bundle = PLATFORM.get_or_init(|| {
        platform(&NativeConfig {
            user_name: "tester".to_owned(),
            secure_service: "ShareX-native-ml-test".to_owned(),
            instance_id: "native-ml-test".to_owned(),
            history_db: None,
            guard: None,
        })
        .expect("the macOS platform builds")
    });
    bundle.ml.as_ref()
}

/// Fails the test with a clear message unless `ORT_DYLIB_PATH` names an existing file; nothing is ever downloaded.
fn require_runtime_library() {
    // The variable must be set: the library is supplied by the machine's owner
    let Some(value) = std::env::var_os(LIBRARY_VAR) else {
        panic!(
            "{LIBRARY_VAR} is not set: point it at libonnxruntime.dylib (ONNX Runtime for macOS) to run the model \
             tests; they never download it"
        );
    };
    // A path that is no file would only fail later with a less helpful message
    assert!(
        Path::new(&value).is_file(),
        "{LIBRARY_VAR}={value:?} is not a file: point it at libonnxruntime.dylib (ONNX Runtime for macOS)"
    );
}

/// The fixture model as a file source, with the digest the caller wants checked.
fn model(sha256: Option<&str>) -> ModelSource {
    ModelSource {
        id: "tiny-mask".to_owned(),
        path: Some(
            Path::new(MODEL)
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        ),
        url: None,
        sha256: sha256.map(str::to_owned),
    }
}

/// A source whose file is not there: the fixture folder, a name that does not exist (`$TS` `missing.onnx`).
fn missing_model() -> ModelSource {
    let folder: PathBuf = Path::new(MODEL)
        .canonicalize()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    ModelSource {
        id: "missing".to_owned(),
        path: Some(folder.join("missing.onnx").to_string_lossy().into_owned()),
        url: None,
        sha256: None,
    }
}

/// What a refusal answered: the error, or `None` when the load went through.
fn refusal(runtime: &dyn MlRuntime, source: &ModelSource) -> Option<PlatformError> {
    // `Box<dyn MlSession>` has no `Debug`, so only the error is kept
    runtime.load(source, MlDevice::Cpu).err()
}

/// `$TS` "a ... missing file is refused": a file that does not exist is `NotFound`.
fn check_missing_file(runtime: &dyn MlRuntime) {
    let error = refusal(runtime, &missing_model());
    // Not `Unsupported` (the placeholder), not `Invalid` or `Io`: the trait names `NotFound` for it
    assert!(
        matches!(error, Some(PlatformError::NotFound(_))),
        "a missing model file must be NotFound: {error:?}"
    );
}

/// `$TS` "a model without a file path ... is refused": only files on disk are loaded, so a source with no `path`
/// (an id alone, or an id with a download address) is `Invalid`.
fn check_no_path(runtime: &dyn MlRuntime) {
    // 1. An id and nothing else (the `$TS` case `{ id: "x" }`)
    let bare = ModelSource {
        id: "x".to_owned(),
        ..ModelSource::default()
    };
    let error = refusal(runtime, &bare);
    assert!(
        matches!(error, Some(PlatformError::Invalid(_))),
        "a model without a path must be Invalid: {error:?}"
    );
    // 2. A download address is no file path either (`$TS`: "Only files on disk are loaded here"); no network is used
    let remote = ModelSource {
        id: "x".to_owned(),
        url: Some("https://example.invalid/tiny-mask.onnx".to_owned()),
        ..ModelSource::default()
    };
    let error = refusal(runtime, &remote);
    assert!(
        matches!(error, Some(PlatformError::Invalid(_))),
        "a url-only model must be Invalid: {error:?}"
    );
}

/// Trait doc (`ml.rs`): "a checksum mismatch `Invalid`", also when the digest differs only in its last digit.
fn check_bad_checksum(runtime: &dyn MlRuntime) {
    let error = refusal(runtime, &model(Some(WRONG_SHA256)));
    assert!(
        matches!(error, Some(PlatformError::Invalid(_))),
        "a checksum mismatch must be Invalid: {error:?}"
    );
}

/// The other half of the checksum rule: the right digest of the file loads (so a runtime that refuses every digest is
/// caught) and the session describes its input.
fn check_matching_checksum(runtime: &dyn MlRuntime) {
    let session = runtime
        .load(&model(Some(MODEL_SHA256)), MlDevice::Cpu)
        .expect("the model loads with its own digest");
    assert!(
        session.input().is_some(),
        "the loaded session describes its input"
    );
}

/// The exact `$TS` case `onnx-ml-runtime.test.ts` "loads a model on the CPU, reports its input and runs it (mean over
/// the three channels)": input `{ name "input", dims [1,3,8,8] }`; the channel planes 0, 3 and 6 average to 3 in the
/// output `mask`, dims `[1,1,8,8]`, all 64 values 3.
fn check_tiny_mask(runtime: &dyn MlRuntime) {
    // 1. Load on the CPU and read the input description
    let mut session = runtime
        .load(&model(None), MlDevice::Cpu)
        .expect("the tiny-mask model loads");
    let input = session.input();
    assert_eq!(
        input,
        Some(MlInput {
            name: "input".to_owned(),
            dimensions: vec![1, 3, 8, 8]
        }),
        "input name and dimensions"
    );
    // 2. Three planes of 64 values: channel 0 stays 0, channel 1 is 3, channel 2 is 6 (`data.fill(3, 64, 128)` ...)
    let mut data = vec![0.0_f32; 192];
    data[64..128].fill(3.0);
    data[128..192].fill(6.0);
    let inputs = [(
        "input".to_owned(),
        Tensor {
            data,
            dims: vec![1, 3, 8, 8],
        },
    )];
    // 3. Run and pick the output named `mask`
    let outputs = session.run(&inputs).expect("the model runs");
    let mask = outputs.iter().find(|(name, _)| name == "mask");
    // No output of that name: say what the model returned instead
    let Some((_, mask)) = mask else {
        let names: Vec<_> = outputs.iter().map(|(name, _)| name.as_str()).collect();
        panic!("the output named mask is missing; the model answered {names:?}");
    };
    // 4. The mean over the channel axis: one plane of 8x8, every value (0 + 3 + 6) / 3 = 3
    assert_eq!(mask.dims, vec![1, 1, 8, 8], "output dims");
    assert_eq!(mask.data, vec![3.0_f32; 64], "output values");
}

/// A check of one rule, run on a runtime.
type Check = fn(&dyn MlRuntime);

/// A deliberate defect of the control runtime, one per check that must catch it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// Behaves like the spec.
    None,
    /// The mean is off by one.
    WrongValues,
    /// Reports a 1x3x8x16 input.
    WrongInputDims,
    /// Accepts any digest.
    IgnoresChecksum,
    /// Answers a missing file with a session.
    LoadsMissingFile,
    /// Answers a source without a path with a session.
    LoadsPathless,
}

/// The control runtime: the `tiny-mask` model computed in plain Rust and the three source rules of the trait, with an
/// optional [`Fault`]. It proves the checks above can pass and can fail; it is never the unit under test.
struct Reference {
    fault: Fault,
}

/// The session of [`Reference`].
struct ReferenceSession {
    fault: Fault,
}

impl MlRuntime for Reference {
    fn load(&self, model: &ModelSource, _device: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
        // The bytes of the file, when there is a path and the file can be read
        let bytes = model.path.as_ref().and_then(|path| std::fs::read(path).ok());
        // 1. No path: only files on disk are loaded
        if model.path.is_none() && self.fault != Fault::LoadsPathless {
            return Err(PlatformError::Invalid("a model needs a file path".to_owned()));
        }
        // 2. A path to nothing: not found
        if model.path.is_some() && bytes.is_none() && self.fault != Fault::LoadsMissingFile {
            return Err(PlatformError::NotFound("model file".to_owned()));
        }
        // 3. A pinned digest must match the file
        if let (Some(want), Some(bytes)) = (&model.sha256, &bytes)
            && self.fault != Fault::IgnoresChecksum
            && *want != format!("{:x}", Sha256::digest(bytes))
        {
            // The digest of the bytes read differs from the pinned one
            return Err(PlatformError::Invalid("checksum differs".to_owned()));
        }
        Ok(Box::new(ReferenceSession { fault: self.fault }))
    }
}

impl MlSession for ReferenceSession {
    fn input(&self) -> Option<MlInput> {
        // The last dimension is wrong under the `WrongInputDims` fault
        let width = if self.fault == Fault::WrongInputDims {
            16
        } else {
            8
        };
        Some(MlInput {
            name: "input".to_owned(),
            dimensions: vec![1, 3, 8, width],
        })
    }

    fn run(&mut self, inputs: &[(String, Tensor)]) -> PlatformResult<Vec<(String, Tensor)>> {
        // A tensor whose data does not fill its dims is Invalid
        for (_, tensor) in inputs {
            // The product of the dims is the number of values
            if tensor.dims.iter().product::<usize>() != tensor.data.len() {
                return Err(PlatformError::Invalid("dims do not match data".to_owned()));
            }
        }
        let (_, input) = inputs
            .first()
            .ok_or_else(|| PlatformError::Invalid("no input".to_owned()))?;
        // Mean over the three channel planes of 64 values
        let skew = if self.fault == Fault::WrongValues {
            1.0
        } else {
            0.0
        };
        let data = (0..64)
            .map(|i| (input.data[i] + input.data[64 + i] + input.data[128 + i]) / 3.0 + skew)
            .collect();
        Ok(vec![(
            "mask".to_owned(),
            Tensor {
                data,
                dims: vec![1, 1, 8, 8],
            },
        )])
    }
}

/// The message of the panic a check raised, or `None` when it passed.
fn panic_message(run: impl FnOnce()) -> Option<String> {
    // The checks only read a runtime, so a half-run one cannot leave broken state behind
    let outcome = catch_unwind(AssertUnwindSafe(run));
    // A panic carries a `String` (formatted) or a `&str` (literal)
    outcome.err().map(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()
    })
}

/// Covers: [D5][F-ML-CONTRACT] D5 (docs/plan/v3/06-parity-map-and-next-steps.md:610): "contract suites pass
/// natively"; `contract::ml_runtime` (crates/platform/src/contract/engines.rs:52): a missing model is `NotFound`, a
/// wrong checksum `Invalid`, the good model loads, describes its input, runs a matching tensor and refuses one whose
/// data does not fill its dims.
#[test]
fn native_ml_passes_the_contract_suite() {
    // The good model needs the runtime library
    require_runtime_library();
    // The native runtime must answer the sources, not the placeholder's `Unsupported` (names the cause when red)
    let probe = refusal(native(), &missing_model());
    assert!(
        !matches!(probe, Some(PlatformError::Unsupported(_))),
        "the native macOS platform still answers Unsupported for ML: {probe:?}"
    );
    // The suite takes a good model, a missing one and one with a wrong digest
    contract::ml_runtime(
        native(),
        &model(None),
        &missing_model(),
        Some(&model(Some(WRONG_SHA256))),
    );
}

/// Covers: [D5][F-T-17][FS-15-09] `$TS onnx-ml-runtime.test.ts` "loads a model on the CPU, reports its input and runs
/// it (mean over the three channels)": input `input` [1,3,8,8]; planes 0/3/6 give the output `mask` [1,1,8,8] with
/// every value 3.
#[test]
fn native_ml_runs_the_tiny_mask_model_like_the_ts_runtime() {
    // The model runs inside the runtime library
    require_runtime_library();
    check_tiny_mask(native());
}

/// Covers: [D5][F-T-17][FS-15-09] `$TS onnx-ml-runtime.test.ts` "a ... missing file is refused" and `MlRuntime::load`
/// (crates/platform/src/ml.rs:57) "a missing file is `NotFound`". Needs no library: the file is judged first.
#[test]
fn a_missing_model_file_is_not_found() {
    check_missing_file(native());
}

/// Covers: [D5][F-T-17][FS-15-09] `$TS onnx-ml-runtime.test.ts` "a model without a file path ... is refused"
/// (`needs a model file path`). Needs no library: the source is judged first.
#[test]
fn a_model_without_a_file_path_is_invalid() {
    check_no_path(native());
}

/// Covers: [D5][F-ML-CONTRACT] `MlRuntime::load` (crates/platform/src/ml.rs:57) "a checksum mismatch `Invalid`".
/// Needs no library: the digest is judged before the model is handed to the runtime.
#[test]
fn a_checksum_mismatch_is_invalid() {
    check_bad_checksum(native());
}

/// Covers: [D5][F-ML-CONTRACT] the matching digest of the same rule: the model loads when its SHA-256 is the file's.
#[test]
fn a_matching_checksum_loads_the_model() {
    // Loading goes through the runtime library
    require_runtime_library();
    check_matching_checksum(native());
}

/// Control (green): the checks above pass on a runtime that follows the spec, so a red native run points at the native
/// runtime and not at the checks.
#[test]
fn the_checks_pass_on_a_runtime_that_follows_the_spec() {
    let reference = Reference { fault: Fault::None };
    // Every check, in the order of the native tests
    check_missing_file(&reference);
    check_no_path(&reference);
    check_bad_checksum(&reference);
    check_matching_checksum(&reference);
    check_tiny_mask(&reference);
    // The contract suite with the sources the native test hands it
    contract::ml_runtime(
        &reference,
        &model(None),
        &missing_model(),
        Some(&model(Some(WRONG_SHA256))),
    );
}

/// Control (break-it): each check fails, with its own message, on a runtime that breaks the rule it guards.
#[test]
fn each_check_fails_on_a_runtime_that_breaks_its_rule() {
    // (defect, the check that must catch it, a word of the message it must give)
    let table: [(Fault, Check, &str); 5] = [
        (Fault::WrongValues, check_tiny_mask, "output values"),
        (
            Fault::WrongInputDims,
            check_tiny_mask,
            "input name and dimensions",
        ),
        (Fault::IgnoresChecksum, check_bad_checksum, "checksum mismatch"),
        (Fault::LoadsMissingFile, check_missing_file, "missing model file"),
        (Fault::LoadsPathless, check_no_path, "without a path"),
    ];
    // One runtime per defect
    for (fault, check, needle) in table {
        let message = panic_message(|| check(&Reference { fault }));
        // The check must fail, and for the reason it guards
        assert!(
            message.as_deref().is_some_and(|m| m.contains(needle)),
            "{fault:?} was not caught by its check (message: {message:?})"
        );
    }
}
