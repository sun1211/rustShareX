//! The small pictures the pipeline makes for the windows (plan v6 card L1): a 192 px thumbnail for the toast and a preview
//! of at most 1024 px for the after-capture window.
//!
//! Original: none (`$TS` handed the capture's own file to the toast and the window). egui decodes whatever it is given at full
//! size and keeps it, so a 4K capture shown in a toast cost 33 MB of pixels and a texture of the same size, per capture, for
//! the rest of the session. The pictures made here are small files in the temp folder; the capture's file is untouched and
//! the actions of the toast and the preview menu keep acting on it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sx_beautify::{TileBox, scale_to_fit};
use sx_codecs::{PngOptions, decode_image, encode_png};
use sx_contracts::ids::TaskId;
use sx_raster::RgbaImage;

use super::store::Pipeline;

/// The long side of the toast's picture, in pixels.
pub(crate) const TOAST_EDGE: u32 = 192;
/// The long side of the after-capture window's preview, in pixels.
pub(crate) const PREVIEW_EDGE: u32 = 1024;
/// How many toast thumbnails stay in the temp folder: a toast lives for seconds, so the last few are plenty.
const KEPT_THUMBNAILS: usize = 8;

/// The downscaled copy of the preview picture at `whole`: its name with `-view` before the extension. The window is given
/// the whole picture's path (the preview menu copies that file) and loads this one.
#[must_use]
pub fn preview_view_of(whole: &str) -> String {
    // A path without the extension gets the suffix at the end
    match whole.strip_suffix(".png") {
        Some(stem) => format!("{stem}-view.png"),
        None => format!("{whole}-view.png"),
    }
}

/// `image` fitted into a square of `edge` pixels (never enlarged) as PNG bytes. The fast level: the picture is looked at, not
/// kept.
pub(crate) fn fitted_png(image: &RgbaImage, edge: u32) -> Option<Vec<u8>> {
    let fitted = scale_to_fit(
        image,
        TileBox {
            width: edge,
            height: edge,
        },
    );
    let options = PngOptions {
        compression_level: 1,
        ..PngOptions::default()
    };
    encode_png(&fitted, &options).ok()?.bytes
}

impl Pipeline {
    /// Where the toast thumbnail of `task` is kept.
    pub(crate) fn thumbnail_path(&self, task: TaskId) -> PathBuf {
        self.preview_dir().join(format!("thumb-{}.png", task.0))
    }

    /// Where the downscaled copy of the after-capture preview of `task` is kept (the one egui loads).
    pub(crate) fn preview_view_path(&self, task: TaskId) -> PathBuf {
        PathBuf::from(preview_view_of(&self.preview_path(task).to_string_lossy()))
    }

    /// Writes the 192 px thumbnail of the toast of `task`: from its pixels when it holds any, else from its file (a task that
    /// was started on a file). None when there is nothing to show or it cannot be written: the toast then shows no picture.
    pub(crate) fn make_toast_thumbnail(
        &self,
        task: TaskId,
        pixels: Option<Arc<RgbaImage>>,
        file: Option<&str>,
    ) -> Option<PathBuf> {
        // The pixels in memory first; a task without any reads its file once and lets the whole picture go at the end
        let bytes = match pixels {
            Some(image) => fitted_png(&image, TOAST_EDGE)?,
            None => {
                let whole = decode_image(&self.fs.read(Path::new(file?)).ok()?, true).ok()?;
                fitted_png(&whole, TOAST_EDGE)?
            }
        };
        let path = self.thumbnail_path(task);
        self.write(&path, &bytes).ok()?;
        self.prune_thumbnails(&path);
        Some(path)
    }

    /// Deletes the toast thumbnails but the newest [`KEPT_THUMBNAILS`] by age, and never `newest` (the one just written, which
    /// its toast has yet to show). Task numbers restart in every run of the app, so a high number is not a new file.
    fn prune_thumbnails(&self, newest: &Path) {
        // A folder that cannot be listed has nothing to prune
        let Ok(entries) = self.fs.list(&self.preview_dir()) else {
            // Nothing to delete
            return;
        };
        let mut found: Vec<(u64, PathBuf)> = entries
            .iter()
            .filter(|entry| entry.name.starts_with("thumb-") && entry.name.ends_with(".png"))
            .map(|entry| self.preview_dir().join(&entry.name))
            .filter_map(|path| Some((self.fs.stat(&path).ok()?.modified_ms, path)))
            .collect();
        found.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        // Everything after the newest few goes; a file that is already gone is no error
        for (_, path) in found.into_iter().skip(KEPT_THUMBNAILS) {
            // The thumbnail just written stays whatever its age says
            if path != newest {
                let _ = self.fs.delete(&path);
            }
        }
    }

    /// Deletes the preview files of `task` (the whole picture and its downscaled copy).
    pub(crate) fn remove_preview(&self, task: TaskId) {
        // A file that is already gone is no error
        let _ = self.fs.delete(&self.preview_path(task));
        let _ = self.fs.delete(&self.preview_view_path(task));
    }
}
