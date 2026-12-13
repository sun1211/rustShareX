# 0021 · Password cipher of settings backups (`aes-gcm`, `scrypt`)

- **Status:** Proposed
- **Date:** 2026-12-13
- **Card:** R-17 (`docs/plan/v3/08-task-cards.md`, question Q2)
- **Deciders:** owner (+ agent)

## Context

Exporting settings with a password writes the secrets bundle of the `.sxb` archive encrypted (deviation X3), and importing one
asks for that password. The settings feature has the `SecretsCipher` trait but no implementation was composed, so both
directions were refused (`settings.export_no_cipher`, `settings.import_no_cipher`). `$TS` has the cipher in
`packages/node/src/node-secrets-cipher.ts`: AES-256-GCM, key from the password by scrypt (N = 2^15, r = 8, p = 1, 32 bytes),
blob `salt (16) | iv (12) | tag (16) | ciphertext`. `Cargo.lock` already holds `aes-gcm` 0.11.1 and `scrypt` 0.12.0 (through
`pkcs5`), so nothing new is downloaded.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. `aes-gcm` + `scrypt` (RustCrypto), same blob as `$TS` | A backup opens in either app; both crates are already in `Cargo.lock`; pure Rust | Two direct dependencies; the library puts the tag after the cipher text, so the code reorders it |
| B. Another cipher or key derivation (ChaCha20-Poly1305, Argon2) | Newer defaults | A backup written by the TypeScript app would not open, and the other way round |
| C. Keep refusing the export | Nothing to maintain | The feature of the TypeScript app is missing |

## Decision

A. `aes-gcm` (`default-features = false`, features `aes` and `alloc`) and `scrypt` (`default-features = false`) are direct
dependencies of `libs/config`, where `backup::secrets_cipher` holds the two pure functions `seal` and `open` (the salt and the
iv are arguments, so a test can pin them). `getrandom` 0.4 (already used by the upload feature) is a direct dependency of
`apps/desktop`, whose `PasswordCipher` draws a fresh salt and iv for every export and implements `SecretsCipher`. A blob shorter
than 44 bytes is "damaged"; a failed tag is "wrong password" (the settings feature turns both into
`settings.import_wrong_password` before it writes anything).

## Consequences

- Deriving the key costs about 32 MiB of memory and some 100 to 300 ms per export or import, on the thread that runs the
  command.
- A password is its UTF-8 bytes, as Node passes a string; a password typed with a different Unicode normalisation in the two apps
  derives a different key.
- `cargo deny` must accept the licences of the two crates (MIT or Apache-2.0).
- Check: `cargo test -p sx-config backup::secrets_cipher` (to be written by the owner) and the export/import cases of
  `features/core/settings`.
