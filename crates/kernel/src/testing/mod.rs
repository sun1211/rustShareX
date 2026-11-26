//! The kernel test kit (R1-09, feature `testing`): a built kernel with a fake clock and fake platform, `settle()`
//! and `dispatch_as`, plus the robustness harness.
//!
//! Original: none (new architecture). Ported from: `$TS packages/core/src/testing/harness.ts`.

mod kit;
mod platform;
pub mod robustness;

pub use kit::{SettleError, TestKernel, TestKernelBuilder};
pub use platform::fake_platform;
