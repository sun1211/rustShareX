//! Re-openable upload sources: a stream of chunks that can be read again for retries, cut to a range and counted for
//! progress.
//!
//! Original: `UploadStream` ranges (`RequestHelpers` range content) and `ProgressManager` wrapping.
//! Ported from: `$TS uploaders/request.ts` (`sliceChunks`, `openRangeOf`, `withProgress`) and `types.ts` (`UploadStream`).

use crate::progress::{ProgressInfo, UploadProgress};

/// The chunks of a read; each is some bytes of the stream, in order.
pub type ChunkIter<'a> = Box<dyn Iterator<Item = Vec<u8>> + 'a>;

/// A file or text to send: re-openable so retries and multipart building can read it again.
pub trait UploadStream {
    /// The number of bytes.
    fn length(&self) -> u64;

    /// Opens the whole stream from the start.
    fn open(&self) -> ChunkIter<'_>;

    /// A seekable source reads just `length` bytes from `position`; `None` means the range is cut from [`Self::open`].
    fn open_range(&self, _position: u64, _length: u64) -> Option<ChunkIter<'_>> {
        None
    }
}

/// A stream held in memory; seekable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BytesStream {
    bytes: Vec<u8>,
}

impl BytesStream {
    /// Wraps the bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }
}

impl UploadStream for BytesStream {
    fn length(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn open(&self) -> ChunkIter<'_> {
        // One chunk, or none for an empty stream
        Box::new((!self.bytes.is_empty()).then(|| self.bytes.clone()).into_iter())
    }

    fn open_range(&self, position: u64, length: u64) -> Option<ChunkIter<'_>> {
        // Clamp the range to the data: a start past the end is empty, a length past the end stops at the end
        let start = usize::try_from(position)
            .unwrap_or(usize::MAX)
            .min(self.bytes.len());
        let end = start
            .saturating_add(usize::try_from(length).unwrap_or(usize::MAX))
            .min(self.bytes.len());
        let part = self.bytes.get(start..end).unwrap_or_default().to_vec();
        Some(Box::new((!part.is_empty()).then_some(part).into_iter()))
    }
}

/// The lazy cut of [`slice_chunks`].
struct Slice<I> {
    source: I,
    skip: u64,
    left: u64,
}

impl<I: Iterator<Item = Vec<u8>>> Iterator for Slice<I> {
    type Item = Vec<u8>;

    fn next(&mut self) -> Option<Vec<u8>> {
        // Walk the chunks, dropping the bytes before the range and stopping after it
        loop {
            // The whole range was sent: stop without reading further
            if self.left == 0 {
                return None;
            }
            let chunk = self.source.next()?;
            let size = chunk.len() as u64;
            // This chunk ends before the range starts
            if self.skip >= size {
                self.skip -= size;
                continue;
            }
            // Take what is left of the chunk, at most the rest of the range
            let from = usize::try_from(self.skip).unwrap_or(usize::MAX);
            let to = usize::try_from(self.skip.saturating_add(self.left))
                .unwrap_or(usize::MAX)
                .min(chunk.len());
            let part = chunk.get(from..to).unwrap_or_default().to_vec();
            self.skip = 0;
            self.left -= part.len() as u64;
            // The slice is handed out whole
            return Some(part);
        }
    }
}

/// The bytes `position` to `position + length` of a chunked source (Original: the range stream content).
pub fn slice_chunks<'a>(
    source: impl IntoIterator<Item = Vec<u8>> + 'a,
    position: u64,
    length: u64,
) -> ChunkIter<'a> {
    Box::new(Slice {
        source: source.into_iter(),
        skip: position,
        left: length,
    })
}

/// The bytes of a range: a seekable stream reads just them, any other stream is cut from `open()`.
pub fn open_range_of(stream: &dyn UploadStream, position: u64, length: u64) -> ChunkIter<'_> {
    stream
        .open_range(position, length)
        .unwrap_or_else(|| slice_chunks(stream.open(), position, length))
}

/// Reads the chunks into one buffer.
pub fn read_all(chunks: impl IntoIterator<Item = Vec<u8>>) -> Vec<u8> {
    chunks.into_iter().flatten().collect()
}

/// Counts the bytes that pass and reports them as progress; `clock` reads milliseconds from any fixed origin.
pub fn with_progress<'a>(
    source: ChunkIter<'a>,
    length: u64,
    clock: &'a dyn Fn() -> u64,
    report: &'a dyn Fn(ProgressInfo),
) -> ChunkIter<'a> {
    let mut tracker = UploadProgress::new(length, 0, clock());
    // Report after each chunk the tracker says is worth showing
    Box::new(source.inspect(move |chunk| {
        let now = clock();
        // The tracker answers true at the end and at each new speed sample
        if tracker.update(chunk.len() as u64, now) {
            report(tracker.info(now));
        }
    }))
}
