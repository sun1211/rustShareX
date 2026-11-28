//! What the window needs from the machine: dialogs, files, the clipboard and the browser, behind one trait so the
//! screens and their rules run against a recording fake.
//!
//! Original: the `ImageEffectsForm` calls into `ShareX.HelpersLib` (dialogs, `ClipboardHelpers`, `URLHelpers`).
//! Ported from: `$TS packages/core/src/services/image-effects-service.ts` (the host functions of the window).

use crate::service::{EffectsFiles, PackStatus, PackagerDefaults};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_codecs::{PngOptions, decode_image, encode_png};
use sx_effects::ImagePreset;
use sx_platform::clipboard::Clipboard;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::launcher::Launcher;
use sx_raster::RgbaImage;

/// The help page of the image effects.
pub const IMAGE_EFFECTS_PAGE: &str = "https://getsharex.com/docs/image-effects";

/// What a browse button picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowseKind {
    /// A picture file.
    File,
    /// A folder.
    Folder,
    /// A `.sxie` package to import.
    Package,
}

/// The machine behind the window.
pub trait EffectsHost {
    /// The suggested paths of the packager for a preset name.
    fn packager_defaults(&self, preset_name: &str) -> PackagerDefaults;
    /// Writes a package.
    fn package(&self, preset: &ImagePreset, assets_folder: &str, output: &str, overwrite: bool)
    -> PackStatus;
    /// Reads a package into a preset; the error is the short code of why it was refused.
    fn import_package(&self, path: &str) -> Result<ImagePreset, &'static str>;
    /// Asks the user for a path; `None` when cancelled.
    fn browse(&self, kind: BrowseKind, current: &str) -> Option<String>;
    /// Shows a folder in the file manager.
    fn open_folder(&self, path: &str);
    /// Opens the help page.
    fn open_page(&self);
    /// Reads a picture file (the tool mode's input).
    fn load_image(&self, path: &str) -> Option<RgbaImage>;
    /// Shows the picture in the default viewer.
    fn open_image(&self, image: &RgbaImage);
    /// Puts the picture on the clipboard.
    fn copy_image(&self, image: &RgbaImage);
    /// Writes the picture where an image task can read it; the path.
    fn stage_image(&self, image: &RgbaImage) -> Option<String>;
    /// Asks for a file and saves the picture there; the path, `None` when cancelled or failed.
    fn save_image(&self, image: &RgbaImage, start_path: Option<&str>) -> Option<String>;
}

/// The host on the platform handles.
pub struct PlatformHost {
    files: EffectsFiles,
    dialogs: Arc<dyn Dialogs>,
    clipboard: Arc<dyn Clipboard>,
    launcher: Arc<dyn Launcher>,
    fs: Arc<dyn sx_platform::fs::FileSystem>,
    temp: PathBuf,
}

impl PlatformHost {
    /// The host; staged pictures go to `temp`.
    #[must_use]
    pub fn new(
        files: EffectsFiles,
        fs: Arc<dyn sx_platform::fs::FileSystem>,
        dialogs: Arc<dyn Dialogs>,
        clipboard: Arc<dyn Clipboard>,
        launcher: Arc<dyn Launcher>,
        temp: impl Into<PathBuf>,
    ) -> Self {
        Self {
            files,
            dialogs,
            clipboard,
            launcher,
            fs,
            temp: temp.into(),
        }
    }

    /// The picture as PNG bytes.
    fn get_png(image: &RgbaImage) -> Option<Vec<u8>> {
        encode_png(image, &PngOptions::default()).ok()?.bytes
    }
}

impl EffectsHost for PlatformHost {
    fn packager_defaults(&self, preset_name: &str) -> PackagerDefaults {
        self.files.defaults(preset_name)
    }

    fn package(
        &self,
        preset: &ImagePreset,
        assets_folder: &str,
        output: &str,
        overwrite: bool,
    ) -> PackStatus {
        self.files.package(preset, assets_folder, output, overwrite)
    }

    fn import_package(&self, path: &str) -> Result<ImagePreset, &'static str> {
        self.files.import(Path::new(path))
    }

    fn browse(&self, kind: BrowseKind, current: &str) -> Option<String> {
        // A picked folder starts where the field points
        let options = FileDialogOptions {
            title: String::new(),
            directory: Path::new(current).parent().map(Path::to_path_buf),
            // One branch per case
            extensions: match kind {
                BrowseKind::Package => vec!["sxie".to_owned()],
                BrowseKind::File | BrowseKind::Folder => Vec::new(),
            },
            file_name: None,
        };
        // Folder and file pickers answer differently
        let picked = match kind {
            BrowseKind::Folder => self.dialogs.pick_folder(&options).ok().flatten(),
            // The package file does not exist yet: the save dialog can name it
            BrowseKind::Package => self.dialogs.save_file(&options).ok().flatten(),
            BrowseKind::File => self
                .dialogs
                .open_files(&options)
                .ok()
                .and_then(|list| list.into_iter().next()),
        };
        picked.map(|p| p.to_string_lossy().into_owned())
    }

    fn open_folder(&self, path: &str) {
        // A folder that cannot be opened is no error the window can act on
        let _ = self.launcher.open_path(Path::new(path));
    }

    fn open_page(&self) {
        // A browser that does not start is no error the window can act on
        let _ = self.launcher.open_url(IMAGE_EFFECTS_PAGE);
    }

    fn load_image(&self, path: &str) -> Option<RgbaImage> {
        let bytes = self.fs.read(Path::new(path)).ok()?;
        decode_image(&bytes, true).ok()
    }

    fn open_image(&self, image: &RgbaImage) {
        // The viewer shows the staged file
        if let Some(path) = self.stage_image(image) {
            let _ = self.launcher.open_path(Path::new(&path));
        }
    }

    fn copy_image(&self, image: &RgbaImage) {
        // A clipboard that refuses leaves the user's content as it was
        if let Some(png) = Self::get_png(image) {
            let _ = self.clipboard.write_image(&png);
        }
    }

    fn stage_image(&self, image: &RgbaImage) -> Option<String> {
        let png = Self::get_png(image)?;
        let path = self.temp.join("image-effects-result.png");
        self.fs.write_atomic(&path, &png, false).ok()?;
        Some(path.to_string_lossy().into_owned())
    }

    fn save_image(&self, image: &RgbaImage, start_path: Option<&str>) -> Option<String> {
        // Steps of `save_image`, in order:
        let start = start_path.map(Path::new);
        let options = FileDialogOptions {
            title: String::new(),
            directory: start.and_then(Path::parent).map(Path::to_path_buf),
            extensions: vec!["png".to_owned()],
            file_name: start
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .or_else(|| Some("image-effects.png".to_owned())),
        };
        let path = self.dialogs.save_file(&options).ok().flatten()?;
        let png = Self::get_png(image)?;
        self.fs.write_atomic(&path, &png, false).ok()?;
        Some(path.to_string_lossy().into_owned())
    }
}
