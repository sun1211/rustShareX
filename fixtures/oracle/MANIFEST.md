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

Effect tolerance: `fixtures/golden/MANIFEST.md` (RF-30). One golden records an error (`resize_canvas` max: string too long in `$TS`).

## Not exported yet (the card stays partial)

Annotation types, beautifier modes, `AfterCaptureTasks × AfterUploadTasks` pipeline plans, settings round-trips, upload
request shapes per destination, metadata reader outputs, converter/thumbnail argv. Each needs its own exporter in the
`oracle/export` branch; counts will be added here. The plan's 566 effect goldens is met (914 ≥ 566).

## Regenerate

`git worktree add /tmp/ts-wt oracle/export`, then in `/tmp/ts-wt`: `pnpm install --ignore-scripts --frozen-lockfile`, then in
`packages/core`: `ORACLE_OUT=/tmp/oracle npx vitest run test/oracle-export.test.ts`. Compare with `shasum -a 256` (two runs
gave an identical aggregate hash).
