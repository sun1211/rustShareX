//! egui's painter, which on Linux starts with the Vulkan drivers alone (see [`crate::drivers`]).

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

#[cfg(target_os = "linux")]
use crate::drivers::{VulkanTrial, needs_opengl};
use egui::ViewportId;
use egui_wgpu::{RendererOptions, WgpuConfiguration, WgpuError, winit::Painter as EguiPainter};
use winit::window::Window;

/// Set once Vulkan alone was not enough: the later stacks of this process load every driver at once.
#[cfg(target_os = "linux")]
static ALL_DRIVERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// egui's painter with the choice of the drivers. Everything but the first window goes straight to egui's painter.
pub struct Painter {
    inner: EguiPainter,
    /// How to build the painter with every driver; `None` once the choice is made.
    #[cfg(target_os = "linux")]
    trial: Option<(egui::Context, WgpuConfiguration, bool, RendererOptions)>,
}

impl Deref for Painter {
    type Target = EguiPainter;

    fn deref(&self) -> &EguiPainter {
        &self.inner
    }
}

impl DerefMut for Painter {
    fn deref_mut(&mut self) -> &mut EguiPainter {
        &mut self.inner
    }
}

/// `config` without the OpenGL drivers; `None` when there is nothing to choose between.
#[cfg(target_os = "linux")]
fn vulkan_only(config: &WgpuConfiguration) -> Option<WgpuConfiguration> {
    use egui_wgpu::wgpu::Backends;
    // An earlier stack of this process needed OpenGL
    if ALL_DRIVERS.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let mut config = config.clone();
    // A device that exists already has its driver
    let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup else {
        return None;
    };
    let backends = &mut setup.instance_descriptor.backends;
    // `WGPU_BACKEND` may have asked for one kind only
    if !backends.contains(Backends::VULKAN | Backends::GL) {
        return None;
    }
    backends.remove(Backends::GL);
    Some(config)
}

/// Whether the computer has a graphics card with a driver in the kernel.
#[cfg(target_os = "linux")]
fn has_card() -> bool {
    // Each card has a "render node" there; a folder that is missing means none
    std::fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().starts_with("renderD"))
}

impl Painter {
    /// The painter for `config` (`see_through`: its windows may be transparent); on Linux with the Vulkan drivers alone until the first window shows whether they are enough.
    pub async fn new(
        ctx: egui::Context,
        config: WgpuConfiguration,
        see_through: bool,
        options: RendererOptions,
    ) -> Self {
        #[cfg(target_os = "linux")]
        // The configuration with every driver is kept for the case that Vulkan is not enough
        if let Some(vulkan) = vulkan_only(&config) {
            return Self {
                inner: EguiPainter::new(ctx.clone(), vulkan, see_through, options).await,
                trial: Some((ctx, config, see_through, options)),
            };
        }
        Self {
            inner: EguiPainter::new(ctx, config, see_through, options).await,
            #[cfg(target_os = "linux")]
            trial: None,
        }
    }

    /// egui's `set_window`. The first window decides whether the painter is built again with every driver: nothing was drawn before it,
    /// so nothing is lost.
    pub async fn set_window(&mut self, id: ViewportId, window: Option<Arc<Window>>) -> Result<(), WgpuError> {
        let result = self.inner.set_window(id, window.clone()).await;
        #[cfg(target_os = "linux")]
        // Only a window tries the drivers; taking the trial out makes this the only time
        if window.is_some()
            && let Some((ctx, config, see_through, options)) = self.trial.take()
        {
            use egui_wgpu::wgpu::DeviceType;
            // What the window was given to draw with
            let trial = match (&result, self.inner.render_state()) {
                (Ok(()), Some(state)) if state.adapter.get_info().device_type == DeviceType::Cpu => {
                    VulkanTrial::Software
                }
                (Ok(()), Some(_)) => VulkanTrial::Hardware,
                _ => VulkanTrial::Failed,
            };
            // Start again with every driver, now and for the later stacks
            if needs_opengl(trial, has_card()) {
                log::info!("Vulkan alone is not enough ({trial:?}); loading the OpenGL drivers too");
                ALL_DRIVERS.store(true, std::sync::atomic::Ordering::Relaxed);
                // The old painter lets go of the window before the new one draws on it
                self.inner.destroy();
                self.inner = EguiPainter::new(ctx, config, see_through, options).await;
                return self.inner.set_window(id, window).await;
            }
        }
        result
    }
}
