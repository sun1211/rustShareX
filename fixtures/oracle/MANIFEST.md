# Oracle corpus manifest (R0-09)

Expected values produced by the `$TS` code (`6f1119d1`), data only. Generator: `packages/core/test/oracle-export.test.ts` on the
throwaway branch `oracle/export` (commit `0e6b80d1`, local branch of the repository, not merged into `rust_migrate`).
Date: 2026-11-26. Checked by `cargo xtask fixtures --check-oracle` (every file has a row; `sha256` cells must match).

| Path | Content | Count | Checksum |
|---|---|---|---|
| `naming/patterns.json` | name-pattern evaluations, fixed clock 2024-03-09 15:04:05.007, 4 contexts × (28 `$TS` test patterns + 500 generated, no random tokens) | 2112 cases | sha256:72fd318faa786e1ede7f7cc9d2e0abb49671bed97f957dc1ea59c254cf8ade71 |
| `ffmpeg/recording-args.json` | `buildRecordingArgs` argv: 3 platforms × every video codec × audio on/off × cursor on/off × 2 areas | 336 cases | sha256:1a22083de41bc3614084077ee7349f100a3b31c8cc6ca301fd3cdeabd20410e3 |
| `ffmpeg/split-user-args.json` | `splitUserArgs` edge inputs | 5 cases | sha256:801c4599bdbf25b437a53ed8c8ac1eceec157025f89e71061b41f7fc5b1724bb |
| `effects/_summary.json` | per effect: parameter-set count and error count | 281 effects | sha256:30c76145b22ca7d7276eef045b268967d2783a6375aff5085d82590fb620db9b |
| `effects/` | one JSON per catalog effect: 16×12 source and results for default, min, max, each enum option, flipped bools (CanvasKit CPU raster, fixed `random`); pixels inline when ≤ 64 KB, else size + sha256 | 914 goldens (adjustments 47, filters 171, manipulations 42, drawings 21 effects) | — |
| `pipeline/after-capture-plans.json` | `planAfterCapture` steps for every subset of the 13 planning flags × alreadyAnnotated × hasActiveActions, plus 23 single-flag rows | 32791 plans | sha256:a2e952c88c3ae52b704d1a9c21bbedefc4e8f3d94990e302fff515489a1e82b4 |
| `pipeline/prepare-flags.json` | `prepareAfterCaptureFlags` for 5 flag sets × 8 context combinations | 40 cases | sha256:643cf4319379161764da18fbe559d43117a6127c785b4846c2eba2b971869add |
| `pipeline/after-upload-plans.json` | `planAfterUpload` steps for 64 flag sets × 8 jobs × regex × https × 4 length rules | 8192 plans | sha256:202435bab236ecd55c10b609f1b65cdb35206b567533f4b7afa65c05e6cd61fc |
| `pipeline/url-helpers.json` | `forceHttpsUrl`, `applyUrlRegex` (JS replacement syntax, invalid pattern), `isUrlExpectedAfterUpload` | 7 + 15 + 8 cases | sha256:52e9bf6be4907d72fa39b1e77eb7669637bb6c2b264538fa0f1a458ba864422f |
| `generator/oracle-export-more.test.ts` | the exporter that produced `pipeline/` (copy into `packages/core/test` of the `oracle/export` worktree) | — | sha256:3c13e4e4d98555a27ecca8ed48344017b0e7713495f240292efa0966b15646d5 |
| `beautify/layouts.json` | `planBeautify` layouts: 20 images × 32 option sets, plus insets | 640 plans + 20 insets | sha256:04f1f6da47cb10037bcbf006691633d9d5118518caee61102e6d5822ce601ce3 |
| `beautify/output-padding.json` | output size and padding rules | 168 rows | sha256:728c87bb89a9acd826700aa52ac39f216d86fc0209dcf68f47dafef2434c58d5 |
| `beautify/parsers.json` | colour, ratio, background type and shadow parsers | 11 + 15 + 9 + 7 cases | sha256:ae19590a28a630b84b39f351d1ea7899f967127f0c7bd23e091969183cd24c49 |
| `beautify/thumbnails.json` | thumbnail size and name rules | 98 rows + 7 names | sha256:aa3f7ab6c7d33d842bee0bc7179e12ac7e69c278dc68842477418d8b826203c7 |
| `beautify/tiles.json` | tile fit and scaling | 9 + 12 cases | sha256:a9ba92651894064ada965e7756782f22afbaf7db19bd1fad5d7e671da2e65140 |
| `metadata/formats.json` | metadata value formatting: custom grid, dots, sizes, formats | 70 + 16 + 11 + 91 cases | sha256:a53555a5fc46f25a8ee1f2156c70afab5ce2118b56fc7798fe15d1f535ac7a9e |
| `metadata/read.json` | reader output of 8 files (PNG, JPEG, EXIF, GPS, zTXt …) and 1110 damaged variants (cuts, byte sets, zeroed ranges) | 8 + 1110 cases | sha256:9a61c3220e19871370d411ab10d3e7dd8a1c4a8baa61b6b9044028b3f6ce8232 |
| `metadata/strip.json` | metadata stripping per format | 40 rows | sha256:13788f8a1376bd7ebea5b0e756bafbe6a006aaa8bd7407bf5127b630170a5569 |
| `uploaders/registry.json` | the 78-row destination table and filter-name resolution | 78 rows + 12 names | sha256:465c7829149e7a008a3dbba5634d43bda5c812228e451f7a8f84f0e95b05fbf2 |
| `uploaders/files.json` | file-type classes, filter parsing/format/validity, first-match resolution | 25 names + 150 validity + 25 matches | sha256:25143fad53288a9e4f4fede9f9b2a8097bb73dd19913fcd29fe455d7b707c4fe |
| `uploaders/helpers.json` | URL prefix/combine/last-segment, basic auth, Base58, XPath text, Pastebin syntaxes | 14 + 28 + 14 + 7 + 36 + 7 + 17 + 253 cases | sha256:9b90dca3dbda85e0a8beffa57bd8e62735129863c80f7fcadfcdeb55f7d47327 |
| `generator/oracle-export-beautify.test.ts` | the exporter of `beautify/` | — | sha256:0eb608c528d0ec167039f9a1531e536db9e1a6aabc83946194005c0d5c5364bf |
| `generator/oracle-export-metadata.test.ts` | the exporter of `metadata/` (needs `test/metadata/builders.ts` of the worktree) | — | sha256:9ab119c43311f1c0894f64efe525e95f13d89ba170c76f318093a2dcf8c21680 |
| `generator/oracle-export-uploaders.test.ts` | the exporter of `uploaders/` | — | sha256:f5d2b3a03942158bb13cd081be00357dccb7f0ad52a21cd322d6c900b3970396 |
| `annotations/defaults.json` | `createAnnotation` for the 19 types | 19 cases | sha256:a3d39aa8d7f92c57a8b854027146e39e06bd7c1ea6baa8819cd1ac28aec4ad50 |
| `annotations/geometry.json` | box, inflate, union, contains, distance, segment distance, rotate, unrotate | 400 rows | sha256:2eeda078a739fa704751869818a14841c146f6b8c970721c4fe57ccf8e1c6389 |
| `annotations/arrows.json` | head multipliers, cap/triangle/modern head points, whole-arrow figures (5 styles), freehand heads, tail bounds and hit tests | 5 + 200 + 300 + 100 + 200 cases | sha256:7f7bd730f82bd71c49d3601db6f39e43bede7db6786672792e0e4750c65b7393 |
| `annotations/curves.json` | curved line/arrow: control point, 24- and 5-segment path, distance, bounds, tangents, reset/ensure/set/offset/endpoints | 300 rows | sha256:75028f463118559343a485ec0da8a6333367d1d5971717a7799592f4f5c36fb1 |
| `annotations/steps.json` | step-number text for 5 step types, values -5..5000, plus previews | 520 + 5 rows | sha256:105feabff390d1d9037bfcff38d770ae3b7ef68df2acfac2701f4e6db036cb89 |
| `generator/oracle-export-annotations.test.ts` | the exporter of `annotations/` | — | sha256:2974171006968b338f3d06477900761c995c99c119e9b0b1def08624f9db9fa5 |
| `settings/codec.json` | damaged-text reads of all 76 settings classes (wrong types, nulls, removed/unknown keys, broken text): issues and rewritten output | 904 rows | sha256:b4dca1cef18de66aacf36503b1b1485b662bd13abb7abd89482749447a94576f |
| `settings/migrations.json` | app and hotkey migrations (views + sha256 of the output text) and version compare/upgrade pairs | 400 + 400 + 114 rows | sha256:564e2e7cdacbe66074529b76b2d3b058710cb3dc993a62a06ad637fddbfa889b |
| `generator/oracle-export-settings.test.ts` | the exporter of `settings/` | — | sha256:c03a9788cbc71d12294088cad65995a27df28f846ae2e1c43562dff943ba0f89 |
| `ffmpeg/converter.json` | converter argv (15 codecs x 9 qualities x 4 bitrate modes x 6 inputs + 5 custom), 15 extensions, 144 GIF filters, thumbnail argv, `time_slice` | 3245 + 15 + 144 + cases | sha256:a67bf1dae03fbdf7a7c941827288a3ae92402060cc5ac96aa39208a9605928fa |
| `tools/trimmer.json` | trimmer argv, timestamps and progress parsing | cases | sha256:0166effd15b8f300e27e63a0e31c74176f854b6fd78f9e6cb639014f6aa23267 |
| `tools/thumbnailer.json` | thumbnailer seek, names, sizes, text, sheet plan, results, dirs | cases | sha256:bbf1199e8cea5ce3f82ff388f7d169d113c43ba20c792cf818a602d09c214a1d |
| `generator/oracle-export-argv.test.ts` | the exporter of the 3 argv files | — | sha256:3b43c5ca9016df42d9b2bb58bcc28541d91de5a3782330f605ab68afecf3583b |
| `uploaders/requests.json` | every request of every registered destination: 71 destinations x 2 scripted answers x 2 inputs, with filled settings and accounts (method, url, headers, body, `checkConfig`) | 234 rows, 218 requests, 260 settings keys | sha256:2d440ac671c998c344208659155dee30f168f137709ce19b239b371547d8197c |
| `generator/oracle-export-requests.test.ts` | the exporter of `uploaders/requests.json` | — | sha256:1586c37ab979b8cad8cf133824a3b29d8f7e2f47cda0291692cf1b5cefbda8de |

