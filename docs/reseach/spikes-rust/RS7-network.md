# RS7 · Network stack, cancellation and progress

- **Card:** R0-16 · **Date:** 2026-11-26 · **Machine:** Apple M1, macOS 27.2.1, Rust 1.100.0, loopback only
- **Code:** `spikes/rs7-net/` (own workspace root, not built by `cargo xtask ci`)
- **Run:** `cd spikes/rs7-net && cargo test --release -- --nocapture --test-threads=1` (all 28 probes, 6 test files)
- **Decision:** ADR 0007 (Proposed → evidence complete on macOS; Accepted only by the owner)

## Method

A `tiny_http` server on `127.0.0.1` counts the request body bytes while they arrive. Both candidates (`ureq` 3.5 and
`reqwest` 0.13 blocking) send the same bodies through a `Metered` reader that counts progress and fails once a cancel
flag is set. Later probes add: a hyper + tokio-rustls server (ALPN `h2`/`http/1.1`, throw-away certificate from
`rcgen`), an in-process SOCKS5 server (RFC 1928/1929), an in-process SMTP server, `libunftp` (FTP and explicit FTPS),
and a real OpenSSH `sshd` (`/usr/sbin/sshd -f`, unprivileged, ed25519 key) for SFTP.

## Results (12 probes, all pass)

| Probe | ureq 3 | reqwest blocking 0.13 |
|---|---|---|
| Streaming upload 8 MB, progress counter and server count equal the length | pass | pass |
| Cancel mid-body (512 MB body, stop after 2 MB) | `Failed("io: cancelled")` after 2.2 MB in 0.9 ms | `Failed(request or response body error)` after 2.1 MB in 1.9 ms |
| Cancel mid-response (512 MB download, stop after 2 MB) | returns in < 2 s (drop closes the socket) | same |
| Timeout 300 ms against a 1.5 s answer | fails inside 1.2 s | fails inside 1.2 s |
| HTTP proxy by URL | reaches the proxy with `CONNECT host:80` (always tunnels, even plain http) | reaches the proxy with an absolute-form `GET http://host/x` |
| Connection refused | typed failure, no panic | typed failure, no panic |
| 256 MB upload over loopback | 53 ms | 365 ms |
| 256 MB download over loopback | 93 ms | 207 ms |

| Cost (release, `opt-level=z`, LTO, strip, arm64) | ureq (rustls + native-tls compiled in) | reqwest (rustls + native-tls + http2) |
|---|---|---|
| Binary with one GET | 1.34 MB (1.17 MB rustls only) | 2.13 MB (1.94 MB rustls, no http2) |
| Needs an async runtime | no (pure blocking) | yes: `tokio` + `hyper` are linked even for `blocking` |
| Clean build of all spike dependencies incl. FTP/SFTP/SMTP/test servers | about 90 s on 12 cores | |

## HTTPS, HTTP/2 and TLS backend (`tests/tls.rs`, 5 probes pass)

Self-signed certificate from `rcgen` trusted through each client's root-store API; four client flavours.

| Probe | ureq + rustls | ureq + native-tls | reqwest + rustls | reqwest + native-tls (Security.framework) |
|---|---|---|---|---|
| Trusted CA connects | pass | pass | pass | pass |
| Untrusted certificate refused | `UnknownIssuer` | "certificate was not trusted" | refused (generic "error sending request") | refused (generic) |
| Negotiated protocol (server side) | HTTP/1.1 | HTTP/1.1 | **HTTP/2.0** | **HTTP/2.0** |
| 8 MB upload, progress = server count | pass | pass | pass | pass |
| Cancel mid-upload (512 MB, 2 MB) | 2.2 MB sent, server 2.2 MB, 2 ms | same, 4 ms | 2.1 MB, server 2.1 MB, 12-24 ms | same, 9-13 ms |
| Cancel mid-download (256 MB, 2 MB) | 50 ms | 16 ms | 9 ms | 9 ms |
| 64 MB upload / download | 40 ms / 33 ms | 44 ms / 42 ms | 143 ms / 66 ms | 182 ms / 52 ms |

The server's received count equals the client's sent count at the cancel: nothing keeps flowing after the reader
fails, over TLS and over HTTP/2 (stream reset).

## Proxies (`tests/net.rs`, `tests/proxy_oauth_smtp.rs`)

| Probe | ureq | reqwest |
|---|---|---|
| HTTP proxy, plain-http target | `CONNECT host:80` (tunnel) | absolute-form `GET http://host/x` |
| SOCKS5 by IP | pass | pass |
| `socks5://` with a host name | **resolves locally** (fails for an unresolvable name; the proxy sees nothing) | same |
| `socks5h://` with a host name | the name reaches the proxy (`domain:example.invalid:80`), 200 | same |
| SOCKS5 user/password (RFC 1929) | correct credentials pass, wrong ones fail | same |
| Cancel mid-download through SOCKS5 | stops after 2.1 MB in 3 ms | not run |

