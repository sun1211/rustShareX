//! `PermissionInspector` on Windows: a desktop program needs none of the macOS permissions, so all are granted (R5-03).
//!
//! Original: none (the original has no permission screen).

use super::WindowsPlatform;
use crate::error::PlatformResult;
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};

impl PermissionInspector for WindowsPlatform {
    fn status(&self, _kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        Ok(PermissionStatus::Granted)
    }

    fn request(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        // There is nothing to ask for
        self.status(kind)
    }
}
