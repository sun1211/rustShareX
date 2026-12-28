//! The pictures on the tiles: a file is read and decoded off the UI thread, scaled to the tile and uploaded as a texture
//! (S-SHELL-01, F-TASK-28).
//!
//! Original: `ThumbnailItemViewModel` image loading. Ported from: `$TS packages/ui-dom/src/main-window/thumbnail-grid.tsx`
//! (`TileImage`, only tiles near the screen ask for their picture) and `features/thumbnails`.

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use sx_ui_kit::waker::UiWaker;

/// How many pictures decode at once.
const MAX_IN_FLIGHT: usize = 4;
/// How many pictures stay in memory; past this the ones no tile asked for this frame are dropped.
const MAX_CACHED: usize = 256;

/// Reads a file; `None` when it cannot be read.
pub type FileReader = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;
/// Whether a file exists.
pub type FileExists = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// The file system the grid reads (the host builds it over the platform's `FileSystem`).
#[derive(Clone)]
pub struct Files {
    /// Reads a file.
    pub read: FileReader,
    /// Checks a file.
    pub exists: FileExists,
}

/// Where one picture is.
enum Slot {
    /// A worker decodes it.
    Loading,
    /// On the GPU.
    Ready(TextureHandle),
    /// Unreadable or not a picture.
    Failed,
}

/// What a worker sends back: the path and the scaled picture.
type Loaded = (String, Option<ColorImage>);

/// The tile pictures by file path.
pub struct Pictures {
    reader: Option<FileReader>,
    slots: HashMap<String, Slot>,
    touched: HashSet<String>,
    sender: Sender<Loaded>,
    receiver: Receiver<Loaded>,
    in_flight: usize,
}

impl std::fmt::Debug for Pictures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Textures and channels print as counts
        f.debug_struct("Pictures")
            .field("slots", &self.slots.len())
            .field("in_flight", &self.in_flight)
            .finish()
    }
}

impl Default for Pictures {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            reader: None,
            slots: HashMap::new(),
            touched: HashSet::new(),
            sender,
            receiver,
            in_flight: 0,
        }
    }
}

impl Pictures {
    /// Lets the grid read files; without a reader the tiles keep their glyph.
    pub fn set_reader(&mut self, reader: FileReader) {
        self.reader = Some(reader);
    }

    /// Takes the pictures the workers finished and uploads them.
    pub fn poll(&mut self, ctx: &Context) {
        // Every finished worker answers once
        while let Ok((path, image)) = self.receiver.try_recv() {
            self.in_flight = self.in_flight.saturating_sub(1);
            // A decoded picture becomes a texture; anything else is remembered as failed
            let slot = match image {
                Some(color) => {
                    Slot::Ready(ctx.load_texture(format!("main-tile-{path}"), color, TextureOptions::LINEAR))
                }
                None => Slot::Failed,
            };
            self.slots.insert(path, slot);
        }
    }

    /// The texture and size of the picture at `path`. `load` says the tile is near the screen: only then a missing picture starts
    /// loading, and at most [`MAX_IN_FLIGHT`] load at once.
    pub fn texture(
        &mut self,
        ctx: &Context,
        path: &str,
        size: (usize, usize),
        load: bool,
    ) -> Option<(TextureId, Vec2)> {
        self.touched.insert(path.to_owned());
        // A known picture answers at once
        if let Some(slot) = self.slots.get(path) {
            // Only a finished picture has a texture
            return match slot {
                Slot::Ready(texture) => Some((texture.id(), texture.size_vec2())),
                Slot::Loading | Slot::Failed => None,
            };
        }
        // A picture off screen waits until its tile is near; a full pool waits for a free worker
        if !load || self.in_flight >= MAX_IN_FLIGHT {
            return None;
        }
        self.start(ctx, path, size);
        None
    }

    /// Whether the picture at `path` is being read right now.
    pub fn is_loading(&self, path: &str) -> bool {
        matches!(self.slots.get(path), Some(Slot::Loading))
    }

    /// Starts a worker that reads, decodes and scales the picture, then wakes the UI.
    fn start(&mut self, ctx: &Context, path: &str, size: (usize, usize)) {
        // Without a reader there is nothing to load
        let Some(reader) = self.reader.clone() else {
            return;
        };
        self.slots.insert(path.to_owned(), Slot::Loading);
        self.in_flight += 1;
        let key = path.to_owned();
        let (sender, waker, path) = (self.sender.clone(), UiWaker::from_context(ctx), path.to_owned());
        // The work runs off the UI thread so a big picture never stalls a frame
        let spawned = std::thread::Builder::new()
            .name("main-window-picture".to_owned())
            .spawn(move || {
                let image = reader(&path).and_then(|bytes| decode_scaled(&bytes, size));
                // The window may be gone: a closed channel is not an error
                let _ = sender.send((path, image));
                waker.wake();
            });
        // A thread the OS refused leaves the glyph on the tile
        if spawned.is_err() {
            self.give_up(key);
        }
    }

