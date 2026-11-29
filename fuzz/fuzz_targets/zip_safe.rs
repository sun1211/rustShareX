#![no_main]
//! Bytes read as a `.sxb` backup and as a `.sxie` package; hostile archives must be refused, never panic.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The backup reader and the image-effects package reader share the archive rules
    let _ = sx_zip_safe::read_sxb(data);
    let _ = sx_zip_safe::read_sxie(data, 16 * 1024 * 1024);
});
