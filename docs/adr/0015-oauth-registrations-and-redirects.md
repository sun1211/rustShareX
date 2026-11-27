# 0015 · OAuth app registrations and redirect handling

- **Status:** Proposed
- **Date:** 2026-11-27
- **Card:** R7-04
- **Deciders:** owner (+ copilot-cli)

## Context

Dropbox, Google, OneDrive, Box, Imgur, Pastebin, Flickr and others need OAuth. The original ShareX embeds its own app
ids and secrets and used a local `HttpListener` or a PIN. `$TS` (X12) moved to a loopback receiver. R7-01 will provide
the loopback receiver in `crates/platform` (not yet implemented). The app ids and per-provider redirect rules are
owner-controlled facts that the repository does not contain.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. Loopback redirect `http://127.0.0.1:<port>` + PKCE | No secret needed for public clients; standard | Some providers require a fixed port or refuse loopback |
| B. Custom URI scheme | Works without a port | Needs OS registration per platform |
| C. PIN / copy-paste code | Works everywhere | Poor UX; only for providers that offer it (Imgur, Pastebin) |

## Decision

Proposed: A by default with PKCE, C where the original used a PIN and the provider supports it, B only if a provider
rejects loopback. Tokens go to `SecureStore` (ADR 0010). Open questions for the owner: who registers the app ids per
provider, the fixed ports each provider accepts, and whether client secrets may ship in the binary.

## Consequences

R7-04 can implement flavours behind one `OAuthFlow` trait and test with a fake loopback. Live provider runs stay NOT
VERIFIED until the owner supplies registrations (plan OI-C2).
