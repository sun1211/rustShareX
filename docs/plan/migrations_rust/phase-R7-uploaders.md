# Phase R7 · Uploaders and sharing

**Goal:** network clients, the uploader framework, the custom uploader engine, OAuth, every live destination of
`$TS` (78 destinations, dead ones keep keys only, D9), the upload step of the pipeline, the upload/destination/history
windows, watch folders and the remote storage browser.

**Gate:** recorded-exchange tests for every live destination (request shape, response mapping, error mapping) pass;
E2E upload flows against the mock HTTP, FTP and SFTP servers pass on three OSes; history import of every fixture;
every upload/history/destination screen passes its control checklist; every FS-13 (watch folders) scenario has its
unit/feature test (R7-15); trace enforce for owned ids.

**Parallelism:** R7-02, R7-03 and the destination batches R7-06..R7-11 are pure library work and may start as soon as
R2-08 is done, long before R5.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R7-01, R7-02, R7-03 · 2 → R7-04, R7-06..R7-11, R7-14 · 3 → R7-05, R7-12 · 4 → R7-13, R7-15 ·
5 → R7-16, R7-17.

---

### R7-01 · Native network clients: HTTP, FTP/FTPS, SFTP, SMTP, OAuth loopback, trust store
- **Lane:** PLAT · **Size:** L · **Fit:** local-any
- **Depends on:** R0-16 (ADR 0007), R1-11 · **Unblocks:** R7-04, R7-05, R7-15, R8-01, R9-02, R9-11 · **Parallel-safe with:** R7-02
- **Ports:** P5-03 · **Also uses:** P5-11
- **Port from:** `$TS packages/node/src/{node-http-client,ftp-client,sftp-client,smtp-client,loopback-oauth-receiver,remote-storage,ping}.ts`, `apps/desktop/src/main/{external-url,e2e-http}.ts`
- **Creates / modifies:** `crates/platform/src/native/common/net/**`, `docs/adr/0017-*.md`
- **Covers:** —
- **Steps:** 1. `HttpClient` with streaming bodies, upload progress cells, cancel, timeouts, proxy settings (`ProxyInfo`), TLS per ADR 0007; 2. FTP/FTPS, SFTP, SMTP clients with TOFU pinning (X9, ADR 0017); 3. OAuth loopback receiver; 4. e2e base-URL rewrite hook (`SHAREX_E2E_UPLOAD_SERVER`) in the e2e build only.
- **Acceptance:** [ ] Contract suites against the local test servers of `crates/test-support/src/servers` (architect A.9) on 3 OSes
- **Verify:** `cargo test -p sx-platform --features native-tests -- --ignored net`
- **Out of scope:** destinations

### R7-02 · `libs/uploaders` framework: registry, types, filters, validation, errors
- **Lane:** UP · **Size:** M · **Fit:** any
- **Depends on:** R2-08, R2-04 · **Unblocks:** R7-05..R7-11 · **Parallel-safe with:** R7-01, R7-03
- **Ports:** P5-01
- **Port from:** `$TS packages/core/src/features/uploaders/{registry,types,request,filters,validate,errors,progress,file-types}.ts`, `features/uploaders/destinations/define.ts`, tests `uploaders/`; `docs/reseach/destinations-audit.md`
- **Creates / modifies:** `libs/uploaders/src/{registry,types,filters,validate,errors,file_types}.rs`
- **Covers:** F-UP-*, F-DST-* (framework rows) unit side
- **Steps:** 1. Destination trait (request plan as data: one or more `HttpRequest`s / FTP/SFTP/SMTP operations, response mapper); 2. registry data (id = original enum name, kind, settings schema, secret fields, `needs`, status live/dead); 3. uploader filters, config validation messages, error mapping (HTTP status → kind, redacted excerpt).
- **Acceptance:** [ ] `$TS` framework tests ported; 78 registry rows with their live/dead status
- **Verify:** `cargo test -p sx-uploaders -- framework`
- **Out of scope:** destination bodies

