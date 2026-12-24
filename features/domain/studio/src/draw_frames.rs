//! Draws the frames of the export on several threads and hands them out in order.
//!
//! Original: none (deviation X19, plan v8 N-04).

use crate::decode::Frame;
use crate::export::ExportError;
use crate::scene::{Pictures, ProjectScene};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::Scope;
use sx_raster::RgbaImage;
use sx_studio_model::Moment;

/// Most threads.
const MOST: usize = 8;
/// Bytes all threads together may hold. Each has about five pictures of the size of the video: what it draws from and on, and the one
/// that waits (measured: 38 MB a thread at 1920x1080).
const MEMORY: usize = 800_000_000;

/// How many threads draw a video of this size on a computer with `cores` processors.
fn threads_for((width, height): (u32, u32), cores: usize) -> usize {
    let picture = width as usize * height as usize * 4;
    (MEMORY / (picture * 5).max(1)).min(cores).clamp(1, MOST)
}

/// What one frame of the video is made of.
pub(crate) struct Order {
    pub at: Moment,
    pub frame: Frame,
    pub webcam: Option<Frame>,
    pub backdrop: Option<Frame>,
}

/// A drawn frame, or why there is none.
type Drawn = Result<RgbaImage, ExportError>;

/// The drawn frames in the order of the video.
pub(crate) struct DrawnFrames {
    from: Vec<Receiver<Drawn>>,
    next: usize,
}

impl Iterator for DrawnFrames {
    type Item = Drawn;

    /// Waits for the next frame; `None` after the last one.
    fn next(&mut self) -> Option<Drawn> {
        // Frame n came from thread n mod the number of threads
        let worker = self.next % self.from.len().max(1);
        self.next += 1;
        self.from.get(worker)?.recv().ok()
    }
}

/// Draws one order.
fn draw(scene: &ProjectScene, order: &Order) -> Drawn {
    let pictures = Pictures {
        frame: &order.frame,
        webcam: order.webcam.as_ref(),
        backdrop: order.backdrop.as_ref(),
    };
    Ok(scene.render(pictures, &order.at)?)
}

/// Gives the orders of `decode` to the threads in turn, until there are no more or nobody wants the frames any longer.
fn hand_out(
    to: &[SyncSender<Result<Order, ExportError>>],
    mut decode: impl FnMut() -> Result<Option<Order>, ExportError>,
) {
    // Every thread gets the next one, again and again
    for worker in to.iter().cycle() {
        let order = decode().transpose();
        // The end of the video
        let Some(order) = order else {
            break;
        };
        let failed = order.is_err();
        // A failure is the last thing that is said
        if worker.send(order).is_err() || failed {
            break;
        }
    }
}

/// Starts the threads of `scope`: one that calls `decode` for the next frame until it answers `None`, and as many as the computer has
/// processors and room for that draw. Dropping the answer ends all of them.
pub(crate) fn draw_in_order<'scope>(
    scope: &'scope Scope<'scope, '_>,
    scene: &'scope ProjectScene,
    decode: impl FnMut() -> Result<Option<Order>, ExportError> + Send + 'scope,
) -> DrawnFrames {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let threads = threads_for(scene.canvas(), cores);
    let mut to = Vec::with_capacity(threads);
    let mut from = Vec::with_capacity(threads);
    // One line in and one out for each, with room for a single frame
    for _ in 0..threads {
        let (order, orders) = sync_channel::<Result<Order, ExportError>>(1);
        let (picture, pictures) = sync_channel(1);
        scope.spawn(move || {
            // Until there are no more
            for order in orders {
                let drawn = order.and_then(|order| draw(scene, &order));
                // Nobody waits for it: the export was stopped
                if picture.send(drawn).is_err() {
                    break;
                }
            }
        });
        to.push(order);
        from.push(pictures);
    }
    scope.spawn(move || hand_out(&to, decode));
    DrawnFrames { from, next: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// N-04: all processors at FHD, fewer for 4K because of the memory, and always one. Covers: [F-RL-EX-01]
    #[test]
    fn large_pictures_get_fewer_threads() {
        // Size, processors, threads
        for (size, cores, threads) in [
            ((1920, 1080), 8, 8),
            ((1920, 1080), 2, 2),
            ((1920, 1080), 32, 8),
            ((3840, 2160), 8, 4),
            ((8192, 8192), 8, 1),
        ] {
            assert_eq!(threads_for(size, cores), threads, "{size:?} {cores}");
        }
    }
}
