//! `ThumbCache`: the one owner of the picture URIs the UI hands to egui (plan v6 card L1).
//!
//! Original: none. egui keeps every picture it was asked to show (the file's bytes, the decoded pixels and the texture) until
//! someone calls `forget_image`, so a UI that shows a picture per capture grows without bound. The cache is that someone: it
//! remembers each URI with its owner window and the bytes egui keeps for it, drops the least recently used ones when the
//! budget is over, and drops all of a window's when the window closes. It is also the only place that builds a `file://`
//! URI (the `no-file-uri` check of `cargo xtask resource-rules`): the pictures it shows are the small files the pipeline
//! made for the purpose (a 192 px toast thumbnail, a preview of at most 1024 px), never a capture's own file.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// The bytes the cache lets egui keep for its pictures: 24 MB (plan v6 card L1).
pub const BUDGET: usize = 24 * 1024 * 1024;

/// The URI egui loads the file at `path` from. The one place a `file://` URI is built: every picture the UI shows is one of
/// the small files the pipeline made for it (see the module's text).
///
/// On Windows egui takes what follows `file://` for a server, unless a third slash comes first.
#[must_use]
pub fn file_uri(path: &str) -> String {
    // `\\server\share` brings its own server
    if let Some(share) = path.strip_prefix(r"\\") {
        return format!("file://{share}");
    }
    // `C:\...` is no Unix path: those start with a slash
    let has_drive = path.as_bytes().get(1) == Some(&b':');
    format!("file://{}{path}", if has_drive { "/" } else { "" })
}

/// What egui keeps of a decoded picture: four bytes a pixel.
#[must_use]
pub fn decoded_cost(width: u32, height: u32) -> usize {
    // `u32 * u32 * 4` can pass `u32`, so the product is taken in `usize`
    width as usize * height as usize * 4
}

/// One picture the cache knows.
struct Entry {
    /// The window that asked for it.
    owner: String,
    /// The bytes egui keeps for it (see [`decoded_cost`]).
    cost: usize,
    /// When it was last asked for: the cache's own counter, not a clock.
    last_used: u64,
}

/// The pictures of a context, by URI, under a byte budget.
pub struct ThumbCache {
    /// The most `used` may be after an `file` call.
    budget: usize,
    /// The sum of the costs of the entries.
    used: usize,
    /// Counts the calls, to tell which entry is the oldest.
    clock: u64,
    /// The pictures, by URI.
    entries: HashMap<String, Entry>,
}

impl ThumbCache {
    /// An empty cache that lets egui keep `budget` bytes.
    #[must_use]
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            used: 0,
            clock: 0,
            entries: HashMap::new(),
        }
    }

    /// The URI to show the file at `path` for the window `owner`; `cost` is what egui will keep for it. Asking again for the
    /// same file counts as a use, not as a second picture. Pictures that no longer fit the budget are forgotten, the least
    /// recently used first; the one asked for now is never among them.
    pub fn file(&mut self, ctx: &egui::Context, owner: &str, path: &str, cost: usize) -> String {
        let uri = file_uri(path);
        self.clock += 1;
        // A picture seen before is only marked as used; a new one is charged to the budget
        if let Some(entry) = self.entries.get_mut(&uri) {
            entry.last_used = self.clock;
        } else {
            self.used += cost;
            self.entries.insert(
                uri.clone(),
                Entry {
                    owner: owner.to_owned(),
                    cost,
                    last_used: self.clock,
                },
            );
        }
        // Over the budget: the oldest entry other than this one goes, until it fits or only this one is left
        while self.used > self.budget {
            // The oldest entry other than the one just asked for; none means only that one is left
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(other, _)| **other != uri)
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(other, _)| other.clone())
            else {
                break;
            };
            self.drop_entry(ctx, &oldest);
        }
        uri
    }

    /// Forgets every picture of the window `owner` (it closed).
    pub fn forget_owner(&mut self, ctx: &egui::Context, owner: &str) {
        let doomed: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.owner == owner)
            .map(|(uri, _)| uri.clone())
            .collect();
        // Each one leaves the cache and egui
        for uri in doomed {
            self.drop_entry(ctx, &uri);
        }
    }

    /// Takes `uri` out of the cache and tells egui to let go of its bytes, pixels and texture.
    fn drop_entry(&mut self, ctx: &egui::Context, uri: &str) {
        // An entry that is already gone has nothing to give back
        let Some(entry) = self.entries.remove(uri) else {
            // Nothing to forget
            return;
        };
        self.used = self.used.saturating_sub(entry.cost);
        ctx.forget_image(uri);
    }

    /// The bytes egui keeps for the pictures of the cache.
    #[must_use]
    pub fn used(&self) -> usize {
        self.used
    }

    /// How many pictures the cache knows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the cache knows no picture.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `uri` is a picture of the cache.
    #[must_use]
    pub fn contains(&self, uri: &str) -> bool {
        self.entries.contains_key(uri)
    }
}

/// The cache of `ctx`: one per context, made with the default budget on first use.
#[must_use]
pub fn of(ctx: &egui::Context) -> Arc<Mutex<ThumbCache>> {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::unique("sx-thumb-cache"), || {
            Arc::new(Mutex::new(ThumbCache::new(BUDGET)))
        })
        .clone()
    })
}

/// The URI to show the file at `path` for the window `owner` through the cache of `ctx`.
#[must_use]
pub fn file(ctx: &egui::Context, owner: &str, path: &str, cost: usize) -> String {
    let cache = of(ctx);
    // A panic in another window while it held the lock leaves a cache that is still consistent
    let mut guard = cache.lock().unwrap_or_else(PoisonError::into_inner);
    guard.file(ctx, owner, path, cost)
}

/// Forgets every picture of the window `owner` through the cache of `ctx` (the window closed).
pub fn forget_owner(ctx: &egui::Context, owner: &str) {
    let cache = of(ctx);
    // A panic in another window while it held the lock leaves a cache that is still consistent
    let mut guard = cache.lock().unwrap_or_else(PoisonError::into_inner);
    guard.forget_owner(ctx, owner);
}