### R7-03 · `libs/sxcu`: custom uploader engine
- **Lane:** UP · **Size:** L · **Fit:** any
- **Depends on:** R2-08, R2-01 · **Unblocks:** R7-05, R7-12, R9-10 · **Parallel-safe with:** R7-02
- **Ports:** P5-05
- **Port from:** `$TS packages/core/src/features/custom-uploader/` + tests `custom-uploader/` (9 files), `packages/node/src/node-regex-runner.ts`; `docs/flow/09-custom-uploader.md`; `$ORIG CustomUploader/*`
- **Creates / modifies:** `libs/sxcu/**`, `docs/adr/0016-*.md`
- **Covers:** F-CU-*, FS-09-* unit side; explicit ids: F-DST-007, F-DST-019, F-DST-051, F-DST-065, F-DST-078
- **Steps:** 1. `.sxcu` model + migrations; 2. request builder; 3. syntax parser with the 14 functions (`{json:…}`, `{xml:…}`, `{regex:…}`, `{input}`, `{filename}`, `{random:…}`, `{select:…}`, `{inputbox:…}`, `{outputbox:…}`, …); 4. response parsing: JSONPath (Newtonsoft `SelectToken` dialect), XPath 1.0 (`sxd-xpath`), .NET-compatible regex (`fancy-regex`) per ADR 0016; 5. public corpus slice must parse.
- **Acceptance:** [ ] `$TS` cases ported; public corpus parses without panics (fuzz target `sxcu`)
- **Verify:** `cargo test -p sx-sxcu`
- **Out of scope:** settings window

### R7-04 · `upload` feature A: uploader config, accounts, OAuth flavours
- **Lane:** UP · **Size:** L · **Fit:** any + human (app registrations)
- **Depends on:** R7-01, R7-02, R4-01 · **Unblocks:** R7-05, R7-12 · **Parallel-safe with:** R7-06..R7-11
- **Ports:** P5-04, P5-04b · **Also uses:** P5-15
- **Port from:** `$TS packages/core/src/services/{uploader-config-service,account-service,custom-uploader-service}.ts`, `apps/desktop/src/main/adapters/uploader-prompts.ts`, tests; `docs/flow/10-destinations-and-oauth.md`; ADR 0015 (X12)
- **Creates / modifies:** `features/domain/upload/src/{config,accounts,oauth}.rs`, `docs/adr/0015-*.md`
- **Covers:** F-UP-*, F-DST-* (accounts), FS-10-* unit side
- **Steps:** 1. Accounts and secrets in `SecureStore` (fetched by jobs only); 2. OAuth: loopback + PKCE, paste-code, PIN, OAuth 1; refresh before upload; `AuthError` → reconnect toast action; 3. app registrations per provider recorded in ADR 0015 (human).
- **Acceptance:** [ ] `$TS` tests ported; FS-10 tagged
- **Verify:** `cargo test -p sx-feature-upload -- config oauth`
- **Out of scope:** windows

### R7-05 · `tasks` D: upload step and after-upload tasks
- **Lane:** FEAT · **Size:** L · **Fit:** any
- **Depends on:** R4-06, R4-08, R7-02, R7-03, R7-04 · **Unblocks:** R7-16 · **Parallel-safe with:** R7-12..R7-15
- **Ports:** P5-02
- **Port from:** `$TS packages/core/src/services/{upload-service,upload-tasks-service,upload-windows-service}.ts`, `apps/desktop/src/main/test-uploads.ts`, tests; `docs/flow/08-upload.md`
- **Creates / modifies:** `features/domain/tasks/src/steps/upload/**`
- **Covers:** F-UP-*, FS-08-* unit side; explicit ids: F-DST-008, F-DST-020
- **Steps:** 1. Destination resolution per data type + overrides (FTP index, custom uploader index), policies (disabled, large file, multi-upload), before-upload window, filters; 2. upload job with progress cell, retries (`MaxUploadFailRetry`), stop; 3. after-upload: URL regex, force HTTPS, shorten (flag / job / length), share, copy (format), open, QR; 4. uploads never delete the only copy.
- **Acceptance:** [ ] `$TS` upload-service tests ported; FS-08 tagged
- **Verify:** `cargo test -p sx-feature-tasks -- upload`
- **Out of scope:** —

### R7-06 · Destinations: image uploaders
- **Lane:** UP · **Size:** L · **Fit:** any · **Depends on:** R7-02 · **Parallel-safe with:** R7-07..R7-11
- **Ports:** P5-06 · **Port from:** `$TS …/uploaders/destinations/{imgur,image-hosts,immich,api-keys,oauth1-hosts}.ts` + tests + `fixtures/http/<destination>/`
- **Creates / modifies:** `libs/uploaders/src/destinations/<destination>.rs` (one per destination)
- **Covers:** F-DST-* (image rows) unit side; explicit ids: F-DST-001, F-DST-002, F-DST-003, F-DST-004, F-DST-005, F-DST-006
- **Steps:** 1. Port each destination with its recorded exchanges (request shape, response mapping, errors).
- **Acceptance:** [ ] Every live image destination has passing exchange tests
- **Verify:** `cargo test -p sx-uploaders -- image`
- **Out of scope:** —

