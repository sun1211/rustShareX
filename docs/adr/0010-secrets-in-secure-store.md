# 0010 · Secrets only in `SecureStore`; legacy secret import

- **Status:** Proposed
- **Date:** 2026-11-27
- **Card:** R4-02
- **Deciders:** owner (+ copilot-cli)

## Context

The original ShareX keeps tokens and passwords in `ApplicationConfig.json`/`UploadersConfig.json`, partly wrapped with
Windows DPAPI (`$DPAPIEncrypted$`). Convention §13 forbids secrets in logs, settings JSON and `state.inspect`.
`crates/platform/src/secure_store.rs` already defines the `SecureStore` trait (native: OS keychain through `keyring`).
`R4-02` imports an original or `$TS` install (`libs`-free feature code, `install_import.rs`) and has no native
decryptor yet (`LegacySecretDecryptor` is a trait; a blob without one is blanked and listed).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. OS keychain through `SecureStore` only | Same on 3 OSes, no secret on disk | Headless Linux has no keychain; needs a fallback |
| B. Encrypted file with a key next to it | Works everywhere | The key is on disk: weak, and a new crypto surface |
| C. Keep secrets in settings JSON like the original | Parity | Breaks convention §13 |

## Decision

Option A. Secrets live only in `SecureStore`; settings JSON holds names (`File:Path`), never values. Import reads source
files read-only, moves plain secrets into the store through the normal save, and decrypts `$DPAPIEncrypted$` values
through a platform `LegacySecretDecryptor` (Windows DPAPI). Where no decryptor exists the value is blanked and listed
in `secretsToReenter`. Open question: the Linux headless fallback (Secret Service absent) is not decided; until the
owner answers, saving a secret there returns `Unsupported` rather than writing it to disk.

## Consequences

Secrets never reach JSON, logs or reports (asserted in `tests/install.rs`). Follow-ups: the native DPAPI decryptor and
the `fixtures/ts-install/` fixtures (R4-02 tail, lane D for Windows). Watch: any new settings field holding a secret
must be registered with the secret-path list.
