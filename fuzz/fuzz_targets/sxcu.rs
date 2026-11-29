#![no_main]
//! Bytes parsed as a custom uploader (`.sxcu`) and as a response template.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Only text can be a `.sxcu` file
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = sx_sxcu::decode_sxcu(text);
        let _ = sx_sxcu::prepare_import(text, "1.0.0");
        // The same text as a template syntax
        let _ = sx_sxcu::parse_syntax(text, &mut |_, _| Ok(None));
    }
});
