# Golden images manifest

Goldens are produced by the `$TS` exporters (R0-09) and the Rust effects (R3). Rows are added with each set.

## Golden comparison tolerance (RF-30)

- Integer and LUT effects: exact match (tolerance 0).
- Float-accumulating effects: per-channel tolerance 1, at most 0.1% of pixels differing.

| Set | Origin | Count |
|---|---|---|
| (none yet) | — | 0 |
