# Reviews

Every review starts with its date and time: `YYYY-MM-DD_HHMM_<name>`, a file for one page or a folder when there is evidence beside it.
The time is the one of the commit that added the review (for the newest one, the time it was started).

| Review | What it is |
|---|---|
| [2026-12-26_1111_macos-full-verification](2026-12-26_1111_macos-full-verification/README.md) | Everything checked on macOS: structure, logic, tests, real app, resource use. Windows and Linux: list only |
| [2026-12-26_1101_app-resource-linux](2026-12-26_1101_app-resource-linux/README.md) | Resource use on Linux, with raw results |
| [2026-12-23_2152_app-resource-final-release-macos](2026-12-23_2152_app-resource-final-release-macos.md) | Resource gates of plan v7 on macOS (partial, on a busy machine) |
| [2026-12-14_2210_app-resource-bench-macos](2026-12-14_2210_app-resource-bench-macos.md) | First resource measurement, test build |

## Reference lists, not reviews

These two keep their names on purpose: `xtask` reads them by path (`xtask/src/trace/ids.rs`, `xtask/src/gen_config.rs`), so renaming them breaks
`cargo xtask trace` and `cargo xtask gen-config`.

- [sharex-functionality-inventory.md](sharex-functionality-inventory.md): every function of the original, with its id
- [sharex-settings-reference.md](sharex-settings-reference.md): every setting of the original
