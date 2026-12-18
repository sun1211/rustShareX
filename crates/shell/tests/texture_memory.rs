//! The shell makes egui forget the bytes and pixels of a picture once its texture exists (plan v6 card L1 (5)).
//!
//! Spec: card L1 (5): "`ctx.options_mut(|o| o.reduce_texture_memory = true)` (default `false`; after a texture is made the loaders
//! forget the source bytes and the decoded image), set where the context is created". Without it every picture shown keeps
//! three copies (the file's bytes, the decoded pixels, the texture) until `forget_image`.
//! Run: `cargo test -p sx-shell --test texture_memory`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use eframe::egui::Context;
use sx_kernel::scheduler::SystemClock;
use sx_shell::Shell;

/// Covers: [L1-5] a shell's context drops what egui keeps of a picture once the texture is made.
#[test]
fn the_shell_sets_reduce_texture_memory_on_its_context() {
    let ctx = Context::default();
    // egui's own default is off
    assert!(!ctx.options(|o| o.reduce_texture_memory));
    let kernel = sx_kernel::KernelBuilder::new().build().expect("build");
    let dispatcher = sx_kernel::Dispatcher::new(kernel.registry, kernel.store);
    let _shell = Shell::new(&ctx, dispatcher, Arc::new(SystemClock::new())).expect("shell");
    assert!(ctx.options(|o| o.reduce_texture_memory));
}
