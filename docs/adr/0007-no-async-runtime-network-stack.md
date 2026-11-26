# 0007 · No async runtime below the platform; blocking I/O pool; network stack choice

- **Status:** Proposed
- **Date:** 2026-11-26
- **Card:** R0-16
- **Deciders:** owner (+ agent copilot-cli)

## Context

Architect SD3 keeps L0–L3 free of an async runtime: jobs run on a CPU (rayon) pool and an I/O pool and are cancelled
by a `CancelToken` (R1-06). The `HttpClient`, `FtpClient`, `SftpClient`, `SmtpClient` traits (R1-11) are blocking.
Spike RS7 (`docs/reseach/spikes-rust/RS7-network.md`, loopback, macOS arm64) compared `ureq` 3 and `reqwest` blocking.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. `ureq` 3 + rustls for HTTP; `suppaftp`, `lettre`, SFTP behind the platform crate | 1.17 MB vs 1.94 MB; no tokio; cancel and progress by a reader; 53 ms vs 365 ms for 256 MB upload | proxy tunnels with `CONNECT` even for http; no HTTP/2 |
| B. `reqwest` blocking | Proxy forwarding and HTTP/2 | Links tokio and hyper anyway; slower and larger |
| C. Everything async on tokio | Uniform | Breaks SD3; cancellation and testing by fakes get harder |

## Decision

Option A. HTTP bodies are streamed from a reader that counts bytes and fails when the job's `CancelToken` is set
(with `ErrorKind::Other`, never `Interrupted`: `std::io::copy` retries it forever); timeouts use the client's global
timeout. TLS is `rustls` (aws-lc-rs) with the OS root store added; native TLS stays an optional fallback feature
(same trust and cancel behaviour measured). SOCKS proxies are used as `socks5h://` (remote DNS). FTP/FTPS is
`suppaftp` and SMTP is `lettre`, both blocking; a cancelled FTP job reconnects (the control channel answers `426`
afterwards) and SMTP relies on its timeout. SFTP is `russh` + `russh-sftp` on a private single-thread `tokio`
runtime allowed only inside the SFTP implementation of `crates/platform/src/native`; it never appears in a
signature. The TOFU pin is `Handler::check_server_key` (measured: first use records the SHA-256 fingerprint, a wrong
pin is refused before authentication). The OAuth loopback receiver is `tiny_http` polled in 50 ms slices.

Evidence: `docs/reseach/spikes-rust/RS7-network.md` (28 probes on macOS arm64). Left to the owner before
**Accepted**: the Windows and Linux runs and a real corporate proxy (listed as NOT VERIFIED in the report).

## Consequences

- R7-01 builds the platform HTTP client on `ureq`; the proxy `CONNECT` behaviour must be tested with a real proxy.
- `docs/dependencies.md` rows for `ureq`, `suppaftp`, `lettre`, `russh` are added by the card that first uses them.
- HTTP/2 is not available (`ureq` is HTTP/1.1); no original destination needs it. Revisit only if a destination needs h2.
- Watch: `ssh2` as an SFTP alternative (not measured) and the Windows root-store behaviour of rustls.
