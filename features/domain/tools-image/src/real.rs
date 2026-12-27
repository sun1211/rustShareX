//! The production adapters of the image tools over the platform bundle: the Models folder, the secret store, the HTTP
//! client, the picture converter and the ONNX model run over the platform's ML runtime (see `PlatformProcess`).
//!
//! Ported from: `$TS apps/desktop/src/main/{imaging-client,analyze-host}.ts` wiring and
//! `apps/desktop/src/imaging/host.ts` (`removeBackground`).

use crate::ToolsImageDeps;
use crate::analyze_host::Analysis;
use crate::models::ModelDownloader;
use crate::remover::{ModelFile, RemoveProcess, RemoverFiles, RemoverOptions, RemoverStore};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use sx_platform::fs::FileSystem;
use sx_platform::ml::{
    MlDevice as PlatformDevice, MlInput, MlRuntime as PlatformMl, MlSession as PlatformSession, ModelSource,
    Tensor as PlatformTensor,
};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};
use sx_platform::secure_store::SecureStore;
use sx_tools_data::analyze_image::{
    AiHttp, AiMethod, AiOptions, AiOptionsStore, AiRequest, AiSecrets, AnalysisOptionsView, AnalysisResult,
    Clock, ConnectionResult, HttpAnswer, ImageAnalysisService, ImageConverter, ImageFormat, KeyUpdates,
    ModelsResult,
};
use sx_tools_image::{
    BackgroundRemovalDevice, MlDevice, MlError, MlRuntime, MlSession, RemovalInput, Tensor, load_session,
    remove_background,
};

/// The Models folder and pictures over the platform file system.
pub struct PlatformRemoverFiles {
    fs: Arc<dyn FileSystem>,
    /// The Models folder; `None` in sandbox mode, which has no folder to read or create.
    models: Option<PathBuf>,
}

impl PlatformRemoverFiles {
    /// Files over `fs` with the Models folder at `models`.
    pub fn new(fs: Arc<dyn FileSystem>, models: PathBuf) -> Self {
        Self {
            fs,
            models: Some(models),
        }
    }

    /// Files over `fs` for a `-sandbox` run: no Models folder, so nothing is created or read there (F-APP-07).
    pub fn sandboxed(fs: Arc<dyn FileSystem>) -> Self {
        Self { fs, models: None }
    }
}

impl RemoverFiles for PlatformRemoverFiles {
    fn models_folder(&self) -> Option<String> {
        self.models
            .as_ref()
            .map(|models| models.to_string_lossy().into_owned())
    }

    fn list_models(&self) -> Vec<ModelFile> {
        // Sandbox mode has no folder, and none is created for it
        let Some(models) = self.models.as_ref() else {
            return Vec::new();
        };
        // The folder is created when missing so the user has a place to drop models
        let _ = self.fs.create_dir_all(models);
        let entries = self.fs.list(models).unwrap_or_default();
        entries
            .into_iter()
            .map(|e| {
                let size = self.fs.stat(&models.join(&e.name)).map(|s| s.size).unwrap_or(0);
                ModelFile {
                    name: e.name,
                    size,
                    is_dir: e.is_dir,
                }
            })
            .collect()
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.fs.read(Path::new(path)).map_err(|e| e.to_string())
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.fs
            .write_atomic(Path::new(path), bytes, false)
            .map_err(|e| e.to_string())
    }
}

/// A model loaded on the platform's ML runtime, as the removal pipeline runs it.
struct LoadedModel {
    /// The platform session; running needs it exclusively, the pipeline only shares it.
    session: Mutex<Box<dyn PlatformSession>>,
    /// The first input of the model, when the runtime could tell.
    input: Option<MlInput>,
}

