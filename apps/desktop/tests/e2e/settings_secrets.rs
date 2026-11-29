//! Port of `$TS` `apps/desktop/e2e/settings-secrets.test.ts` (F-SET-13, F-SET-19, PS-17): an unrelated settings save costs no
//! encryption and no write of the secrets file. The `$TS` app counts keychain encryptions and secrets-file writes (`secure-store:*`);
//! the Rust app exposes no such counters yet.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
