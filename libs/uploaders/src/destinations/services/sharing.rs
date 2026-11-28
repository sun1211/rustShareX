//! URL sharing services: social pages opened in the browser, the email sharer and Pushbullet.
//!
//! Original: `URLSharingServices/*.cs`. Ported from: `$TS destinations/sharing.ts`.

use sx_http_codec::url_encoding::url_encode;

use super::email;
use crate::destinations::Env;
use crate::destinations::Uploaded;
use crate::destinations::files::pushbullet;
use crate::types::UploadResult;

/// Original: the `URLFormatString` of each service; the https forms are used where the site supports them.
pub const TEMPLATES: &[(&str, &str)] = &[
    ("Facebook", "https://www.facebook.com/sharer/sharer.php?u={0}"),
    ("Reddit", "https://www.reddit.com/submit?url={0}"),
    (
        "Pinterest",
        "https://pinterest.com/pin/create/button/?url={0}&media={0}",
    ),
    ("Tumblr", "https://www.tumblr.com/share?v=3&u={0}"),
    ("LinkedIn", "https://www.linkedin.com/shareArticle?url={0}"),
    ("StumbleUpon", "http://www.stumbleupon.com/submit?url={0}"),
    ("Delicious", "https://delicious.com/save?v=5&url={0}"),
    ("VK", "https://vk.com/share.php?url={0}"),
    ("GoogleImageSearch", "https://lens.google.com/uploadbyurl?url={0}"),
    (
        "BingVisualSearch",
        "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:{0}",
    ),
];

/// Original: `string.Format(URLFormatString, URLHelpers.URLEncode(url))`: every `{0}` gets the encoded address.
pub fn share_page_url(template: &str, url: &str) -> String {
    template.replace("{0}", &url_encode(url, false))
}

/// A result that shares `url` without expecting a new address.
fn shared(env: &Env<'_>, url: &str) -> UploadResult {
    // The page opens through the host port; nothing is sent over HTTP
    let mut result = UploadResult::new();
    result.url = Some(url.to_owned());
    result.errors = env.requester.errors();
    result.is_url_expected = false;
    result
}

/// Opens the share page of `template` in the browser.
fn open_page(env: &Env<'_>, template: &str, url: &str) -> Uploaded {
    // The browser belongs to the host
    if let Some(open) = env.ports.open_url {
        open(&share_page_url(template, url));
    } else {
        env.requester
            .add_error("Opening a browser is not available on this platform.");
    }
    Ok(shared(env, url))
}

/// Facebook.
pub fn facebook(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[0].1, url)
}

/// Reddit.
pub fn reddit(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[1].1, url)
}

/// Pinterest.
pub fn pinterest(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[2].1, url)
}

/// Tumblr.
pub fn tumblr(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[3].1, url)
}

/// LinkedIn.
pub fn linkedin(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[4].1, url)
}

/// StumbleUpon.
pub fn stumbleupon(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[5].1, url)
}

/// Delicious.
pub fn delicious(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[6].1, url)
}

/// VK.
pub fn vk(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[7].1, url)
}

/// Google Lens image search.
pub fn google_image_search(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[8].1, url)
}

/// Bing visual search.
pub fn bing_visual_search(env: &Env<'_>, url: &str) -> Uploaded {
    open_page(env, TEMPLATES[9].1, url)
}

/// Original: `EmailSharer`: the address is the body; automatic send or the email window.
pub fn email_share(env: &Env<'_>, url: &str) -> Uploaded {
    // Who gets it: the settings or the window
    let Some(details) = email::resolve_details(env, url)? else {
        env.requester.add_error("The email window is not available.");
        return Ok(shared(env, url));
    };
    // A failed send is reported on the result
    if let Some(problem) = email::send_mail(env, &details, None) {
        env.requester.add_error(&problem);
    }
    Ok(shared(env, url))
}

/// Original: `PushbulletSharer`: a link push titled "ShareX: URL share".
pub fn pushbullet_share(env: &Env<'_>, url: &str) -> Uploaded {
    pushbullet::push_link(env, url, "ShareX: URL share")?;
    Ok(shared(env, url))
}
