//! The GPU options the app starts eframe with (plan v6 card G1): one frame of latency and an 8192 texture side.
//!
//! Spec: card G1 (1) "`desired_maximum_frame_latency: Some(1)` (two drawables instead of three) while a window is not being
//! resized" and (3) "`max_texture_side` in the wgpu setup to **8192** so a 16 k atlas is never allocated". The options are built
//! by the pure function `gpu_options()`. Covers: [G1-1] [G1-3]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::gpu_options;
use sharex_desktop::ui_host::egui_wgpu::WgpuConfiguration;

/// Runs a future to its end on this thread (the adapter request answers at once).
#[cfg(target_os = "macos")]
fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    let mut future = std::pin::pin!(future);
    // Poll until the future answers
    loop {
        // The answer, or another turn
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

/// Covers: [G1-1] the surface keeps at most one frame queued; the default of eframe is two (the sanity line makes this fail if
/// eframe's own default ever changed to one, so the test cannot pass on defaults by accident).
#[test]
fn the_native_options_ask_for_one_frame_of_latency() {
    assert_eq!(
        WgpuConfiguration::default().surface.desired_maximum_frame_latency,
        Some(2),
        "eframe's default changed: the card's premise is gone"
    );
    assert_eq!(gpu_options().surface.desired_maximum_frame_latency, Some(1));
}

/// Covers: [G1-3] the device is created with a texture side of 8192, which is what the glyph atlas is limited by.
#[cfg(target_os = "macos")]
#[test]
fn the_device_asks_for_an_8k_texture_side() {
    use sharex_desktop::ui_host::egui_wgpu::WgpuSetup;
    // The app lets eframe create the device, so the setup holds the descriptor to look at
    let WgpuSetup::CreateNew(setup) = gpu_options().wgpu_setup else {
        panic!("the app lets eframe create the device");
    };
    // The real Metal adapter of this Mac, so the descriptor closure runs as it does at start
    let instance = sharex_desktop::ui_host::wgpu::Instance::new(
        sharex_desktop::ui_host::wgpu::InstanceDescriptor::new_without_display_handle(),
    );
    let adapters = block_on(instance.enumerate_adapters(sharex_desktop::ui_host::wgpu::Backends::METAL));
    let adapter = adapters.first().expect("a Metal adapter");
    let descriptor = (setup.device_descriptor)(adapter);
    // The limit the device is created with is what epaint sizes its atlas by
    assert_eq!(descriptor.required_limits.max_texture_dimension_2d, 8192);
}
