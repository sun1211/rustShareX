fn read(p: *const u8) -> u8 {
    // SAFETY: the caller passes a pointer to a live byte
    unsafe { *p }
}
