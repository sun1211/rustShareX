# 0017 · FTPS and SFTP trust on first use

- **Status:** Proposed
- **Date:** 2026-11-27
- **Card:** R7-01
- **Deciders:** owner (+ copilot-cli)

## Context

The original `FTPSClient` accepted every certificate and `SftpClient` showed a host-key fingerprint prompt. `$TS`
(X9) records the fingerprint on first connect. `crates/platform/src/native/common/net/trust.rs` already implements the
`TrustStore` trait with a memory store and a JSON file store: ids look like `ssh://host:22` and `ftps://host:21`.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. Accept everything (original FTPS) | Parity, simple | Silent man-in-the-middle |
| B. OS trust store only | No prompts | Self-signed FTPS and every SFTP host key fail |
| C. Trust on first use, pin fingerprint, refuse changes | Works for self-signed and SFTP; detects change | First connection is unauthenticated |

## Decision

Option C. The first connection to `host:port` pins the fingerprint; a later different fingerprint fails with
`Permission` before any password is sent; the user accepts a new key explicitly (`forget`, then reconnect).
Fingerprints are public data, stored as plain JSON in the settings folder.

## Consequences

Differs from the original FTPS (deviation X9, documented). The UI card (R7-12) must show the fingerprint prompt.
Watch: tests for first use, match, mismatch and forget (in `trust.rs`); FTPS/SFTP clients themselves are still R7-01 work.