Effect tolerance: `fixtures/golden/MANIFEST.md` (RF-30). One golden records an error (`resize_canvas` max: string too long in `$TS`).
Replayed by `libs/pipeline-plan/tests/oracle.rs` (4 tests), `libs/beautify/tests/oracle.rs` (5), `libs/metadata/tests/oracle.rs`
(3), `libs/uploaders/tests/oracle.rs` (4), `libs/uploaders/tests/oracle_requests.rs` (1), `libs/ffmpeg/tests/oracle_converter.rs` (2) and `libs/tools-data/tests/oracle.rs` (3). Real divergences found by the replays and fixed in Rust:
`apply_url_regex` did not expand JS `$&`, `` $` ``, `$'` (now follows `String.replace`); `parse_background_type` trimmed
its input (the `$TS` does not); the zTXt reader checked the Adler-32 trailer (fflate does not); `combine_url` removed
every slash at the join (`$TS` and the original remove one on each side); `plan_thumbnail_sheet` with 0 rows now gives `base - spacing` as the height.
Documented argv differences (Rust follows the original): `trim_timestamp` of 1e21 or more prints all digits (JS uses an exponent); `parse_trim_progress` does not read `0x10` as hex (`Number()` does).
Documented request differences: Plik JSON metadata carries `application/json` in Rust and the original, none in `$TS`; JSON member order (Paste.ee, Dropbox `arg`) is compared as a value;
random-dependent values (PrivateBin salt/iv/ciphertext, Immich asset id) are masked and Flickr (OAuth nonce/signature) is not compared, because the seeded random sources differ; 18 request-less destinations (sharing services open a browser URL; FTP, Mega, Email, SharedFolder, Azure, Pushbullet, Photobucket send none in the harness) record 0 requests.
Documented difference (not a bug): a GPS rational with denominator 0 makes `$TS` throw (`BigInt(NaN)`), Rust prints `NaN` like
the C# original; `libs/metadata/tests/oracle.rs` accepts exactly that case.

