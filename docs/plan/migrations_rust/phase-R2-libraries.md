# Phase R2 · Pure libraries (non-imaging)

**Goal:** every piece of non-imaging logic of `$TS @sharex/core` (domain, formats and pure features) as Rust
libraries, with the `$TS` test cases translated one for one and checked against fixtures and the oracle corpus.

**Gate:** every Contract fixture round-trips (read → write → read equal, unknown keys kept, byte-equal where the
original output is stable); every `$TS` test case of the modules below is ported and green (counts in the handoffs);
`cargo xtask trace` unit side green for the ids these cards own.

**Rule for every card in this phase:** translate the `$TS` test files first (same behaviour sentences as fn names,
same tags as `/// Covers:`), then port the code. Expected values come from the `$TS` tests, `fixtures/oracle/` or
`$ORIG`; never from running the new Rust code.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R2-01, R2-05, R2-07, R2-08, R2-11, R2-12, R2-13 · 2 → R2-02, R2-06, R2-09, R2-10, R2-15 · 3 → R2-03,
R2-04, R2-16, R2-17, R2-18 · 4 → R2-14.

---

### R2-01 · `libs/sharex-json`: Newtonsoft-compatible JSON conventions
- **Lane:** LIB · **Size:** M · **Fit:** any
- **Depends on:** R0-08, R1-12 · **Unblocks:** R2-02..R2-04, R2-09, R3-04 · **Parallel-safe with:** R2-05, R2-07
- **Ports:** P1-07
- **Port from:** `$TS packages/core/src/formats/sharex-json/` + `$TS packages/core/test/sharex-json/`; `$ORIG HelpersLib/Settings/*`
- **Creates / modifies:** `libs/sharex-json/**`
- **Covers:** F-SET-* (codec rows) unit side
- **Steps:**
  1. `KnownOrRaw<T>` (enum or raw string kept), `Extra` (flattened unknown keys, order preserved), `$type` polymorphic
     objects (effects) with unknown types kept raw, `null` handling rules, DPAPI-marked string fields (opaque, decrypt
     delegated), opaque System.Drawing values (Color/Point/Size/Rect/Font) round-tripped untouched as in `$TS`.
  2. Writer: Newtonsoft formatting (indentation, key order of the original type, enum strings).
  3. Limits: max depth, max string length, max file size (named constants + tests).
- **Acceptance:** [ ] All `$TS` cases pass; proptest: random JSON with unknown keys survives read → write; malformed inputs return errors (fuzz target `sharex_json`)
- **Verify:** `cargo test -p sx-sharex-json`
- **Out of scope:** schemas (R2-02)