    /// Nobody will answer for this picture, so its tile must not look as if it still loads.
    fn give_up(&mut self, path: String) {
        self.in_flight = self.in_flight.saturating_sub(1);
        self.slots.insert(path, Slot::Failed);
    }

    /// Drops every texture; a tile near the screen loads its picture again when the window opens. A failed picture stays
    /// known as failed (it costs nothing), and one that is loading finishes into its slot.
    pub fn release(&mut self) {
        self.slots.retain(|_, slot| !matches!(slot, Slot::Ready(_)));
        self.touched.clear();
    }

    /// Ends a frame: past the cap, pictures no tile asked for this frame are dropped.
    pub fn trim(&mut self) {
        // Only a full cache needs room
        if self.slots.len() > MAX_CACHED {
            let touched = std::mem::take(&mut self.touched);
            self.slots
                .retain(|path, slot| matches!(slot, Slot::Loading) || touched.contains(path));
        }
        self.touched.clear();
    }
}

/// Decodes `bytes` and scales the picture down to fit `size` (never up), as straight RGBA for a texture.
fn decode_scaled(bytes: &[u8], size: (usize, usize)) -> Option<ColorImage> {
    let image = sx_codecs::decode_image(bytes, true).ok()?;
    let (width, height) = (image.width() as usize, image.height() as usize);
    let (w, h) = fit(width, height, size.0, size.1);
    // A picture that already fits keeps its pixels
    if (w, h) == (width, height) {
        return Some(ColorImage::from_rgba_unmultiplied([w, h], image.data()));
    }
    Some(ColorImage::from_rgba_unmultiplied(
        [w, h],
        &box_scale(image.data(), width, height, w, h),
    ))
}

/// The size of a `width` x `height` picture scaled to fit inside `max_w` x `max_h`, keeping its ratio, at least 1 x 1;
/// a picture that is smaller keeps its size.
pub fn fit(width: usize, height: usize, max_w: usize, max_h: usize) -> (usize, usize) {
    // Nothing to scale
    if width == 0 || height == 0 || (width <= max_w && height <= max_h) {
        return (width.max(1), height.max(1));
    }
    // The tighter side decides the factor
    let by_width = max_w as f64 / width as f64;
    let by_height = max_h as f64 / height as f64;
    let factor = by_width.min(by_height);
    (
        ((width as f64 * factor).round() as usize).max(1),
        ((height as f64 * factor).round() as usize).max(1),
    )
}

/// Scales straight RGBA down by averaging the source block each target pixel covers (a box filter).
fn box_scale(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(dw * dh * 4);
    // One target pixel per round, row by row
    for dy in 0..dh {
        let (y0, y1) = block(dy, sh, dh);
        // Each pixel of the row
        for dx in 0..dw {
            let (x0, x1) = block(dx, sw, dw);
            let mut sum = [0u64; 4];
            // Add up the pixels of the block
            for y in y0..y1 {
                // Each pixel of the block row
                for x in x0..x1 {
                    let at = (y * sw + x) * 4;
                    // A short buffer counts as black transparent
                    if let Some(pixel) = src.get(at..at + 4) {
                        // One running total per channel
                        for (acc, value) in sum.iter_mut().zip(pixel) {
                            *acc += u64::from(*value);
                        }
                    }
                }
            }
            let count = ((y1 - y0) * (x1 - x0)).max(1) as u64;
            out.extend(sum.iter().map(|total| (total / count) as u8));
        }
    }
    out
}

/// The source range `[start, end)` that target pixel `index` of `target` covers on a `source`-pixel side; never empty.
fn block(index: usize, source: usize, target: usize) -> (usize, usize) {
    let start = index * source / target;
    let end = ((index + 1) * source / target).max(start + 1).min(source);
    (start.min(source.saturating_sub(1)), end)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Covers: [S-SHELL-01] owner review 2026-12-28 #14: a tile knows that its picture is being read, and that it could not be read
    #[test]
    fn a_picture_is_loading_until_its_answer_is_there() {
        let ctx = Context::default();
        let mut pictures = Pictures::default();
        let (go, wait) = channel::<()>();
        let wait = std::sync::Mutex::new(wait);
        // The file answers only when the test lets it, and it is no picture
        pictures.set_reader(std::sync::Arc::new(move |_: &str| {
            wait.lock().unwrap().recv().ok();
            Some(vec![0])
        }));
        assert!(!pictures.is_loading("/a.png"));
        assert!(pictures.texture(&ctx, "/a.png", (10, 10), true).is_none());
        assert!(pictures.is_loading("/a.png"));
        go.send(()).unwrap();
        // The worker answers on its own thread
        for _ in 0..200 {
            pictures.poll(&ctx);
            // The answer is in
            if !pictures.is_loading("/a.png") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!pictures.is_loading("/a.png"));
    }
}
