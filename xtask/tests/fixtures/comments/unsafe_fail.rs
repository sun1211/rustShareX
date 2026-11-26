// Deliberate violation: an unsafe block without a SAFETY comment.
fn read(p: *const u8) -> u8 {
    unsafe { *p }
}