impl MlSession for LoadedModel {
    fn run(&self, input_name: &str, input: &Tensor) -> Result<Vec<Tensor>, MlError> {
        // The pipeline counts dimensions as signed, the platform as unsigned; a negative one is no tensor
        let dims = input
            .dims
            .iter()
            .map(|dim| usize::try_from(*dim))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| MlError("The input tensor has a negative dimension.".to_owned()))?;
        let feed = PlatformTensor {
            data: input.data.clone(),
            dims,
        };
        let outputs = self
            .session
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .run(&[(input_name.to_owned(), feed)])
            .map_err(|e| MlError(e.to_string()))?;
        // The outputs keep the model's order: the first one is the mask
        Ok(outputs
            .into_iter()
            .map(|(_, tensor)| Tensor {
                data: tensor.data,
                dims: tensor
                    .dims
                    .iter()
                    .map(|dim| i64::try_from(*dim).unwrap_or(i64::MAX))
                    .collect(),
            })
            .collect())
    }
}

/// Loads the model files the pipeline names through the platform's ML runtime.
struct RuntimeAdapter<'a>(&'a dyn PlatformMl);

impl MlRuntime for RuntimeAdapter<'_> {
    type Session = LoadedModel;

    fn load(&self, model: &str, device: MlDevice) -> Result<LoadedModel, MlError> {
        // `$TS` names the model by its path: `{ id: modelPath, path: modelPath }`
        let source = ModelSource {
            id: model.to_owned(),
            path: Some(model.to_owned()),
            ..ModelSource::default()
        };
        // The pipeline's device is the platform's device
        let device = match device {
            MlDevice::Gpu => PlatformDevice::Gpu,
            MlDevice::Cpu => PlatformDevice::Cpu,
        };
        let session = self.0.load(&source, device).map_err(|e| MlError(e.to_string()))?;
        Ok(LoadedModel {
            input: session.input(),
            session: Mutex::new(session),
        })
    }
}

/// The loaded model of the last removal, with the key it was loaded for and the device it really runs on.
struct CachedModel {
    /// `<model path>|<device>`: a different model or device replaces the session.
    key: String,
    session: LoadedModel,
    /// "CPU", "GPU" or "CPU (GPU unavailable)".
    execution_device: String,
}

/// The model run over the platform's ML runtime (flow 15 §9): the picture is resized to the model input, normalised, run,
/// and the first output becomes the alpha of the picture. `Auto` tries the GPU, then the CPU, and reports which ran.
///
/// The last model stays loaded (loading takes seconds); a different model or device replaces it, as in `$TS`
/// (`imaging/host.ts`). One removal runs at a time.
pub struct PlatformProcess {
    ml: Arc<dyn PlatformMl>,
    cached: Mutex<Option<CachedModel>>,
}

impl PlatformProcess {
    /// A run over `ml`; no model is loaded before the first removal.
    pub fn new(ml: Arc<dyn PlatformMl>) -> Self {
        Self {
            ml,
            cached: Mutex::new(None),
        }
    }
}

/// The device a window's name asks for: `GPU`, `CPU`, anything else is `Auto`.
fn device_of(name: &str) -> BackgroundRemovalDevice {
    match name {
        "GPU" => BackgroundRemovalDevice::Gpu,
        "CPU" => BackgroundRemovalDevice::Cpu,
        _ => BackgroundRemovalDevice::Auto,
    }
}

impl RemoveProcess for PlatformProcess {
    fn process(&self, image: &[u8], model_path: &str, device: &str) -> Result<(Vec<u8>, String), String> {
        // 1. An unreadable picture cannot be processed
        let source =
            sx_codecs::decode_image(image, true).map_err(|_| "The image could not be decoded".to_owned())?;
        // 2. The kept model when it is the same file on the same device, else the old one is released and the new one loaded
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        let key = format!("{model_path}|{device}");
        // The kept model when the key matches, else a load (Auto tries the GPU first)
        let model = match cached.take().filter(|kept| kept.key == key) {
            Some(kept) => kept,
            None => {
                let loaded = load_session(&RuntimeAdapter(self.ml.as_ref()), model_path, device_of(device))
                    .map_err(|e| e.to_string())?;
                CachedModel {
                    key,
                    session: loaded.session,
                    execution_device: loaded.execution_device,
                }
            }
        };
        // 3. Run, then keep the model for the next removal whatever the outcome
        let outcome = remove_with(&model.session, &source);
        let execution_device = model.execution_device.clone();
        *cached = Some(model);
        outcome.map(|png| (png, execution_device))
    }
}

