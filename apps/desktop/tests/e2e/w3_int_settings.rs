//! The DPAPI-encrypted secret fields of `$TS` `w3-int-settings.test.ts` (B-21, card R5-21).
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-SET-19] an encrypted secret that cannot be decrypted here is blanked, listed to re-enter, and not saved
#[test]
#[ignore = "needs a native file dialog answer hook for the import wizard (R5-13 gap): B-19 follow-up"]
fn an_encrypted_secret_that_cannot_be_decrypted_here_is_blanked_listed_to_re_enter_and_not_saved() {
    panic!("not ported yet: see the ignore reason");
}
