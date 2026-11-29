//! The background remover service: the Models folder, the chosen model and device, one removal and the save target.
//!
//! Original: `BackgroundRemoverViewModel`, `BackgroundRemovalService` (flow 15 §9). Ported from:
//! `$TS packages/core/src/services/background-remover-service.ts`. The user's own `.onnx` models live in the Models
//! folder; the inference itself runs behind [`RemoveProcess`] (the ML runtime on the CPU pool).

use sx_tools_data::analyze_image::Clock;
use sx_tools_image::{BackgroundRemovalModel, model_display_name};

/// One entry of the Models folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFile {
    /// The file name.
    pub name: String,
    /// The size in bytes.
    pub size: u64,
    /// Whether the entry is a folder.
    pub is_dir: bool,
}

/// The files the remover touches.
pub trait RemoverFiles {
    /// `<personal>/Models`, `None` in sandbox mode (no folder to read).
    fn models_folder(&self) -> Option<String>;
    /// The entries of the Models folder, which is created when missing.
    fn list_models(&self) -> Vec<ModelFile>;
    /// Reads a picture.
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
    /// Writes the result.
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String>;
}

/// Runs one removal: the encoded picture, the model file and the device name; gives the PNG and the device used.
pub trait RemoveProcess {
    /// Runs the model.
    fn process(&self, image: &[u8], model_path: &str, device: &str) -> Result<(Vec<u8>, String), String>;
}

/// The saved remover options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoverOptions {
    /// The selected model file name, empty for none.
    pub selected_model_file_name: String,
    /// `Auto`, `GPU` or `CPU`.
    pub selected_device: String,
}

/// Where the options are saved.
pub trait RemoverStore {
    /// The current options.
    fn get(&self) -> RemoverOptions;
    /// Replaces the options.
    fn set(&self, options: RemoverOptions);
}

/// A model as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelEntry {
    /// Full path.
    pub file_path: String,
    /// File name.
    pub file_name: String,
    /// Size in bytes.
    pub file_size: u64,
    /// "name (size)".
    pub display_name: String,
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoverState {
    /// The models, sorted.
    pub models: Vec<ModelEntry>,
    /// The options, with the selection resolved.
    pub options: RemoverOptions,
    /// The Models folder, `None` in sandbox mode.
    pub models_folder: Option<String>,
    /// No model is installed: the window highlights the guide link.
    pub guide_highlighted: bool,
}

/// The result of one removal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoveOutcome {
    /// The transparent PNG.
    Done {
        /// The PNG bytes.
        png: Vec<u8>,
        /// Time spent.
        milliseconds: i64,
        /// "CPU", "GPU" or "CPU (GPU unavailable)".
        execution_device: String,
    },
    /// A message for the window.
    Failed {
        /// The message.
        message: String,
    },
}

/// Where Save writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveTarget {
    /// Save overwrites this file (the source is a PNG); `None` means "Save as" is needed.
    pub path: Option<String>,
    /// The suggestion for Save as.
    pub suggested_name: String,
}

/// The remover over its seams.
pub struct RemoverService<'a> {
    files: &'a dyn RemoverFiles,
    process: &'a dyn RemoveProcess,
    options: &'a dyn RemoverStore,
    now: &'a dyn Clock,
}

impl<'a> RemoverService<'a> {
    /// A service over the given seams.
    pub fn new(
        files: &'a dyn RemoverFiles,
        process: &'a dyn RemoveProcess,
        options: &'a dyn RemoverStore,
        now: &'a dyn Clock,
    ) -> Self {
        Self {
            files,
            process,
            options,
            now,
        }
    }

    /// The `.onnx` files at the top level of the Models folder, sorted by name.
    fn read_models(&self) -> Vec<ModelEntry> {
        // Sandbox mode has no folder
        let Some(folder) = self.files.models_folder() else {
            return Vec::new();
        };
        let mut entries = self.files.list_models();
        // Sorted like the original's locale compare (case-insensitive first)
        entries.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.name.cmp(&b.name))
        });
        let mut models = Vec::new();
        // Folders and other file types are not models
        for entry in entries
            .into_iter()
            .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".onnx"))
        {
            let model = BackgroundRemovalModel {
                file_path: format!("{}/{}", folder.trim_end_matches('/'), entry.name),
                file_name: entry.name,
                file_size: entry.size,
            };
            models.push(ModelEntry {
                display_name: model_display_name(&model),
                file_path: model.file_path,
                file_name: model.file_name,
                file_size: model.file_size,
            });
        }
        models
    }

    /// The models and the resolved options; the saved model if it is still there, else the first one.
    pub fn state(&self) -> RemoverState {
        let models = self.read_models();
        let saved = self.options.get();
        let selected = models
            .iter()
            .find(|m| m.file_name == saved.selected_model_file_name)
            .or(models.first())
            .map(|m| m.file_name.clone())
            .unwrap_or_default();
        RemoverState {
            guide_highlighted: models.is_empty(),
            models,
            options: RemoverOptions {
                selected_model_file_name: selected,
                ..saved
            },
            models_folder: self.files.models_folder(),
        }
    }

    /// Saves the options.
    pub fn set_options(&self, options: RemoverOptions) {
        self.options.set(options);
    }

    /// Removes the background of the picture at `image_path` with the named model.
    pub fn remove(&self, image_path: &str, model_file_name: &str, device: &str) -> RemoveOutcome {
        let models = self.read_models();
        // No model selected (or it was deleted since)
        let Some(model) = models.iter().find(|m| m.file_name == model_file_name) else {
            return RemoveOutcome::Failed {
                message: "Select a background removal model first.".to_owned(),
            };
        };
        let started = self.now.now();
        // The picture or the model may be unreadable; the model may also reject the picture or the device
        let result = self
            .files
            .read(image_path)
            .and_then(|image| self.process.process(&image, &model.file_path, device));
        // A finished removal or the failure message
        match result {
            Ok((png, execution_device)) => RemoveOutcome::Done {
                png,
                milliseconds: (self.now.now() - started).max(0),
                execution_device,
            },
            Err(message) => RemoveOutcome::Failed { message },
        }
    }

    /// Where Save writes for a picture that came from `source_path`.
    pub fn save_target(&self, source_path: Option<&str>) -> SaveTarget {
        // Without a source there is nothing to overwrite
        let Some(source) = source_path.filter(|p| !p.is_empty()) else {
            return SaveTarget {
                path: None,
                suggested_name: "image-output.png".to_owned(),
            };
        };
        let base = source.rsplit(['/', '\\']).next().unwrap_or(source);
        // The extension is the part after the last dot of the file name
        let (stem, extension) = match base.rfind('.') {
            Some(dot) => (&base[..dot], base[dot..].to_lowercase()),
            None => (base, String::new()),
        };
        SaveTarget {
            // A PNG source is overwritten by Save; other formats cannot hold the transparency
            path: (extension == ".png").then(|| source.to_owned()),
            suggested_name: format!("{stem}-output.png"),
        }
    }

    /// Writes the result.
    pub fn save(&self, png: &[u8], path: &str) -> Result<(), String> {
        self.files.write(path, png)
    }
}
