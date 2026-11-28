//! Image hosts (card R7-06): Imgur, vgy.me, Chevereto, ImageShack, Flickr and Photobucket.
//!
//! Original: `ShareX.UploadersLib/ImageUploaders`. Ported from: `$TS destinations/{imgur,image-hosts,oauth1-hosts}.ts`.

pub mod chevereto;
pub mod flickr;
pub mod imageshack;
pub mod imgur;
pub mod photobucket;
pub mod vgyme;

use super::{Action, Entry};

/// The image destinations of the registry.
pub const ENTRIES: &[Entry] = &[
    Entry {
        id: "image:Imgur",
        check: |c, k| imgur::check_config(c, k),
        action: Action::File(imgur::upload),
    },
    Entry {
        id: "image:ImageShack",
        check: |c, _| imageshack::check_config(c),
        action: Action::File(imageshack::upload),
    },
    Entry {
        id: "image:Flickr",
        check: |c, _| flickr::check_config(c),
        action: Action::File(flickr::upload),
    },
    Entry {
        id: "image:Photobucket",
        check: |c, _| photobucket::check_config(c),
        action: Action::File(photobucket::upload),
    },
    Entry {
        id: "image:Chevereto",
        check: |c, _| chevereto::check_config(c),
        action: Action::File(chevereto::upload),
    },
    Entry {
        id: "image:Vgyme",
        check: |_, _| true,
        action: Action::File(vgyme::upload),
    },
];
