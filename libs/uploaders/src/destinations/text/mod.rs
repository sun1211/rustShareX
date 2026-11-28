//! Text hosts (card R7-07): Pastebin, Paste.ee, Hastebin, OneTimeSecret, Paste2, Pastie, Slexy, uPaste, GitHub Gist and
//! PrivateBin.
//!
//! Original: `ShareX.UploadersLib/TextUploaders`. Ported from: `$TS destinations/{text-hosts,gist,private-bin,pastebin-syntax}.ts`.

pub mod gist;
pub mod hastebin;
pub mod onetimesecret;
pub mod paste2;
pub mod paste_ee;
pub mod pastebin;
pub mod pastebin_syntax;
pub mod pastie;
pub mod privatebin;
pub mod slexy;
pub mod upaste;

use super::{Action, Entry};

/// The text destinations of the registry.
pub const ENTRIES: &[Entry] = &[
    Entry {
        id: "text:Pastebin",
        check: |_, _| true,
        action: Action::File(pastebin::upload),
    },
    Entry {
        id: "text:Paste_ee",
        check: |_, _| true,
        action: Action::File(paste_ee::upload),
    },
    Entry {
        id: "text:Gist",
        check: |c, _| gist::check_config(c),
        action: Action::File(gist::upload),
    },
    Entry {
        id: "text:Upaste",
        check: |_, _| true,
        action: Action::File(upaste::upload),
    },
    Entry {
        id: "text:Hastebin",
        check: |_, _| true,
        action: Action::File(hastebin::upload),
    },
    Entry {
        id: "text:OneTimeSecret",
        check: |_, _| true,
        action: Action::File(onetimesecret::upload),
    },
    Entry {
        id: "text:Pastie",
        check: |_, _| true,
        action: Action::File(pastie::upload),
    },
    Entry {
        id: "text:Paste2",
        check: |_, _| true,
        action: Action::File(paste2::upload),
    },
    Entry {
        id: "text:Slexy",
        check: |_, _| true,
        action: Action::File(slexy::upload),
    },
    Entry {
        id: "text:PrivateBin",
        check: |_, _| true,
        action: Action::File(privatebin::upload),
    },
];

/// The format the task asked for (the editor's text format), supplied by the caller as `Task.TextFormat`.
pub(crate) fn task_format(config: &dyn crate::types::ConfigSource) -> Option<&str> {
    config.text("Task.TextFormat")
}
