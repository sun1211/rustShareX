# 0015 · OAuth app registrations and redirect handling

- **Status:** Accepted for the flavours (R7-04); real registrations remain an owner action (NOT VERIFIED)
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

## Implemented (R7-04, `features/domain/upload`)

Five flavours, chosen by the settings member of the account (`providers::flavour_of`), all behind one `AccountService`
over injected `Transport`, `Launcher`, `Clock`, `Random` and `OAuthRedirectReceiver` (no trait named `OAuthFlow` was
needed):

| Flavour | Providers | Redirect | Token call |
|---|---|---|---|
| Loopback + PKCE | Google (Drive, Photos, Gmail, YouTube) | `127.0.0.1:<port>`, `state` checked | form POST |
| Paste code via `https://getsharex.com/callback/` | Dropbox, Box, Gist, Bitly, OneDrive (PKCE) | callback page shows the code | multipart or form per provider |
| PIN | Imgur | none, the user pastes the pin; refreshes | multipart |
| OAuth 1 request-token | Flickr (GET, `oauth_callback` signed), Photobucket (POST) | callback page, verifier pasted | signed |

Tokens expiring within the skew are refreshed before an upload; a refused refresh flags the account `NeedsReauth`.
Client ids and secrets come from `sx_http_codec::registrations`; the shipped values are empty until the owner registers
the apps. Client secrets that ship in the binary are still an open owner question.

## Consequences

R7-04 can implement flavours behind one `OAuthFlow` trait and test with a fake loopback. Live provider runs stay NOT
VERIFIED until the owner supplies registrations (plan OI-C2).
