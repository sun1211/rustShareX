#![no_main]
//! Bytes read as the legacy history files (JSON lines and XML).

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // History files are text
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = sx_history_format::parse_history_json(text);
        let _ = sx_history_format::parse_history_xml(text);
    }
});
