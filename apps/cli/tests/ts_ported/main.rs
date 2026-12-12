//! The `$TS` CLI tests (`apps/cli/test/*.test.ts`, 52 cases) ported to run the real `sharex-cli` binary.
//!
//! Ported from: `$TS` `apps/cli/test/{commands,action,destinations,effects,history,image,ocr,sxcu,upload}.test.ts`
//! and `integration/pack.test.ts`. One module per `$TS` file; the cases keep their order and names. Expected outputs,
//! exit codes and files come from the `$TS` tests and sources, not from this program's code. Only the network is
//! faked (the shared mock HTTP host of the E2E suites).
//!
//! Added after a mutation run: `uploads`, `settings` and `tools` cover the options those 52 cases never reach, each read
//! from the `$TS` source its `Spec:` line names (they are not `$TS` tests).
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod action;
mod commands;
mod destinations;
mod effects;
mod history;
mod image;
mod ocr;
mod pack;
mod settings;
mod support;
mod sxcu;
mod tools;
mod upload;
mod uploads;
