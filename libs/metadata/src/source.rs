use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::MetadataError;

/// Random-access read-only byte source (a file, a memory buffer in tests). Large media files are never loaded whole.
pub trait MetadataSource {
    /// Total size in bytes.
    fn size(&self) -> u64;
    /// Up to `length` bytes starting at `offset`; fewer (or none) at the end of the source.
    fn read(&self, offset: u64, length: u64) -> Vec<u8>;
}

/// A source over an in-memory buffer.
#[derive(Debug, Clone, Copy)]
pub struct BytesSource<'a>(pub &'a [u8]);

/// A [`BytesSource`] over `data`.
pub fn bytes_source(data: &[u8]) -> BytesSource<'_> {
    BytesSource(data)
}

impl MetadataSource for BytesSource<'_> {
    fn size(&self) -> u64 {
        u64::try_from(self.0.len()).unwrap_or(u64::MAX)
    }

    fn read(&self, offset: u64, length: u64) -> Vec<u8> {
        // Clamp the window to the buffer so a read past the end is short, never a panic
        let len = self.0.len();
        let start = usize::try_from(offset).unwrap_or(usize::MAX).min(len);
        let want = usize::try_from(length).unwrap_or(usize::MAX);
        let end = start.saturating_add(want).min(len);
        self.0.get(start..end).map(<[u8]>::to_vec).unwrap_or_default()
    }
}

/// Cooperative cancellation, checked between chunks (original: `CancellationToken`). `None` never aborts.
pub type Signal<'a> = Option<&'a AtomicBool>;

/// `Err(Cancelled)` once the caller has raised the signal.
pub(crate) fn check_signal(signal: Signal<'_>) -> Result<(), MetadataError> {
    // Only a raised flag stops the walk
    match signal {
        Some(flag) if flag.load(Ordering::Relaxed) => Err(MetadataError::Cancelled),
        Some(_) | None => Ok(()),
    }
}

/// A stream-like cursor over a source: the readers were written against `FileStream`, and this keeps their shape.
pub(crate) struct Cursor<'a> {
    /// The bytes being read.
    pub source: &'a dyn MetadataSource,
    /// Offset of the next read.
    pub position: u64,
}

impl<'a> Cursor<'a> {
    /// A cursor at offset 0.
    pub fn new(source: &'a dyn MetadataSource) -> Self {
        Self { source, position: 0 }
    }

    /// Total size of the source.
    pub fn length(&self) -> u64 {
        self.source.size()
    }

    /// Next byte, or `None` at the end (like `Stream.ReadByte`).
    pub fn read_byte(&mut self) -> Option<u8> {
        let chunk = self.source.read(self.position, 1);
        // An empty read is the end of the source
        let byte = *chunk.first()?;
        self.position = self.position.saturating_add(1);
        Some(byte)
    }

    /// Exactly `count` bytes, or `None` when the source ends first (like `TryReadExactly`).
    pub fn try_read_exactly(&mut self, count: u64) -> Option<Vec<u8>> {
        // Reading zero bytes always succeeds
        if count == 0 {
            return Some(Vec::new());
        }
        // A request beyond the end can never succeed, and must not allocate
        if self.position.saturating_add(count) > self.length() {
            return None;
        }
        let chunk = self.source.read(self.position, count);
        // A short read means the source ended first
        if u64::try_from(chunk.len()).unwrap_or(0) < count {
            return None;
        }
        self.position = self.position.saturating_add(count);
        Some(chunk)
    }
}
