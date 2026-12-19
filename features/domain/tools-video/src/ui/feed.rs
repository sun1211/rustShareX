//! The frames a video window shows: decoded one at a time on a worker thread through the host's [`FrameSource`], so that
//! drawing never waits for FFmpeg. The player and the trimmer share it (decision OI-B2).

use super::host::{Frame, FrameSource};
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_ui_kit::waker::UiWaker;

/// What the decoding threads hand back.
#[derive(Default)]
struct Slot {
    /// The length the probe found.
    length: Option<f64>,
    /// A decoded frame not yet on the screen.
    frame: Option<Frame>,
    /// A frame is being decoded.
    busy: bool,
}

/// Locks the slot even after a panicked decoder.
fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Milliseconds of a time, the key of a frame.
fn millis(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

/// The decoder results of one window and the picture they became.
#[derive(Default)]
pub struct FrameFeed {
    slot: Arc<Mutex<Slot>>,
    texture: Option<TextureHandle>,
    shown: Option<(String, i64)>,
}

impl FrameFeed {
    /// The picture of the last decoded frame.
    pub fn texture(&self) -> Option<&TextureHandle> {
        self.texture.as_ref()
    }

    /// Drops the picture and a decoded frame not yet shown; `update` decodes the wanted frame again.
    pub fn release(&mut self) {
        self.texture = None;
        self.shown = None;
        lock(&self.slot).frame = None;
    }

    /// Drops the memory of what is shown, so that the next frame is decoded again.
    pub fn forget(&mut self) {
        self.shown = None;
    }

    /// Starts reading the length of the video at `path` on a worker thread.
    pub fn probe(&self, path: String, source: &Arc<dyn FrameSource>, ctx: &egui::Context) {
        // The worker answers into the slot and wakes the window through a waker, not the context
        let (slot, source, waker) = (
            Arc::clone(&self.slot),
            Arc::clone(source),
            UiWaker::from_context(ctx),
        );
        std::thread::spawn(move || {
            let length = source.length(&path).unwrap_or(0.0);
            lock(&slot).length = Some(length);
            waker.wake();
        });
    }

    /// The length the probe found, once.
    pub fn take_length(&self) -> Option<f64> {
        lock(&self.slot).length.take()
    }

    /// Shows the frame the last decode finished, and starts decoding `wanted` (the file and the time) when it is not the one
    /// shown; one decode runs at a time.
    pub fn update(
        &mut self,
        wanted: Option<(&str, f64)>,
        source: &Arc<dyn FrameSource>,
        ctx: &egui::Context,
    ) {
        // A finished frame becomes the picture
        let finished = lock(&self.slot).frame.take();
        // Only a frame that arrived changes the picture
        if let Some(frame) = finished {
            self.show(&frame, ctx);
        }
        // Without a video there is nothing to decode
        let Some((path, time)) = wanted else {
            return;
        };
        let key = (path.to_owned(), millis(time));
        // One decode at a time, only for a time not shown yet
        if self.shown.as_ref() != Some(&key) && !lock(&self.slot).busy {
            self.decode(key, source, ctx);
        }
    }

    /// Makes `frame` the picture.
    fn show(&mut self, frame: &Frame, ctx: &egui::Context) {
        let image = ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.rgba);
        self.texture = Some(ctx.load_texture("video-frame", image, TextureOptions::LINEAR));
    }

    /// Decodes the frame of `key` (the file and the milliseconds) on a worker thread.
    fn decode(&mut self, key: (String, i64), source: &Arc<dyn FrameSource>, ctx: &egui::Context) {
        // The worker decodes the frame and hands it back through the slot
        lock(&self.slot).busy = true;
        self.shown = Some(key.clone());
        let (slot, source, waker) = (
            Arc::clone(&self.slot),
            Arc::clone(source),
            UiWaker::from_context(ctx),
        );
        std::thread::spawn(move || {
            let frame = source.frame(&key.0, key.1 as f64 / 1000.0);
            let mut guard = lock(&slot);
            guard.frame = frame;
            guard.busy = false;
            waker.wake();
        });
    }
}
