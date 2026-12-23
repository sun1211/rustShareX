# Changes against eframe 0.37.0 + F7-01 (`vendor/eframe`)

- K7-08: renamed (package `sx-ui-host-native`, library `sx_ui_host_native`).
- K7-08: `src/plan.rs` is new (the pure table of repaint times, tests in `crates/ui-host/tests/plan.rs`), and `src/native/run.rs` keeps
  its repaint times in it instead of a `HashMap` (`request`, `take_due`, `pull_earlier`, `next`); nothing else in the loop changed.
- K7-08: formatted with the repository's `rustfmt.toml` (`cargo fmt --all` reaches this crate because `crates/ui-host` depends on
  it by path). Only whitespace.
