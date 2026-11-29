#![no_main]
//! Bytes read as `ApplicationConfig` text: leniently normalised and migrated.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Settings files are text
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = sx_config::application::decode(text);
    }
});
