//! `PermissionInspector` on Linux: no privacy permission stands between a program and X11, so all are granted (R5-03).

use super::LinuxPlatform;
use crate::error::PlatformResult;
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};

impl PermissionInspector for LinuxPlatform {
    fn status(&self, _kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        Ok(PermissionStatus::Granted)
    }

    fn request(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        self.status(kind)
    }
}
