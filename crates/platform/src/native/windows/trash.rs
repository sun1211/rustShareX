//! Moves files to the Recycle Bin.
//!
//! Original: `FileHelpers.DeleteFile` with `RecycleOption.SendToRecycleBin`. The shell deletes for good what has no Recycle Bin
//! (a network share, a file too large for it); a progress sink refuses that before it happens, so a file is never lost.

use super::support::{in_apartment, os_error, wide};
use crate::error::{PlatformError, PlatformResult};
use std::path::Path;
use windows::Win32::Foundation::{E_ABORT, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, IBindCtx};
use windows::Win32::UI::Shell::{
    FOF_NO_UI, FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation,
    IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SHCreateItemFromParsingName,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, PCWSTR, Ref, Result as OsResult, implement};

/// Refuses every deletion that would not go to the Recycle Bin.
#[implement(IFileOperationProgressSink)]
struct OnlyRecycle;

/// Whether the shell says this deletion goes to the Recycle Bin.
fn recycles(flags: u32) -> bool {
    flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0
}

// Only the question before a deletion matters; every other notice is accepted
impl IFileOperationProgressSink_Impl for OnlyRecycle_Impl {
    fn StartOperations(&self) -> OsResult<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> OsResult<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> OsResult<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> OsResult<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> OsResult<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> OsResult<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> OsResult<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> OsResult<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> OsResult<()> {
        // An error here cancels the deletion and leaves the item where it is
        if recycles(flags) {
            Ok(())
        } else {
            Err(E_ABORT.into())
        }
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, _: HRESULT, _: Ref<IShellItem>) -> OsResult<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> OsResult<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> OsResult<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> OsResult<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> OsResult<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> OsResult<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> OsResult<()> {
        Ok(())
    }
}

/// Moves the item at the absolute path `name` to the Recycle Bin.
fn recycle(name: &[u16], subject: &str) -> PlatformResult<()> {
    let failed = |e: windows::core::Error| os_error(subject, &e);
    // SAFETY: `name` is NUL-terminated text that outlives the call
    let item: IShellItem =
        // The shell works on items, not on paths
        match unsafe { SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None::<&IBindCtx>) } {
            Ok(item) => item,
            // Gone in between: the same as a missing path, nothing was lost
            Err(e)
                if [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]
                    .iter()
                    .any(|c| e.code() == c.to_hresult()) =>
            {
                // Nothing left to move
                return Ok(());
            }
            // Any other reason keeps the file
            Err(e) => return Err(failed(e)),
        };
    let sink: IFileOperationProgressSink = OnlyRecycle.into();
    // SAFETY: the thread is in a single-threaded apartment, as the interface asks; every object is live
    let aborted = unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).map_err(failed)?;
        operation
            .SetOperationFlags(FOF_NO_UI | FOFX_RECYCLEONDELETE | FOFX_ADDUNDORECORD)
            .map_err(failed)?;
        operation.DeleteItem(&item, &sink).map_err(failed)?;
        operation.PerformOperations().map_err(failed)?;
        operation.GetAnyOperationsAborted().map_err(failed)?
    };
    // The sink refused, or Windows did: the item is still there
    if aborted.as_bool() {
        return Err(PlatformError::Io(format!(
            "{subject}: it cannot go to the Recycle Bin"
        )));
    }
    Ok(())
}

/// Moves `path` (which exists) to the Recycle Bin, from where the user can restore it.
pub fn move_to_trash(path: &Path) -> PlatformResult<()> {
    let subject = path.display().to_string();
    // The shell only takes absolute paths
    let absolute = std::path::absolute(path).map_err(|e| PlatformError::Io(format!("{subject}: {e}")))?;
    let text = absolute.to_string_lossy();
    // It does not know the `\\?\` form that `canonicalize` returns
    let name = wide(text.strip_prefix(r"\\?\").unwrap_or(&text));
    in_apartment(COINIT_APARTMENTTHREADED, || recycle(&name, &subject))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-FS-TRASH] a deletion without the "recycle" flag is refused
    #[test]
    fn only_recycling_deletions_pass() {
        assert!(recycles(0x80));
        assert!(recycles(0x82));
        assert!(!recycles(0));
        assert!(!recycles(0x02));
    }
}
