//! The native messaging host loop (Original: `ShareX.NativeMessagingHost`): read one framed message, echo it, hand it
//! to the app.
//!
//! Ported from `$TS apps/desktop/src/native-messaging-host/index.ts` (`runHost`).
use crate::{NativeFrame, decode_native_frame, encode_native_frame, native_input_arguments};

/// What the host process needs from its environment.
pub trait HostIo {
    /// Writes bytes to stdout (the echo the browser waits for).
    fn write(&mut self, bytes: &[u8]);
    /// Stores the message in a temp file and returns its path.
    fn write_temp_file(&mut self, text: &str) -> String;
    /// Starts the app detached with these arguments.
    fn launch(&mut self, args: &[String]);
}

/// Reads one message from the chunks, echoes it, hands it to the app. False when no usable message arrived.
pub fn run_host<C: AsRef<[u8]>>(stdin: impl IntoIterator<Item = C>, io: &mut dyn HostIo) -> bool {
    let mut received: Vec<u8> = Vec::new();
    // Collect stdin until one whole frame is available
    for chunk in stdin {
        received.extend_from_slice(chunk.as_ref());
        // Match on the frame state; end-of-line comments below cover each arm
        match decode_native_frame(&received) {
            // A broken length ends the host without launching anything
            NativeFrame::Invalid => return false, // nothing to launch
            // A whole frame: echo, store and launch
            NativeFrame::Message { text, .. } => {
                // 1. Echo (the browser waits for an answer), 2. temp file, 3. start the app
                io.write(&encode_native_frame(&text));
                let file = io.write_temp_file(&text);
                io.launch(&native_input_arguments(&file));
                // Done after the first message
                return true;
            }
            // Keep reading
            NativeFrame::Incomplete => {}
        }
    }
    // stdin closed before a whole frame arrived
    false
}
