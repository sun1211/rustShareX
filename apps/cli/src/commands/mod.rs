//! The verbs of `sharex`, one file each (architect A.10 `apps/cli/src/commands/<verb>.rs`).
//!
//! Ported from: `$TS` `apps/cli/src/commands/index.ts` (the command table). Each verb returns a `CliResult`; the
//! flag parser, the errors and the exit codes they share are in `crate::usage`.

pub(crate) mod action;
pub(crate) mod effects;
pub(crate) mod hash;
pub(crate) mod history;
pub(crate) mod image;
pub(crate) mod index;
pub(crate) mod metadata;
pub(crate) mod name;
pub(crate) mod ocr;
pub(crate) mod qr;
pub(crate) mod share;
pub(crate) mod shorten;
pub(crate) mod sxcu;
pub(crate) mod upload;