### R2-02 · `libs/config` A: ApplicationConfig schema, defaults, migrations
- **Lane:** LIB · **Size:** L · **Fit:** any
- **Depends on:** R2-01, R1-01 · **Unblocks:** R2-03, R4-01 · **Parallel-safe with:** R2-06, R2-09
- **Ports:** P1-15
- **Port from:** `$TS packages/core/src/features/settings/`, `$TS packages/core/src/domain/models/` (settings types), `$TS tools/gen_schemas.py`, `$TS packages/core/test/settings/`; `docs/review/sharex-settings-reference.md`; `$ORIG ApplicationConfig.cs`
- **Creates / modifies:** `libs/config/src/application/**`, `xtask/src/gen_config.rs` (generator from the settings reference: field, original name, type, default, secret, kind, platform requirement)
- **Covers:** F-SET-*, settings keys of ApplicationConfig — unit side
- **Steps:**
  1. Port `gen_schemas.py` to `xtask gen-config`; generated structs carry `// @generated` and are never hand-edited.
  2. Defaults after constructors (the reference's "effective default"), validation, `RebuildVersion`/`ApplicationVersion` (D17), upgrade migrations from the original (`ApplicationConfig.Upgrade*` logic as ported by `$TS`).
  3. Secret-field markers, path/device/font kinds for cross-OS import, `requires`/`inert_on` platform flags.
  4. Generated round-trip and default tests for every key (testing.md §6 "every setting key").
- **Acceptance:** [ ] Every ApplicationConfig fixture (original + `$TS`) round-trips; every key has a default test; `xtask gen-config --check` clean
- **Verify:** `cargo test -p sx-config -- application`
- **Out of scope:** TaskSettings (R2-03)

### R2-03 · `libs/config` B: TaskSettings, effective settings, workflows, quick tasks
- **Lane:** LIB · **Size:** L · **Fit:** any
- **Depends on:** R2-02 · **Unblocks:** R2-14, R4-04, R4-05 · **Parallel-safe with:** R2-04
- **Ports:** P1-16, P1-17
- **Port from:** `$TS packages/core/src/features/workflows/`, `features/settings` (task settings), `$TS packages/core/test/workflows/`; `$ORIG TaskSettings.GetSafeTaskSettings`, `HotkeysConfig`, `HotkeySettings`, `QuickTaskInfo`
- **Creates / modifies:** `libs/config/src/{task,workflows}/**`
- **Covers:** F-HK-01, F-HK-02, F-SET-* (task sections), FS-03-* unit side
- **Steps:**
  1. TaskSettings sections with `UseDefault*` flags; `effective_task_settings(default, workflow)` exactly as the
     original (`GetSafeTaskSettings`), including the sections `$TS` documents as quirks.
  2. HotkeysConfig model (workflow list, ids, descriptions, "workflows only show edited"); quick-task presets.
- **Acceptance:** [ ] All `$TS` cases pass; every workflows fixture round-trips; FS-03 unit scenarios tagged
- **Verify:** `cargo test -p sx-config -- task workflows`
- **Out of scope:** hotkey registration (R4-04)

### R2-04 · `libs/config` C: UploadersConfig with secret split; personal folder and backup rules
- **Lane:** LIB · **Size:** M · **Fit:** any
- **Depends on:** R2-02 · **Unblocks:** R4-01, R4-02, R7-02 · **Parallel-safe with:** R2-03
- **Ports:** P1-19, P1-22
- **Port from:** `$TS packages/core/src/features/uploaders/config/`, `$TS packages/core/src/features/settings/` (personal folder, backups), tests; `$ORIG UploadersConfig.cs`, `PersonalPathManager`, `SettingManager`
- **Creates / modifies:** `libs/config/src/{uploaders,paths,backup}/**`
- **Covers:** F-SET-*, F-APP-05..07 (folder precedence), FS-02-* unit side
- **Steps:**
  1. UploadersConfig schema; `split_secrets(config) -> (config_with_refs, secrets)` and `join_secrets` (keys
     `uploaders.<path>` as `$TS` uses them, so `$TS` `Secrets.json` keys map 1:1).
  2. Machine-specific file name rule; personal-folder precedence (default < `PersonalPath.cfg` < policy < Portable
     file < `-portable`; `-sandbox`); per-save and weekly backup naming and retention; cleanup rules.
- **Acceptance:** [ ] Fixtures round-trip with secrets split and joined back losslessly; folder precedence cases of `$TS` E2E `app-lifecycle` #1 covered as unit cases
- **Verify:** `cargo test -p sx-config -- uploaders paths backup`
- **Out of scope:** I/O

### R2-05 · `libs/name-pattern` and file-name rules
- **Lane:** LIB · **Size:** M · **Fit:** any
- **Depends on:** R1-02 · **Unblocks:** R4-07 · **Parallel-safe with:** R2-01, R2-07
- **Ports:** P1-08, P1-06
- **Port from:** `$TS packages/core/src/formats/name-pattern/`, `features/naming/`, `domain/rules/`, tests; `$ORIG NameParser`, `CodeMenuEntry*`, `FileHelpers.GetValidFileName`
- **Creates / modifies:** `libs/name-pattern/**`
- **Covers:** F-PIPE-* (naming), F-TASK-* (file names) unit side
- **Steps:**
  1. Tokenizer and evaluator for every token (`%y %mo … %pn {n}`, `%rn %ra %guid`, counters, window info) with clock,
     random and counters passed in.
  2. File-name sanitizing incl. deviation X14 (Windows reserved names, trailing dots/spaces); URL validation; even-size
     and region-minimum rules (moved here from `$TS domain/rules`, or re-exported where they belong).
  3. Differential test over `fixtures/oracle/name-pattern/*.json`.
- **Acceptance:** [ ] All `$TS` cases pass; oracle corpus 100 % equal
- **Verify:** `cargo test -p sx-name-pattern`
- **Out of scope:** —

### R2-06 · `libs/tokens` and `libs/color`
- **Lane:** LIB · **Size:** M · **Fit:** any
- **Depends on:** R2-01 · **Unblocks:** R4-08, R4-11, R9-03 · **Parallel-safe with:** R2-02
- **Ports:** P1-09 · **Also uses:** P2-29
- **Port from:** `$TS packages/core/src/formats/tokens/`, `features/color/`, tests; `$ORIG UploadInfoParser`, `CodeMenuEntryActions`, `CodeMenuEntryPixelInfo`, `HelpersLib/Colors`
- **Creates / modifies:** `libs/tokens/**`, `libs/color/**`
- **Covers:** F-UP-* (upload-info tokens), F-T-* (colour formats) unit side
- **Steps:**
  1. Upload-info formatter (`$result $url $shorturl …`), action tokens (`%input`/`%output` → whole argv elements),
     colour/pixel tokens.
  2. Colour models (RGB/HSB/CMYK/hex/decimal), recent colours list rules.
- **Acceptance:** [ ] All `$TS` cases pass
- **Verify:** `cargo test -p sx-tokens -p sx-color`
- **Out of scope:** gradients/matrices (R3-01)

### R2-07 · `libs/zip-safe`: `.sxb` and `.sxie` containers
- **Lane:** LIB · **Size:** S · **Fit:** any
- **Depends on:** R0-08 · **Unblocks:** R3-04, R4-01 · **Parallel-safe with:** R2-01, R2-05
- **Ports:** P1-10
- **Port from:** `$TS packages/core/src/formats/zip/`, `formats/sxie/`, tests; `$ORIG SettingManager.Export/Import`, `ImageEffectPackager`
- **Creates / modifies:** `libs/zip-safe/**`
- **Covers:** FS-02-* (backup), F-FX-* (package) unit side
- **Steps:**
  1. Read/write with the `zip` crate; path-traversal guard, entry count/size limits (zip bomb), symlink refusal.
  2. Entry layouts of `.sxb` and `.sxie` as the original writes them.
- **Acceptance:** [ ] Fixtures read and re-written equal; hostile archives rejected (fuzz target `zip_safe`)
- **Verify:** `cargo test -p sx-zip-safe`
- **Out of scope:** secrets in `.sxb` (R4-01, X3)

### R2-08 · `libs/http-codec`: multipart, query, SigV4, OAuth 1.0a, OAuth 2 + PKCE flows
- **Lane:** UP · **Size:** M · **Fit:** any
- **Depends on:** R1-12 · **Unblocks:** R7-02, R7-03, R7-04 · **Parallel-safe with:** R2-01, R2-05
- **Ports:** P1-11
- **Port from:** `$TS packages/core/src/formats/{http,crypto,encoding}/`, `features/oauth/`, tests `http/`, `oauth/`; `$ORIG RequestHelpers`, `OAuthManager`, `AmazonS3`, `OAuth2ProofKey`
- **Creates / modifies:** `libs/http-codec/**`
- **Covers:** F-UP-*, F-CU-* (request encoding) unit side
- **Steps:**
  1. `HttpRequest`/`HttpResponse` data types (shared with `libs/uploaders`), multipart encoder (streaming parts with
     known lengths), form/query encoding, header rules.
  2. AWS SigV4 (test vectors from AWS + `$TS`), OAuth 1.0a signing, PKCE, OAuth 2 flows as state machines (authorize
     URL → code → token → refresh), hashing/HMAC/base64/base58 helpers (RustCrypto crates).
- **Acceptance:** [ ] All `$TS` cases and AWS test vectors pass
- **Verify:** `cargo test -p sx-http-codec`
- **Out of scope:** transport (R7-01)

### R2-09 · `libs/history-format`: legacy history readers, row mapping, filters
- **Lane:** LIB · **Size:** S · **Fit:** any
- **Depends on:** R2-01 · **Unblocks:** R4-09 · **Parallel-safe with:** R2-02
- **Ports:** P1-12
- **Port from:** `$TS packages/core/src/formats/history/`, `features/history/`, tests `history/`; `$ORIG HistoryLib/Managers/*`, `HistoryLib/Models/*`
- **Creates / modifies:** `libs/history-format/**`
- **Covers:** F-HIST-*, FS-17-* unit side
- **Steps:**
  1. `History.json` / `History.xml` readers (`quick-xml`, replacing the `$TS` regex reader), SQLite row ↔
     `HistoryItem` mapping of the original schema, filter/search/tag model, image-history view model.
- **Acceptance:** [ ] All `$TS` cases pass; every history fixture parses; malformed files error (fuzz target `history_xml`)
- **Verify:** `cargo test -p sx-history-format`
- **Out of scope:** DB access (platform `HistoryDb`, R5-01/R4-09)

### R2-10 · `libs/ffmpeg` A: `ArgumentBuilder` and every argv
- **Lane:** LIB · **Size:** L · **Fit:** any
- **Depends on:** R1-01 · **Unblocks:** R8-01, R8-03, R8-07, R8-08 · **Parallel-safe with:** R2-11
- **Ports:** P1-13
- **Port from:** `$TS packages/core/src/formats/ffmpeg/`, `features/recording/` (argv parts), tests `ffmpeg/`, `recording/`; `$ORIG ScreenRecordingOptions`, `FFmpegOptions`, `FFmpegCLIManager`; `docs/reseach/spikes/S3-ffmpeg.md`
- **Creates / modifies:** `libs/ffmpeg/src/{builder,recording,gif,custom,codecs}.rs`, `docs/adr/0009-*.md`
- **Covers:** F-REC-*, FS-11-* (argv) unit side
- **Steps:**
  1. `ArgumentBuilder` (conditional items, one-of groups, never strings joined).
  2. Recording argv per OS as data tables (gdigrab/ddagrab, avfoundation, x11grab, pipewire/portal), codecs, presets,
     even-size rule, audio/mic/camera inputs, GIF two-pass palettegen/paletteuse, segment + concat pause (X7).
  3. Custom FFmpeg command tokenization (documented quoting rule); option-looking values rejected.
  4. `insta` snapshots compared with `fixtures/oracle/ffmpeg-argv/`.
- **Acceptance:** [ ] All `$TS` cases pass; oracle argv 100 % equal
- **Verify:** `cargo test -p sx-ffmpeg -- builder recording gif custom`
- **Out of scope:** running FFmpeg

### R2-11 · `libs/ffmpeg` B: progress, device-list and version parsers
- **Lane:** LIB · **Size:** S · **Fit:** any
- **Depends on:** R0-08 · **Unblocks:** R8-01, R8-02 · **Parallel-safe with:** R2-10
- **Ports:** P1-14
- **Port from:** `$TS packages/core/src/formats/ffmpeg/` (parsers), `fixtures/ffmpeg/`; `$ORIG DirectShowDevices`
- **Creates / modifies:** `libs/ffmpeg/src/parse/**`
- **Covers:** F-REC-* unit side
- **Steps:** 1. `-progress pipe:1` parser, stderr progress fallback, device lists per OS, version string; regexes commented (§7.1).
- **Acceptance:** [ ] All fixtures per OS parse; fuzz target `ffmpeg_progress`
- **Verify:** `cargo test -p sx-ffmpeg -- parse`
- **Out of scope:** —

### R2-12 · `libs/metadata`: readers and stripper
- **Lane:** LIB · **Size:** L · **Fit:** any
- **Depends on:** R0-08 · **Unblocks:** R9-04, R4-07 (strip on save) · **Parallel-safe with:** wave 1
- **Ports:** P2-22
- **Port from:** `$TS packages/core/src/formats/metadata/` (3.5k lines), tests `metadata/`; `$ORIG ShareX.Tools/Tools/Metadata/*`; `docs/plan/handoffs/P2-22.md` on `main` (original quirks)
- **Creates / modifies:** `libs/metadata/**`
- **Covers:** F-T-* (metadata) unit side
- **Steps:**
  1. JPEG/EXIF, PNG, TIFF, RIFF, ISO-BMFF, Matroska, ASF readers with checked arithmetic and size limits; strip
     planners and writers.
  2. Differential test against `fixtures/oracle/metadata/`.
- **Acceptance:** [ ] All `$TS` cases pass; oracle equal; one fuzz target per container format
- **Verify:** `cargo test -p sx-metadata` · `cargo fuzz run metadata_jpeg -- -runs=100000`
- **Out of scope:** UI

### R2-13 · `libs/cli-args` and `libs/native-message`
- **Lane:** LIB · **Size:** S · **Fit:** any
- **Depends on:** R1-01 · **Unblocks:** R4-05, R9-09, R9-10 · **Parallel-safe with:** wave 1
- **Ports:** P1-21
- **Port from:** `$TS packages/core/src/features/{cli,native-messaging}/`, tests `cli/`; `$ORIG ShareXCLIManager`, `CLIManager`, `NativeMessageInput`
- **Creates / modifies:** `libs/cli-args/**`, `libs/native-message/**`
- **Covers:** F-INT-*, FS-18-* unit side
- **Steps:** 1. Original flag grammar → `AppIntent` (jobs, `-workflow`, `-silent`, `-portable`, `-sandbox`, `-multi`, files, custom upload); native message framing (length-prefixed JSON) and schema → intent; limits.
- **Acceptance:** [ ] All `$TS` cases pass; FS-18 unit scenarios tagged
- **Verify:** `cargo test -p sx-cli-args -p sx-native-message`
- **Out of scope:** —

### R2-14 · `libs/pipeline-plan`: pure task pipeline planning
- **Lane:** LIB · **Size:** L · **Fit:** any
- **Depends on:** R2-03, R2-06 · **Unblocks:** R4-06..R4-08, R7-05 · **Parallel-safe with:** —
- **Ports:** P1-20
- **Port from:** `$TS packages/core/src/features/{pipeline,task-actions,jobs}/`, tests `pipeline/`; `docs/flow/06-image-task-pipeline.md`, `07`, `08`, `16`; `$ORIG WorkerTask`
- **Creates / modifies:** `libs/pipeline-plan/**`
- **Covers:** F-PIPE-*, F-TASK-*, FS-06-*, FS-07-*, FS-08-* (planning), FS-16-* unit side
- **Steps:**
  1. `plan_after_capture`, `plan_file_jobs`, `plan_after_upload`, early-URL rules, delete-file rule (X1),
     persist-before-risk rule (X2) as data plans with step lists.
  2. Task actions model (context actions per task state), retry/stop eligibility, toast click actions mapping.
  3. Differential test against `fixtures/oracle/pipeline-plans/`.
- **Acceptance:** [ ] All `$TS` cases pass; oracle equal; every `AfterCaptureTasks` (22) and `AfterUploadTasks` (6) flag has a test
- **Verify:** `cargo test -p sx-pipeline-plan`
- **Out of scope:** execution (R4)

### R2-15 · `libs/hotkeys-model`: key model, per-OS defaults, conflicts
- **Lane:** LIB · **Size:** S · **Fit:** any
- **Depends on:** R1-01 · **Unblocks:** R4-04 · **Parallel-safe with:** wave 2
- **Ports:** P1-18
- **Port from:** `$TS packages/core/src/features/hotkeys/`, tests `hotkeys/`; `$ORIG HotkeyManager.GetDefaultHotkeyList`, `InputKey`; X6 (macOS defaults Ctrl+Option+1..5)
- **Creates / modifies:** `libs/hotkeys-model/**`
- **Covers:** F-HK-*, FS-03-* unit side
- **Steps:** 1. Key model (`Mod` = Cmd/Ctrl), original key-code mapping, accelerator ↔ `global-hotkey` code conversion, per-OS defaults as data, conflict detection, tool-hotkey validation rules.
- **Acceptance:** [ ] All `$TS` cases pass
- **Verify:** `cargo test -p sx-hotkeys-model`
- **Out of scope:** registration

### R2-16 · `libs/capture-math` and `libs/recording-model`
- **Lane:** LIB · **Size:** M · **Fit:** any
- **Depends on:** R1-02, R2-10 · **Unblocks:** R5-10, R5-11, R8-03 · **Parallel-safe with:** wave 3
- **Ports:** P2-20 · **Also uses:** P2-27
- **Port from:** `$TS packages/core/src/features/{capture,pin,imaging,recording}/`, tests `capture/`, `pin/`, `recording/`; `$ORIG ScreenCaptureLib/*`, `Screenshot_Transparent`, `ScreenRecorder`
- **Creates / modifies:** `libs/capture-math/**`, `libs/recording-model/**`
- **Covers:** F-CAP-*, F-RGN-*, F-PIN-*, F-REC-* unit side
- **Steps:**
  1. Region-capture options/actions, info-text tokens, window rectangles z-order hit testing, magnifier grid, last/custom
     region, transparent-capture alpha reconstruction, auto-capture schedule, pin-to-screen geometry.
  2. Recording state machine (Waiting → BeforeStart → Recording ⇄ Paused → Encoding → Done/Aborted), option model,
     camera overlay layout, GIF conversion plan.
- **Acceptance:** [ ] All `$TS` cases pass
- **Verify:** `cargo test -p sx-capture-math -p sx-recording-model`
- **Out of scope:** UI

### R2-17 · `libs/tools-data`: non-image tool logic
- **Lane:** LIB · **Size:** L · **Fit:** any
- **Depends on:** R2-06, R2-08 · **Unblocks:** R8-07, R8-08, R9-01..R9-06 · **Parallel-safe with:** wave 3
- **Ports:** P2-21, P2-25, P2-27
- **Port from:** `$TS packages/core/src/features/tools/{hash,indexer,qr,color-picker,analyze-image,gif-maker,gif-trimmer,video-converter,video-thumbnailer,video-trimmer,network-monitor,monitor-test,ruler,mouse-highlighter,format.ts}`, `features/ocr/`, tests `tools/`
- **Creates / modifies:** `libs/tools-data/**`
- **Covers:** F-T-* unit side
- **Steps:**
  1. Hash checker (md5/sha1/sha256/sha384/sha512/crc32 streaming), directory indexer (HTML/TXT/XML/JSON outputs
     byte-equal to `$TS`), QR encode/decode (`rxing`, ZXing parity) — ADR if not `rxing`.
  2. Video converter/trimmer/thumbnailer and GIF maker/trimmer plans (argv through `libs/ffmpeg`), lossless GIF trim.
  3. AI analysis prompts and provider request/response mapping (OpenAI, Gemini, OpenRouter); OCR language-pack
     manifest model (X8); network-monitor stats, monitor-test patterns, ruler and mouse-highlighter models.
- **Acceptance:** [ ] All `$TS` cases pass; indexer outputs equal the oracle
- **Verify:** `cargo test -p sx-tools-data`
- **Out of scope:** image tools (R3-17)

### R2-18 · `libs/menu-model`: main menu, tray menu, actions toolbar, quick task menu
- **Lane:** LIB · **Size:** S · **Fit:** any
- **Depends on:** R1-01, R2-03 · **Unblocks:** R5-09, R9-07 · **Parallel-safe with:** wave 3
- **Ports:** — · **Also uses:** P3-06, P3-07, P7-12
- **Port from:** `$TS packages/core/src/features/app-menu/`, `features/tools/actions-toolbar.ts`, tests `app-menu/`; `$ORIG MainMenuBuilder`
- **Creates / modifies:** `libs/menu-model/**`
- **Covers:** F-UI-* unit side
- **Steps:** 1. Menu trees from the job catalog, settings and capabilities (hidden vs disabled rule), upload-disabled gating, recent items; actions toolbar and quick-task menu models.
- **Acceptance:** [ ] All `$TS` cases pass
- **Verify:** `cargo test -p sx-menu-model`
- **Out of scope:** drawing
