//! The production adapters of the image tools over the platform bundle: the Models folder, the secret store, the HTTP
//! client and the picture converter. The ONNX model run is a seam that stays unwired (see `PlatformProcess`).
//!
//! Ported from: `$TS apps/desktop/src/main/{imaging-client,analyze-host}.ts` wiring.

use crate::ToolsImageDeps;
use crate::analyze_host::Analysis;
use crate::models::ModelDownloader;
use crate::remover::{ModelFile, RemoveProcess, RemoverFiles, RemoverOptions, RemoverStore};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};
use sx_platform::secure_store::SecureStore;
use sx_tools_data::analyze_image::{
    AiHttp, AiMethod, AiOptions, AiOptionsStore, AiRequest, AiSecrets, AnalysisOptionsView, AnalysisResult,
    Clock, ConnectionResult, HttpAnswer, ImageAnalysisService, ImageConverter, ImageFormat, KeyUpdates,
    ModelsResult,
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

/// The model run. The ONNX pre/post pipeline is not wired to the ML runtime yet: a removal answers a clear message.
pub struct PlatformProcess;

impl RemoveProcess for PlatformProcess {
    fn process(&self, _image: &[u8], _model_path: &str, _device: &str) -> Result<(Vec<u8>, String), String> {
        Err("This build cannot run ONNX models yet.".to_owned())
    }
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
            body: request.body.clone().unwrap_or_default().into_bytes(),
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
    options: MemoryAiOptions,
    clock: SystemClock,
}

impl PlatformAnalysis {
    /// Analysis over the HTTP client and the secret store.
    pub fn new(http: Arc<dyn HttpClient>, secrets: Arc<dyn SecureStore>) -> Self {
        Self {
            http: PlatformAiHttp(http),
            secrets: StoreSecrets(secrets),
            options: MemoryAiOptions::default(),
            clock: SystemClock,
        }
    }

    /// The service over the shared pieces.
    fn service(&self) -> ImageAnalysisService<'_> {
        ImageAnalysisService::new(
            &self.http,
            &self.secrets,
            &self.options,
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

/// The deps over the platform pieces; the Models folder is `<personal>/Models`.
pub fn platform_deps(
    fs: Arc<dyn FileSystem>,
    http: Arc<dyn HttpClient>,
    secrets: Arc<dyn SecureStore>,
    personal: &Path,
) -> ToolsImageDeps {
    ToolsImageDeps {
        files: Arc::new(PlatformRemoverFiles::new(
            Arc::clone(&fs),
            personal.join("Models"),
        )),
        process: Arc::new(PlatformProcess),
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
