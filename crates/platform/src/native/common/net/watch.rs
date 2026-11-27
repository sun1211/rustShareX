//! Runs a blocking call on a worker thread while the caller watches its cancel token (shared by FTP, SFTP, SMTP).
//!
//! Original: none (the .NET clients abort through `Thread.Abort`/`CancellationToken` callbacks).
//! Ported from: `$TS` jobs' `AbortSignal` handling in `ftp-client.ts` and `smtp-client.ts`.

use crate::error::{PlatformError, PlatformResult};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
use sx_contracts::cancel::Cancel;

/// How often the calling thread looks at the cancel token while the worker is busy.
pub(super) const POLL: Duration = Duration::from_millis(25);

/// Runs `work` on a worker thread and returns its result; a cancel token that is set returns `Cancelled` within one
/// [`POLL`]. The abandoned worker ends at its own I/O timeout and its result is dropped (so a connection that opens
/// after the cancel is closed at once).
pub(super) fn run_cancellable<T: Send + 'static>(
    cancel: &dyn Cancel,
    work: impl FnOnce() -> PlatformResult<T> + Send + 'static,
) -> PlatformResult<T> {
    // A token that is already set stops the call before the first byte
    if cancel.is_cancelled() {
        return Err(PlatformError::Cancelled);
    }
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("sx-net-worker".into())
        .spawn(move || {
            // The caller may be gone (cancelled): then the value is dropped here, closing its connection
            let _ = tx.send(work());
        })
        .map_err(|_| PlatformError::Io("cannot start the network worker".into()))?;
    // One iteration per poll slice until the worker answers or the token is set
    loop {
        // Either the worker answered or the slice timed out
        match rx.recv_timeout(POLL) {
            // The worker's own result, success or failure
            Ok(result) => return result,
            // Nothing yet: look at the token, then wait again
            Err(RecvTimeoutError::Timeout) => {
                // Cancelled: stop waiting, the worker is left to finish alone
                if cancel.is_cancelled() {
                    // Report cancellation to the caller
                    return Err(PlatformError::Cancelled);
                }
            }
            // The worker panicked before answering
            Err(RecvTimeoutError::Disconnected) => {
                // The channel is gone, so no result will ever arrive
                return Err(PlatformError::Io("network worker failed".into()));
            }
        }
    }
}
