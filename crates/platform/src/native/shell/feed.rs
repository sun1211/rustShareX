//! A [`Feed`] over a Unix socket: FFmpeg reads it as `unix:<path>`, and its standard input stays free for the `q` that ends it.
//!
//! Original: none (deviation X19, plan v8 U-46). The socket lies in a folder that only this user can enter.

use super::io_error;
use crate::error::{PlatformError, PlatformResult};
use crate::process::Feed;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::retry_on_intr;
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// A reader that takes nothing for this long is stuck.
const STUCK: Duration = Duration::from_secs(5);

/// Tells the sockets of this process apart.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A socket nobody reads yet.
pub struct SocketFeed {
    listener: UnixListener,
    folder: PathBuf,
    address: String,
}

impl SocketFeed {
    /// Opens a socket in a new folder of the temp folder.
    pub fn open() -> PlatformResult<Self> {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        // Short, because the path of a socket has at most 104 bytes
        let folder = std::env::temp_dir().join(format!("sx-feed-{}-{number}", std::process::id()));
        let fail = |error: std::io::Error| io_error(&error, "screen feed");
        // Left by a process that had the same number before
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&folder)
            .map_err(fail)?;
        let path = folder.join("s");
        // The folder goes when the socket cannot be opened
        let listener = UnixListener::bind(&path)
            .and_then(|listener| listener.set_nonblocking(true).map(|()| listener))
            .map_err(|error| {
                let _ = std::fs::remove_dir_all(&folder);
                fail(error)
            })?;
        Ok(Self {
            listener,
            address: format!("unix:{}", path.display()),
            folder,
        })
    }
}

impl Feed for SocketFeed {
    fn address(&self) -> &str {
        &self.address
    }

    fn accept(self: Box<Self>, timeout: Duration) -> PlatformResult<Box<dyn Write + Send>> {
        let broken = |error: std::io::Error| io_error(&error, "screen feed");
        let wait =
            Timespec::try_from(timeout).map_err(|_| PlatformError::Invalid("the time to wait".to_owned()))?;
        // Sleeps until the reader is there
        let came = retry_on_intr(|| poll(&mut [PollFd::new(&self.listener, PollFlags::IN)], Some(&wait)));
        // Nobody came
        if came.map_err(|error| broken(error.into()))? == 0 {
            return Err(PlatformError::TimedOut);
        }
        let (stream, _) = self.listener.accept().map_err(broken)?;
        stream.set_nonblocking(false).map_err(broken)?;
        stream.set_write_timeout(Some(STUCK)).map_err(broken)?;
        // The reader is the only one, so the folder goes with `self`
        Ok(Box::new(stream))
    }
}

impl Drop for SocketFeed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