## FTP, FTPS, SFTP, SMTP, OAuth loopback

Servers: `libunftp` 0.25 (FTP, explicit FTPS), OpenSSH `sshd` (SFTP), in-process SMTP, `tiny_http` (OAuth).

| Protocol | Crate | Measured |
|---|---|---|
| FTP | `suppaftp` 13, blocking | upload 16 MB 60-180 ms with exact progress; download 16 MB 48-106 ms; cancel mid-upload (reader fails) returns in 9-18 ms, the server keeps the partial file; cancel mid-download via `retr_as_stream` + `abort` in 7-12 ms, **but the next command on that control channel answers `426`**: reconnect after every cancel |
| FTPS (explicit TLS) | `suppaftp` + rustls | 4 MB upload over `AUTH TLS` passes; an untrusted certificate fails the upgrade with `UnknownIssuer` (a pinned certificate is a root store of one) |
| SFTP | `russh` 0.65 + `russh-sftp` 4 (async, tokio) against OpenSSH | upload 16 MB 70 ms, download 58 ms; cancel mid-upload (drop file + session + disconnect) 7-8 ms, server kept 1.8-1.9 MB of the 2 MB sent; cancel mid-download 8-10 ms |
| SFTP TOFU | `Handler::check_server_key` | first use records `SHA256:...`; a connection pinned to that fingerprint succeeds; a wrong pin fails with "Unknown server key" **before authentication** |
| SMTP | `lettre` 0.11, blocking | 1 MB attachment (1.4 MB of base64) accepted in 12-24 ms; a server that never greets fails at the 400 ms timeout (`os error 35`); **no cancel hook**: the timeout is the only way to stop a hung send (cancel is checked between messages) |
| OAuth loopback | `tiny_http` 0.12 on `127.0.0.1:0` | code with percent-decoding, wrong `state` and `/favicon.ico` ignored, `error=access_denied` mapped, Cancel honoured in 215 ms for a 200 ms trigger (50 ms poll), deadline works |

## Findings

1. Cancellation is a reader that returns an error: every client (both HTTP clients, FTP, and the chunk loop of SFTP)
   stops within one chunk and closes the connection; the server sees only the bytes sent before the cancel. The
   same `Metered` reader gives progress, so the platform `HttpClient` offers `progress(sent, total)` and `Cancel`
   without an async runtime. **The error must not be `io::ErrorKind::Interrupted`**: `std::io::copy` (inside
   `suppaftp`) retries that kind forever; the first run spun at 100 % CPU until killed. Use `ErrorKind::Other` (or a
   private error type) and map it back to "cancelled" by checking the token.
2. `ureq` is 1.6x smaller, needs no `tokio`, and is 2-4x faster for streamed bodies in this setup.
3. HTTP/2 only comes with `reqwest`. For uploads to a single host, HTTP/1.1 streaming is enough (no destination in
   the original needs h2); h2 is not worth `tokio` + 0.8 MB.
4. TLS: `rustls` and native TLS behave the same for trust and cancel; native TLS adds the OS trust store and proxy/
   enterprise root handling on Windows/macOS but costs a per-OS code path. Decision: rustls with `webpki-roots` plus
   the OS roots through `rustls-native-certs`/`platform-verifier` (to be measured on Windows, NOT VERIFIED), native TLS
   kept as a fallback feature.
5. SOCKS: map `ProxyInfo` SOCKS to `socks5h://` (remote DNS), otherwise a name that only the proxy can resolve fails.
6. `ureq` tunnels plain-http requests through an HTTP proxy with `CONNECT`; a proxy that only forwards absolute-form
   requests rejects them (NOT VERIFIED against a real proxy).
7. SFTP has no blocking pure-Rust client. `russh` works against OpenSSH with a TOFU hook that refuses before auth,
   but needs `tokio`: it stays inside the platform crate on a private runtime (ADR 0007). `ssh2` (libssh2, C build)
   was not measured.
8. After a cancel the FTP control channel is unusable (`426`) and SMTP cannot be interrupted: the platform
   implementations reconnect per job and rely on timeouts for SMTP.

## NOT VERIFIED

| Item | Why | Command / how |
|---|---|---|
| Windows and Linux numbers (incl. Windows root store with rustls) | only macOS arm64 available | `cd spikes/rs7-net && cargo test --release -- --nocapture --test-threads=1` (the SFTP test needs `/usr/sbin/sshd` and `/usr/libexec/sftp-server`: skip it on Windows) |
| HTTP proxy that only forwards absolute-form / real corporate proxy | none available | point `with_ureq::get` at a real proxy |
| `ssh2` as the SFTP alternative | not built | add `ssh2` to the spike and repeat `tests/sftp.rs` |
| SMTP with STARTTLS and AUTH | in-process server is plaintext | run against `mailpit` with TLS |
| FTPS implicit mode and active-mode FTP | not exercised | `suppaftp::connect_secure_implicit` against `libunftp` |
| Full OAuth flow with a browser | the redirect was simulated with an HTTP client | R7-04 |
