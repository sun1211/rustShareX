//! Which graphics drivers the windows need on Linux (T1d), pure, with its table in `crates/ui-host`.
//!
//! wgpu loads the Vulkan and the OpenGL drivers side by side and draws with one of them; the other kept 12 MB of memory for as long as a
//! window was open. So a stack starts with Vulkan alone, and OpenGL is only loaded when Vulkan does not serve this computer.

/// What the first window found out about Vulkan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VulkanTrial {
    /// No Vulkan driver could draw on the window.
    Failed,
    /// It draws with the processor.
    Software,
    /// It draws with the graphics card.
    Hardware,
}

/// Whether OpenGL is needed as well. An older graphics card may have an OpenGL driver only, next to a Vulkan driver that draws in
/// software: `has_card` says that there is a card such a driver could use.
pub fn needs_opengl(trial: VulkanTrial, has_card: bool) -> bool {
    match trial {
        VulkanTrial::Failed => true,
        VulkanTrial::Software => has_card,
        VulkanTrial::Hardware => false,
    }
}