## Not exported yet (the card stays partial)

Nothing of the plan's list is left except the real-network behaviour of each destination (see NOT-VERIFIED). (Settings are exported and replayed by
`libs/config/tests/oracle.rs`, 4 tests; real fixes: the Mega `RootFolder` default keys `ID`/`Name`, and
`strip_upload_from_after_capture` now writes the remaining flags in ascending enum order. Documented differences, Rust
follows the original: shadow defaults 4/1.0/3/3, default `ImageEffectPresets`, case-insensitive bool strings, numeric
enums by value, unknown flag tokens reported, fractional numbers into ints rejected, explicit null of a nullable value
type kept.) (Annotations are exported and replayed by
`libs/annotations/tests/oracle.rs`, 5 tests, 0 geometry divergences; the only differences are the documented shadow
defaults of `defaults.rs` and the .NET `Width`/`Height` casing of `CanvasSize`, both normalised in the test.)  The plan's 566 effect goldens is met (914 ≥ 566).

## Regenerate

`git worktree add .ts-oracle-wt oracle/export`, then in it: `pnpm install --ignore-scripts --frozen-lockfile`, then in
`packages/core`: `ORACLE_OUT=<repo-relative dir> npx vitest run test/oracle-export.test.ts test/oracle-export-more.test.ts`
(never `/tmp`). Compare with `shasum -a 256` (two runs gave an identical aggregate hash).
