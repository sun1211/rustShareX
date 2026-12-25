//! The `ThumbCache` of plan v6 card L1: the one owner of the picture URIs the UI hands to egui.
//!
//! Spec: card L1 (4): "byte budget 24 MB, LRU, `ctx.forget_image(uri)` on eviction, a window's entries are dropped by
//! `ThumbCache::forget_owner(window)`". The egui side is observed through the bytes loader: a URI registered with
//! `include_bytes` is held by egui until `forget_image` drops it, so its `byte_size` shows whether the cache forgot it.
//! Run: `cargo test -p sx-ui-kit --test thumb`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_ui_kit::thumb::{ThumbCache, decoded_cost, file_uri};

/// What egui's bytes loaders hold, in bytes.
fn held(ctx: &egui::Context) -> usize {
    ctx.loaders()
        .bytes
        .lock()
        .iter()
        .map(|loader| loader.byte_size())
        .sum()
}

/// Puts `len` bytes into egui under the file URI of `path`, as a picture that was shown would be.
fn shown(ctx: &egui::Context, path: &str, len: usize) {
    ctx.include_bytes(format!("file://{path}"), vec![7_u8; len]);
}

/// Covers: [L1-4] over the budget the least recently used picture is dropped from the cache and forgotten by egui.
#[test]
fn over_the_budget_the_oldest_entry_is_evicted_and_forgotten() {
    let ctx = egui::Context::default();
    let mut cache = ThumbCache::new(300);
    // Three pictures of cost 100 fill the budget exactly
    for name in ["a", "b", "c"] {
        let path = format!("/tmp/{name}.png");
        shown(&ctx, &path, 1000);
        cache.file(&ctx, "toast", &path, 100);
    }
    assert_eq!((cache.len(), cache.used()), (3, 300));
    assert_eq!(held(&ctx), 3000);
    // A fourth goes over: `a`, the oldest, is evicted and egui lets go of its bytes
    shown(&ctx, "/tmp/d.png", 1000);
    let uri = cache.file(&ctx, "toast", "/tmp/d.png", 100);
    assert_eq!(uri, "file:///tmp/d.png");
    assert_eq!((cache.len(), cache.used()), (3, 300));
    assert!(!cache.contains("file:///tmp/a.png"));
    assert!(cache.contains("file:///tmp/b.png") && cache.contains("file:///tmp/d.png"));
    assert_eq!(held(&ctx), 3000, "egui still holds the evicted picture");
}

/// Covers: [L1-4] a picture that is shown again counts as used: the one nobody asked for lately goes first.
#[test]
fn asking_for_an_entry_again_protects_it() {
    let ctx = egui::Context::default();
    let mut cache = ThumbCache::new(200);
    cache.file(&ctx, "toast", "/tmp/a.png", 100);
    cache.file(&ctx, "toast", "/tmp/b.png", 100);
    // `a` is asked for again, so `b` is now the oldest
    cache.file(&ctx, "toast", "/tmp/a.png", 100);
    cache.file(&ctx, "toast", "/tmp/c.png", 100);
    assert!(cache.contains("file:///tmp/a.png"));
    assert!(!cache.contains("file:///tmp/b.png"));
    // The same file twice is one entry, charged once
    assert_eq!(cache.used(), 200);
}

/// Covers: [L1-4] closing a window drops its pictures and only its pictures.
#[test]
fn forget_owner_drops_only_that_windows_entries() {
    let ctx = egui::Context::default();
    let mut cache = ThumbCache::new(10_000);
    // Two windows, each with a picture egui holds
    shown(&ctx, "/tmp/toast.png", 500);
    shown(&ctx, "/tmp/preview.png", 700);
    cache.file(&ctx, "toast", "/tmp/toast.png", 100);
    cache.file(&ctx, "tasks", "/tmp/preview.png", 400);
    cache.forget_owner(&ctx, "toast");
    assert!(!cache.contains("file:///tmp/toast.png"));
    assert!(cache.contains("file:///tmp/preview.png"));
    assert_eq!(cache.used(), 400);
    assert_eq!(
        held(&ctx),
        700,
        "egui kept the other window's picture and let go of the toast's"
    );
}

/// The cost of a decoded picture is what egui keeps: four bytes a pixel.
#[test]
fn a_decoded_picture_costs_four_bytes_a_pixel() {
    assert_eq!(decoded_cost(192, 108), 192 * 108 * 4);
    assert_eq!(decoded_cost(0, 50), 0);
}

/// Covers: [L1-4] one cache belongs to one context, and a second look finds the same one.
#[test]
fn the_cache_of_a_context_is_one_shared_cache() {
    let ctx = egui::Context::default();
    let uri = sx_ui_kit::thumb::file(&ctx, "toast", "/tmp/a.png", 100);
    assert_eq!(uri, "file:///tmp/a.png");
    assert!(
        sx_ui_kit::thumb::of(&ctx)
            .lock()
            .unwrap()
            .contains("file:///tmp/a.png")
    );
    // Another context has its own
    let other = egui::Context::default();
    assert_eq!(sx_ui_kit::thumb::of(&other).lock().unwrap().len(), 0);
}

/// The address of a picture on every OS. egui reads what follows `file://` as a host name on Windows, so a drive needs a third
/// slash and a network path gives its own server; without that the toast shows a warning sign in place of the picture.
#[test]
fn a_windows_path_is_not_read_as_a_server() {
    assert_eq!(file_uri("/home/a b/x.png"), "file:///home/a b/x.png");
    assert_eq!(file_uri(r"D:\pics\x.png"), r"file:///D:\pics\x.png");
    assert_eq!(file_uri("c:/pics/x.png"), "file:///c:/pics/x.png");
    assert_eq!(file_uri(r"\\nas\pics\x.png"), r"file://nas\pics\x.png");
}