/// Runs the removal on a loaded model and encodes the result as a PNG (zlib level 1, the `$TS` setting for speed).
fn remove_with(model: &LoadedModel, source: &sx_raster::RgbaImage) -> Result<Vec<u8>, String> {
    // A runtime that cannot describe the model input cannot be used
    let Some(input) = model.input.as_ref() else {
        return Err("The ONNX runtime did not report the model input.".to_owned());
    };
    let removal = RemovalInput {
        input_name: input.name.clone(),
        // The platform says 0 for a dynamic dimension; the pipeline treats 0 and -1 alike
        dimensions: input
            .dimensions
            .iter()
            .map(|dim| i64::try_from(*dim).unwrap_or(0))
            .collect(),
    };
    let result = remove_background(source, model, &removal).map_err(|e| e.to_string())?;
    let options = sx_codecs::PngOptions {
        compression_level: 1,
        ..sx_codecs::PngOptions::default()
    };
    sx_codecs::encode_png(&result, &options)
        .ok()
        .and_then(|encoded| encoded.bytes)
        .ok_or_else(|| "The result could not be encoded as a PNG.".to_owned())
}

/// The remover options kept for the session.
pub struct MemoryRemoverStore(Mutex<RemoverOptions>);

impl Default for MemoryRemoverStore {
    fn default() -> Self {
        Self(Mutex::new(RemoverOptions {
            selected_model_file_name: String::new(),
            selected_device: "Auto".to_owned(),
        }))
    }
}

impl RemoverStore for MemoryRemoverStore {
    fn get(&self) -> RemoverOptions {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set(&self, options: RemoverOptions) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = options;
    }
}

/// The wall clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }
}

/// Sends the provider requests through the platform HTTP client.
struct PlatformAiHttp(Arc<dyn HttpClient>);

impl AiHttp for PlatformAiHttp {
    fn send(&self, request: &AiRequest, timeout_ms: u64) -> Result<HttpAnswer, String> {
        let http = HttpRequest {
            // The request method decides which HTTP verb is sent
            method: match request.method {
                AiMethod::Get => "GET".to_owned(),
                AiMethod::Post => "POST".to_owned(),
            },
            url: request.url.clone(),
            headers: request.headers.clone(),
            body: request.body.clone().unwrap_or_default().into_bytes().into(),
            timeout_ms: Some(timeout_ms),
            follow_redirects: true,
        };
        let answer = self
            .0
            .request(&http, &HttpOptions::default())
            .map_err(|_| "The AI service could not be reached. Check your internet connection.".to_owned())?;
        Ok(HttpAnswer {
            status: answer.status,
            body: String::from_utf8_lossy(&answer.body).into_owned(),
        })
    }
}

/// The API keys in the secret store.
struct StoreSecrets(Arc<dyn SecureStore>);

impl AiSecrets for StoreSecrets {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).ok().flatten()
    }

    fn set(&self, name: &str, value: &str) {
        let _ = self.0.set(name, value);
    }

    fn delete(&self, name: &str) {
        let _ = self.0.delete(name);
    }
}

/// The AI options kept for the session.
#[derive(Default)]
struct MemoryAiOptions(Mutex<AiOptions>);

impl AiOptionsStore for MemoryAiOptions {
    fn get(&self) -> AiOptions {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set(&self, options: AiOptions) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = options;
    }
}

/// Where [`PlatformAnalysis`] keeps its options: in memory unless the app gives it a store.
pub type SharedAiOptions = Arc<dyn AiOptionsStore + Send + Sync>;

