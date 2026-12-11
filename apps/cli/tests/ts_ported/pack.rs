//! The shipped program runs and lists its commands.
//!
//! Ported from: `$TS` `apps/cli/test/integration/pack.test.ts` (1 case). The `$TS` case packs an npm tarball, installs it
//! and runs `sharex --help`; the Rust program ships as one binary, so the part that carries over is the last step: the
//! built binary's `--help` succeeds with an empty standard error and lists the verbs. The tarball steps (`pnpm pack`,
//! `npm install`, only `dist/` is published) have no Rust counterpart.

use crate::support::Cli;

/// Covers: [P10-02][F-CLI]
/// Ported: $TS apps/cli/test/integration/pack.test.ts:20
/// "packs dist/ only, installs the tarball into an empty project and runs `sharex --help`" (the run step)
#[test]
fn the_built_program_runs_help_and_lists_upload_and_shorten() {
    // Scenario: run the program as an installed user would, in an empty folder
    let cli = Cli::new();
    let help = cli.run(&["--help"]);
    // Help succeeds with nothing on standard error
    help.ok();
    assert_eq!(help.stderr, "", "{}", help.describe());
    // The upload verbs are listed
    help.stdout_has("upload").stdout_has("shorten");
}
