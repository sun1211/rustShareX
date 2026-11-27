//! What the FTP and SFTP sessions share: path checks, the cancel handle and the counting body reader.
//!
//! Original: none. Ported from: `$TS packages/node/src/remote-storage.ts`.

use crate::error::{PlatformError, PlatformResult};
use std::io::Read;
use std::sync::Arc;
use sx_contracts::cancel::Cancel;

/// A cancel token a session keeps for its whole life (the trait's `connect` only borrows one).
pub type SharedCancel = Arc<dyn Cancel + Send + Sync>;

/// Bytes handed to the network per read: progress and cancel granularity.
pub(super) const CHUNK: usize = 64 * 1024;

/// A remote path must be absolute and must not carry a line break or NUL: FTP is a line protocol, so a path such as
/// `/a\r\nDELE /b` would otherwise be a second command.
pub(super) fn check_path(path: &str) -> PlatformResult<()> {
    // Relative paths depend on a working directory the caller never sees
    if !path.starts_with('/') {
        return Err(PlatformError::Invalid(format!(
            "remote path {path:?} is not absolute"
        )));
    }
    // Control characters would split an FTP command or truncate a C string on the server
    if path.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return Err(PlatformError::Invalid(
            "remote path has a control character".into(),
        ));
    }
    Ok(())
}

/// Marker of the error a stopped body reader returns. Never `Interrupted`: `std::io::copy` retries that kind forever.
const STOPPED: &str = "sharex-transfer-stopped";

/// Feeds a byte slice to a client in chunks, counting progress and failing once the cancel token is set.
pub(super) struct SliceBody<'a> {
    data: &'a [u8],
    pos: usize,
    progress: &'a mut dyn FnMut(u64),
    cancel: Option<&'a SharedCancel>,
    /// True once a read failed because of the token.
    pub(super) cancelled: bool,
}

impl<'a> SliceBody<'a> {
    /// A reader over `data`; `progress` gets the bytes handed out so far after each chunk.
    pub(super) fn new(
        data: &'a [u8],
        progress: &'a mut dyn FnMut(u64),
        cancel: Option<&'a SharedCancel>,
    ) -> Self {
        Self {
            data,
            pos: 0,
            progress,
            cancel,
            cancelled: false,
        }
    }
}

impl Read for SliceBody<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // The token is looked at before every chunk, so a stop costs at most one chunk
        if self.cancel.is_some_and(|c| c.is_cancelled()) {
            self.cancelled = true;
            return Err(std::io::Error::other(STOPPED));
        }
        let rest = self.data.get(self.pos..).unwrap_or_default();
        let n = rest.len().min(buf.len()).min(CHUNK);
        // Copy the chunk; an empty rest answers 0 (end of body)
        if let (Some(dst), Some(src)) = (buf.get_mut(..n), rest.get(..n)) {
            dst.copy_from_slice(src);
        }
        self.pos += n;
        // Progress only moves forward and ends at the total
        if n > 0 {
            (self.progress)(self.pos as u64);
        }
        Ok(n)
    }
}