/// Re-encodes a picture as the provider wants it.
struct CodecConverter;

impl ImageConverter for CodecConverter {
    fn convert(&self, bytes: &[u8], format: ImageFormat) -> Option<Vec<u8>> {
        let image = sx_codecs::decode_image(bytes, true).ok()?;
        match format {
            ImageFormat::Jpeg => Some(sx_codecs::encode_jpeg(&image, &sx_codecs::JpegOptions::default())),
            ImageFormat::Png => sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
                .ok()
                .and_then(|r| r.bytes),
        }
    }
}

/// Analyze image over the platform: a service is built per call over the shared pieces.
pub struct PlatformAnalysis {
    http: PlatformAiHttp,
    secrets: StoreSecrets,
    options: SharedAiOptions,
    clock: SystemClock,
}

impl PlatformAnalysis {
    /// Analysis over the HTTP client and the secret store.
    pub fn new(http: Arc<dyn HttpClient>, secrets: Arc<dyn SecureStore>) -> Self {
        Self {
            http: PlatformAiHttp(http),
            secrets: StoreSecrets(secrets),
            options: Arc::new(MemoryAiOptions::default()),
            clock: SystemClock,
        }
    }

    /// The same analysis keeping its options in `store` (the app's settings document) instead of in memory.
    #[must_use]
    pub fn with_options(mut self, store: SharedAiOptions) -> Self {
        self.options = store;
        self
    }

    /// The service over the shared pieces.
    fn service(&self) -> ImageAnalysisService<'_> {
        ImageAnalysisService::new(
            &self.http,
            &self.secrets,
            self.options.as_ref(),
            &CodecConverter,
            &self.clock,
        )
    }
}

impl Analysis for PlatformAnalysis {
    fn view(&self) -> AnalysisOptionsView {
        self.service().view()
    }

    fn save(&self, options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView {
        self.service().save(options, keys)
    }

    fn set_prompt(&self, prompt: &str) {
        self.service().set_prompt(prompt);
    }

    fn analyze(&self, image: &[u8], prompt: &str) -> AnalysisResult {
        self.service().analyze(image, prompt)
    }

    fn test_connection(&self, options: &AiOptions, keys: &KeyUpdates) -> ConnectionResult {
        self.service().test_connection(options, keys)
    }

    fn load_models(&self, options: &AiOptions, keys: &KeyUpdates) -> ModelsResult {
        self.service().load_models(options, keys)
    }
}

/// The deps over the platform pieces; the Models folder is `<personal>/Models` and the models run on `ml`.
pub fn platform_deps(
    fs: Arc<dyn FileSystem>,
    http: Arc<dyn HttpClient>,
    secrets: Arc<dyn SecureStore>,
    ml: Arc<dyn PlatformMl>,
    personal: &Path,
) -> ToolsImageDeps {
    ToolsImageDeps {
        files: Arc::new(PlatformRemoverFiles::new(
            Arc::clone(&fs),
            personal.join("Models"),
        )),
        process: Arc::new(PlatformProcess::new(ml)),
        store: Arc::new(MemoryRemoverStore::default()),
        clock: Arc::new(SystemClock),
        analysis: Arc::new(PlatformAnalysis::new(Arc::clone(&http), secrets)),
        downloader: ModelDownloader::new(http, fs),
        manifest: Vec::new(),
    }
}

/// An outside that does nothing, for headless runs.
pub struct NoIo;

impl crate::host::ToolsImageIo for NoIo {
    fn region_png(&self) -> Option<Vec<u8>> {
        None
    }
    fn pick_image(&self) -> Option<String> {
        None
    }
    fn pick_save_path(&self, _suggested_name: &str) -> Option<String> {
        None
    }
    fn open_url(&self, _url: &str) {}
    fn open_folder(&self, _path: &str) {}
    fn copy_text(&self, _text: &str) {}
    fn play_sound(&self) {}
}
