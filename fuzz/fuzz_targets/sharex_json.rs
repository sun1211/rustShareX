#![no_main]
//! Bytes read as Newtonsoft-style JSON.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // JSON is text
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = sx_sharex_json::read_json(text);
    }
});
