//! The blob table: large immutable pixel/byte data behind `Arc`, with reference counts (architect §6.2).
//!
//! Original: none (new architecture). Ported from: `$TS` issue 005 ("give memory back after work").

use std::collections::HashMap;
use std::sync::Arc;
use sx_contracts::ids::BlobId;

/// What a blob holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlobData {
    /// Straight RGBA8 pixels, `width * height * 4` bytes.
    Rgba {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// The pixel bytes, shared with the capture frame that made them (no copy: plan v6 card L2).
        bytes: Arc<[u8]>,
    },
    /// An encoded file (PNG, JPG, GIF, ...).
    Encoded {
        /// Format name such as `png`.
        format: String,
        /// The file bytes.
        bytes: Arc<Vec<u8>>,
    },
}

/// What `state.inspect` may show about a blob: never the bytes (architect §6.2).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BlobInfo {
    /// The blob id.
    pub id: BlobId,
    /// `rgba` or `encoded`.
    pub kind: &'static str,
    /// Pixel width, for RGBA blobs.
    pub width: Option<u32>,
    /// Pixel height, for RGBA blobs.
    pub height: Option<u32>,
    /// Size of the data in bytes.
    pub bytes: usize,
    /// How many holders reference it.
    pub refs: u32,
}

#[derive(Clone, Debug)]
struct Entry {
    data: Arc<BlobData>,
    refs: u32,
}

/// All blobs. Cloning is cheap (the data is behind `Arc`), which is what makes transactions copy-on-write.
#[derive(Clone, Debug, Default)]
pub struct BlobTable {
    entries: HashMap<BlobId, Entry>,
    next: u64,
}

impl BlobTable {
    /// Stores `data` with one reference (the creator's) and returns its id.
    pub fn insert(&mut self, data: BlobData) -> BlobId {
        // Ids start at 1 so 0 can stay "no blob" for callers.
        self.next += 1;
        let id = BlobId(self.next);
        self.entries.insert(
            id,
            Entry {
                data: Arc::new(data),
                refs: 1,
            },
        );
        id
    }

    /// Adds a reference; false when the blob does not exist.
    pub fn retain(&mut self, id: BlobId) -> bool {
        // An unknown id is reported, never created.
        let Some(entry) = self.entries.get_mut(&id) else {
            return false;
        };
        entry.refs += 1;
        true
    }

    /// Drops a reference and frees the blob at zero. Returns true when the blob was freed.
    pub fn release(&mut self, id: BlobId) -> bool {
        // Releasing an unknown blob is a no-op, so double release cannot underflow.
        let Some(entry) = self.entries.get_mut(&id) else {
            return false;
        };
        entry.refs = entry.refs.saturating_sub(1);
        // The last reference frees the memory.
        if entry.refs == 0 {
            self.entries.remove(&id);
            return true;
        }
        false
    }

    /// The blob data, shared.
    pub fn get(&self, id: BlobId) -> Option<Arc<BlobData>> {
        self.entries.get(&id).map(|e| Arc::clone(&e.data))
    }

    /// Reference count of a blob (0 when absent).
    pub fn refs(&self, id: BlobId) -> u32 {
        self.entries.get(&id).map_or(0, |e| e.refs)
    }

    /// Number of live blobs.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no blob is live.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Metadata of every live blob, ordered by id.
    pub fn infos(&self) -> Vec<BlobInfo> {
        let mut out: Vec<BlobInfo> = self
            .entries
            .iter()
            .map(|(id, e)| {
                // Dimensions exist only for pixel blobs.
                let (kind, width, height, bytes) = match &*e.data {
                    BlobData::Rgba { width, height, bytes } => {
                        ("rgba", Some(*width), Some(*height), bytes.len())
                    }
                    BlobData::Encoded { bytes, .. } => ("encoded", None, None, bytes.len()),
                };
                BlobInfo {
                    id: *id,
                    kind,
                    width,
                    height,
                    bytes,
                    refs: e.refs,
                }
            })
            .collect();
        out.sort_by_key(|i| i.id);
        out
    }
}