### R7-07 · Destinations: text uploaders
- **Lane:** UP · **Size:** M · **Fit:** any · **Depends on:** R7-02 · **Parallel-safe with:** other batches
- **Ports:** P5-07 · **Port from:** `$TS …/destinations/{text-hosts,gist,pastebin-syntax,private-bin}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*` · **Covers:** F-DST-* (text rows); explicit ids: F-DST-009, F-DST-010, F-DST-011, F-DST-012, F-DST-013, F-DST-014, F-DST-015, F-DST-016, F-DST-017, F-DST-018
- **Steps / Acceptance / Verify:** as R7-06 (`-- text`)

### R7-08 · Destinations: cloud A (Dropbox, OneDrive, Google Drive, Box)
- **Lane:** UP · **Size:** M · **Fit:** any · **Depends on:** R7-02 · **Parallel-safe with:** other batches
- **Ports:** P5-08 · **Port from:** `$TS …/destinations/{dropbox,onedrive,google-drive,box}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*` · **Covers:** F-DST-* (cloud A rows); explicit ids: F-DST-021, F-DST-023, F-DST-024, F-DST-026
- **Steps / Acceptance / Verify:** as R7-06 (`-- cloud_a`), incl. chunked/resumable uploads

### R7-09 · Destinations: cloud B (S3 and compatible, GCS, Azure, Backblaze B2)
- **Lane:** UP · **Size:** M · **Fit:** any · **Depends on:** R7-02 · **Parallel-safe with:** other batches
- **Ports:** P5-09 · **Port from:** `$TS …/destinations/{amazon-s3,google-cloud-storage,azure-storage,backblaze-b2}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*` · **Covers:** F-DST-* (cloud B rows); explicit ids: F-DST-028, F-DST-029, F-DST-030, F-DST-031
- **Steps / Acceptance / Verify:** as R7-06 (`-- cloud_b`), SigV4 vectors

### R7-10 · Destinations: self-hosted, simple and account-based file hosts
- **Lane:** UP · **Size:** L · **Fit:** any · **Depends on:** R7-02 · **Parallel-safe with:** other batches
- **Ports:** P5-10a, P5-10b · **Port from:** `$TS …/destinations/{file-hosts,account-hosts,owncloud,seafile,plik,streamable,mega,base58,xml}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*` · **Covers:** F-DST-* (file-host rows); explicit ids: F-DST-025, F-DST-027, F-DST-032, F-DST-033, F-DST-034, F-DST-035, F-DST-036, F-DST-037, F-DST-038, F-DST-039, F-DST-040, F-DST-041, F-DST-042, F-DST-043, F-DST-044, F-DST-045, F-DST-046, F-DST-047
- **Steps / Acceptance / Verify:** as R7-06 (`-- file_hosts`)

### R7-11 · Destinations: FTP, email, shared folder, YouTube; URL shorteners; sharing services
- **Lane:** UP · **Size:** L · **Fit:** any · **Depends on:** R7-02 · **Parallel-safe with:** other batches
- **Ports:** P5-11, P5-12, P5-13, P5-14
- **Port from:** `$TS …/destinations/{ftp,email,shared-folder,youtube,shorteners,sharing}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*` · **Covers:** F-DST-*, F-UP-17, F-UP-18 unit side; explicit ids: F-DST-022, F-DST-048, F-DST-049, F-DST-050, F-DST-052, F-DST-053, F-DST-054, F-DST-055, F-DST-056, F-DST-057, F-DST-058, F-DST-059, F-DST-060, F-DST-061, F-DST-062, F-DST-063, F-DST-064, F-DST-066, F-DST-067, F-DST-068, F-DST-069, F-DST-070, F-DST-071, F-DST-072, F-DST-073, F-DST-074, F-DST-075, F-DST-076, F-DST-077
- **Steps / Acceptance / Verify:** as R7-06 (`-- ftp email youtube shorteners sharing`)

