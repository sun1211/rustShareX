//! Which graphics drivers the windows need on Linux: Vulkan alone unless it does not serve the computer.
//!
//! Spec: T1d (memory with a window open) without losing the graphics card of a computer that has an OpenGL driver only.

use sx_ui_host::drivers::{VulkanTrial, needs_opengl};

/// Covers: [T1d] every outcome of the first window, on a computer with and without a graphics card.
#[test]
fn opengl_is_loaded_only_when_vulkan_is_not_enough() {
    // (what Vulkan did, a card exists, OpenGL is needed)
    let table = [
        // The card draws: one driver is enough
        (VulkanTrial::Hardware, true, false),
        // The card may have an OpenGL driver, and drawing in software would be slow
        (VulkanTrial::Software, true, true),
        // No card (a virtual machine, a remote desktop): both would draw in software
        (VulkanTrial::Software, false, false),
        // Nothing could be drawn: whatever else there is
        (VulkanTrial::Failed, true, true),
        (VulkanTrial::Failed, false, true),
    ];
    // Each row of the table
    for (trial, has_card, expected) in table {
        assert_eq!(
            needs_opengl(trial, has_card),
            expected,
            "{trial:?}, card {has_card}"
        );
    }
}
