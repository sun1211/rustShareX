//! File hosts (card C-12 / R7-10): the small hosts, the account hosts (Puush, Hostr, MediaFire, SendSpace, Pushbullet), ownCloud, Seafile, Plik,
//! Streamable and Immich.
//!
//! Original: `ShareX.UploadersLib/FileUploaders`. Ported from: `$TS destinations/{file-hosts,account-hosts,owncloud,seafile,plik,streamable,immich}.ts`.

pub mod hostr;
pub mod immich;
pub mod mediafire;
pub mod mega;
pub mod owncloud;
pub mod plik;
pub mod pushbullet;
pub mod puush;
pub mod seafile;
pub mod sendspace;
pub mod small_hosts;
pub mod streamable;

use super::{Action, Entry};

/// The file-host destinations of the registry.
pub const ENTRIES: &[Entry] = &[
    Entry {
        id: "file:Pomf",
        check: |c, _| small_hosts::pomf_check(c),
        action: Action::File(small_hosts::pomf_upload),
    },
    Entry {
        id: "file:Uguu",
        check: |_, _| true,
        action: Action::File(small_hosts::uguu_upload),
    },
    Entry {
        id: "file:Transfersh",
        check: |_, _| true,
        action: Action::File(small_hosts::transfersh_upload),
    },
    Entry {
        id: "file:Sul",
        check: |c, _| small_hosts::sul_check(c),
        action: Action::File(small_hosts::sul_upload),
    },
    Entry {
        id: "file:Lambda",
        check: |c, _| small_hosts::lambda_check(c),
        action: Action::File(small_hosts::lambda_upload),
    },
    Entry {
        id: "file:ImgFish",
        check: |c, _| small_hosts::imgfish_check(c),
        action: Action::File(small_hosts::imgfish_upload),
    },
    Entry {
        id: "file:Lithiio",
        check: |c, _| small_hosts::lobfile_check(c),
        action: Action::File(small_hosts::lobfile_upload),
    },
    Entry {
        id: "file:OwnCloud",
        check: |c, _| owncloud::check_config(c),
        action: Action::File(owncloud::upload),
    },
    Entry {
        id: "file:Seafile",
        check: |c, _| seafile::check_config(c),
        action: Action::File(seafile::upload),
    },
    Entry {
        id: "file:Plik",
        check: |c, _| plik::check_config(c),
        action: Action::File(plik::upload),
    },
    Entry {
        id: "file:Streamable",
        check: |c, _| streamable::check_config(c),
        action: Action::File(streamable::upload),
    },
    Entry {
        id: "file:Immich",
        check: |c, _| immich::check_config(c),
        action: Action::File(immich::upload),
    },
    Entry {
        id: "file:Puush",
        check: |c, _| puush::check_config(c),
        action: Action::File(puush::upload),
    },
    Entry {
        id: "file:Localhostr",
        check: |c, _| hostr::check_config(c),
        action: Action::File(hostr::upload),
    },
    Entry {
        id: "file:MediaFire",
        check: |c, _| mediafire::check_config(c),
        action: Action::File(mediafire::upload),
    },
    Entry {
        id: "file:SendSpace",
        check: sendspace::check_config,
        action: Action::File(sendspace::upload),
    },
    Entry {
        id: "file:Pushbullet",
        check: |c, _| pushbullet::check_config(c),
        action: Action::File(pushbullet::upload),
    },
    Entry {
        id: "file:Mega",
        check: |c, _| mega::check_config(c),
        action: Action::File(mega::upload),
    },
];