### R7-12 · Destination settings window and custom uploader settings window
- **Lane:** UI · **Size:** L · **Fit:** local-any · **Depends on:** R7-04, R7-03, R5-13 · **Parallel-safe with:** R7-13
- **Ports:** P5-15, P5-16
- **Port from:** `$TS ui-dom/src/settings/{destinations,custom-uploaders}/*`; screens S-DEST-*, S-CU-01, S-CU-01a
- **Creates / modifies:** `features/domain/upload/src/ui/{destinations,custom_uploaders}/**`
- **Covers:** S-DEST-*, S-CU-01, S-CU-01a; explicit ids: S-DEST-02
- **Steps:** 1. Pages generated from registry schemas, custom pages where the original has them (OAuth, email, YouTube, response, select, remote storage entry); 2. custom uploader editor with test button, import/export `.sxcu` (shows host and URL before enabling, §11.4).
- **Acceptance:** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-upload --features ui`
- **Out of scope:** —

### R7-13 · Upload windows and entry points
- **Lane:** UI · **Size:** L · **Fit:** local-any · **Depends on:** R7-05, R5-12 · **Parallel-safe with:** R7-12
- **Ports:** P5-17
- **Port from:** `$TS ui-dom/src/upload/*`, `apps/desktop/src/main/{upload-windows,drop-window,open-file,cloud-folder,file-head}.ts`; screens S-UPL-*, S-PIPE-02, S-PIPE-03, S-PIPE-05, S-PIPE-06, S-SHELL-11
- **Creates / modifies:** `features/domain/upload/src/ui/windows/**`
- **Covers:** S-UPL-*, S-PIPE-02/03/05/06, S-SHELL-11; explicit ids: S-DEST-03, S-DEST-04, S-NEW-10
- **Steps:** 1. Clipboard upload (content detection), upload URL/text, drag-and-drop window, shorten URL, before/after upload windows, response window, server trust prompt (TOFU).
- **Acceptance:** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-upload --features ui -- windows`
- **Out of scope:** —

### R7-14 · History window and image history window
- **Lane:** UI · **Size:** M · **Fit:** local-any · **Depends on:** R4-09, R5-06 · **Parallel-safe with:** R7-12, R7-13
- **Ports:** P5-18
- **Port from:** `$TS ui-dom/src/history/*`; screens S-HIST-01, S-HIST-02
- **Creates / modifies:** `features/domain/history/src/ui/**`
- **Covers:** S-HIST-01, S-HIST-02, F-HIST-*
- **Steps:** 1. Virtualized list and tile grid, filters, search, actions (open, copy, delete, favourite, tag, upload again), image previews by key with bounded cache.
- **Acceptance:** [ ] In-process tests; 100k-row fixture scrolls without stalls
- **Verify:** `cargo test -p sx-feature-history --features ui`
- **Out of scope:** —

### R7-15 · Watch folders and remote storage browser
- **Lane:** FEAT · **Size:** M · **Fit:** local-any · **Depends on:** R7-01, R7-05, R5-14 · **Parallel-safe with:** R7-14
- **Ports:** P5-19, P5-20
- **Port from:** `$TS packages/core/src/services/{watch-folder-service,remote-storage-service}.ts`, `features/{watch-folders,remote-storage}/`, `ui-dom/src/tools/remote-storage/*`; `docs/flow/13-watch-folders.md`
- **Creates / modifies:** `features/domain/{watch-folders,remote-storage}/**`
- **Covers:** F-WF-*, FS-13-*, S-DEST-* (remote storage browser); explicit ids: F-T-31
- **Steps:** 1. Watchers per workflow (origin `Watch`), file-ready detection, move to screenshots folder, upload; settings UI rows; 2. browse/list/delete/download on S3, FTP, SFTP.
- **Acceptance:** [ ] `$TS` tests ported; FS-13 tagged
- **Verify:** `cargo test -p sx-feature-watch-folders -p sx-feature-remote-storage`
- **Out of scope:** —

### R7-16 · E2E: uploads, destinations, OAuth, custom uploaders
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R7-05, R7-12, R7-13, R5-07 · **Unblocks:** R7 gate · **Parallel-safe with:** R7-17
- **Ports:** P5-21
- **Port from:** `$TS apps/desktop/e2e/{uploads,upload-entries,upload-entry-windows,upload-after-flags,destinations,destination-*,custom-uploader,cov-c-custom-uploader,cov-c-destination-editors,cov-c-service-cards,cov-d-response,cov-b-remote-storage,visual-destinations}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/upload/*.rs`
- **Covers:** FS-08-*, FS-09-*, FS-10-*, S-UPL-*, S-PIPE-02/03/05/06, S-DEST-*, S-CU-* (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter upload`); re-enable the `pending(R7-16)` cases of R5-19
- **Out of scope:** real destinations (manual list)

### R7-17 · E2E: history, image history, watch folders
- **Lane:** QA · **Size:** M · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R7-14, R7-15, R5-07 · **Parallel-safe with:** R7-16
- **Ports:** P5-23
- **Port from:** `$TS apps/desktop/e2e/{history-*,cov-d-history,watch-folders,watch-folders-settings,watch-folders-timing,visual-history}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/history/*.rs`
- **Covers:** FS-13-*, FS-17-*, S-HIST-* (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter history`)
- **Out of scope:** —
