#![no_main]
//! Bytes read as a framed native message; a complete frame's body is parsed as a message too.

use libfuzzer_sys::fuzz_target;
use sx_native_message::NativeFrame;

fuzz_target!(|data: &[u8]| {
    // A complete frame carries JSON text for the message parser
    if let NativeFrame::Message { text, .. } = sx_native_message::decode_native_frame(data) {
        // Only well-formed JSON reaches the parser
        if let Ok(json) = serde_json::from_str(&text) {
            let _ = sx_native_message::parse_native_message(&json);
        }
    }
});
