//! FTP, email, shared folder, YouTube, shorteners and sharing (card C-13 / R7-11).
//!
//! Original: `FileUploaders/{FTP,SFTP,Email,SharedFolderUploader,YouTube}.cs`, `URLShorteners/*.cs`, `URLSharingServices/*.cs`.
//! Ported from: `$TS destinations/{ftp,email,shared-folder,youtube,shorteners,sharing}.ts`.

pub mod email;
pub mod ftp;
pub mod shared_folder;
pub mod sharing;
pub mod shorteners;
pub mod youtube;

use super::files::pushbullet;
use super::{Action, Entry};

/// A file destination that is configured by `$check`.
macro_rules! file {
    ($id:expr, $check:path, $run:path) => {
        Entry {
            id: $id,
            check: |config, _| $check(config),
            action: Action::File($run),
        }
    };
}

/// A URL destination that is configured by `$check`.
macro_rules! url {
    ($id:expr, $check:path, $run:path) => {
        Entry {
            id: $id,
            check: |config, _| $check(config),
            action: Action::Url($run),
        }
    };
    // Needs no settings
    ($id:expr, $run:path) => {
        Entry {
            id: $id,
            check: |_, _| true,
            action: Action::Url($run),
        }
    };
}

/// The shortener, sharing and remaining file destinations of the registry.
pub const ENTRIES: &[Entry] = &[
    file!("file:FTP", ftp::check_config, ftp::upload),
    file!("file:Email", email::check_config, email::upload),
    file!(
        "file:SharedFolder",
        shared_folder::check_config,
        shared_folder::upload
    ),
    file!("file:YouTube", youtube::check_config, youtube::upload),
    url!("shortener:BITLY", shorteners::bitly_check, shorteners::bitly),
    url!("shortener:ISGD", shorteners::isgd),
    url!("shortener:VGD", shorteners::vgd),
    url!("shortener:TINYURL", shorteners::tinyurl),
    url!("shortener:TURL", shorteners::turl),
    url!("shortener:YOURLS", shorteners::yourls_check, shorteners::yourls),
    url!("shortener:QRnet", shorteners::qr_net),
    url!("shortener:TwoGP", shorteners::two_gp),
    url!("shortener:VURL", shorteners::vurl),
    url!("shortener:Polr", shorteners::polr_check, shorteners::polr),
    url!("shortener:FirebaseDynamicLinks", shorteners::firebase),
    url!("shortener:Kutt", shorteners::kutt_check, shorteners::kutt),
    url!("shortener:ZeroWidthShortener", shorteners::zero_width),
    url!("sharing:Email", email::check_config, sharing::email_share),
    url!("sharing:Facebook", sharing::facebook),
    url!("sharing:Reddit", sharing::reddit),
    url!("sharing:Pinterest", sharing::pinterest),
    url!("sharing:Tumblr", sharing::tumblr),
    url!("sharing:LinkedIn", sharing::linkedin),
    url!("sharing:StumbleUpon", sharing::stumbleupon),
    url!("sharing:Delicious", sharing::delicious),
    url!("sharing:VK", sharing::vk),
    url!("sharing:GoogleImageSearch", sharing::google_image_search),
    url!("sharing:BingVisualSearch", sharing::bing_visual_search),
    url!(
        "sharing:Pushbullet",
        pushbullet::check_config,
        sharing::pushbullet_share
    ),
];
