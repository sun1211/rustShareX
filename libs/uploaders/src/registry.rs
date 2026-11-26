//! The destination registry: the 78 original destinations as data, and the table of implementations.
//!
//! Original: `UploaderFactory` plus each service's `ServiceIdentifier` / `CheckConfig`. Ported from:
//! `$TS uploaders/registry.ts`. Ids are `<kind>:<Name>` because the original enum names collide across kinds (`Email`
//! is both a file destination and a sharing service, `FileUploader` redirects image and text). `status` is the audit
//! result (`docs/reseach/destinations-audit.md`): live, dead (kept for imports, disabled in the UI) or unknown (probe
//! before shipping). A destination without an implementation is listed but cannot upload.

use std::collections::BTreeMap;

use sx_contracts::capabilities::PlatformFeature;

use crate::types::{Destination, UploaderKind};

/// The audit result of a destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploaderStatus {
    /// The service works.
    Live,
    /// The service is gone: kept for imported settings, disabled in the UI.
    Dead,
    /// Not probed yet.
    Unknown,
}

/// Static facts of a destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UploaderMeta {
    /// `<kind>:<Name>`.
    pub id: &'static str,
    /// The kind.
    pub kind: UploaderKind,
    /// The original enum member name (`ServiceIdentifier`), also what imported settings store.
    pub name: &'static str,
    /// The display label.
    pub label: &'static str,
    /// Inventory id of the destination.
    pub feature: &'static str,
    /// The plan card that implements it.
    pub card: &'static str,
    /// The audit result.
    pub status: UploaderStatus,
    /// Platform features the destination needs; the UI disables it where one is missing.
    pub needs: &'static [PlatformFeature],
    /// Whether the endpoint speaks HTTPS.
    pub https: bool,
    /// `FileUploader` on image and text: sends to the file destination instead.
    pub redirect: bool,
    /// The user-defined `.sxcu` destinations.
    pub custom: bool,
}

/// The needs of most destinations.
const HTTP: &[PlatformFeature] = &[PlatformFeature::UploadHttp];

use UploaderKind::{File, Image, Sharing, Shortener, Text};
use UploaderStatus::{Dead, Live, Unknown};

/// A plain HTTPS destination.
const fn m(
    id: &'static str,
    kind: UploaderKind,
    name: &'static str,
    label: &'static str,
    feature: &'static str,
    card: &'static str,
    status: UploaderStatus,
) -> UploaderMeta {
    UploaderMeta {
        id,
        kind,
        name,
        label,
        feature,
        card,
        status,
        needs: HTTP,
        https: true,
        redirect: false,
        custom: false,
    }
}

/// The same with other platform needs.
const fn needs(row: UploaderMeta, needs: &'static [PlatformFeature]) -> UploaderMeta {
    UploaderMeta { needs, ..row }
}

/// The same as a user-defined `.sxcu` destination.
const fn custom(row: UploaderMeta) -> UploaderMeta {
    UploaderMeta { custom: true, ..row }
}

/// The same as a redirect to the file destination.
const fn redirect(row: UploaderMeta) -> UploaderMeta {
    UploaderMeta {
        redirect: true,
        ..row
    }
}

/// Every destination, grouped by kind in the order of the original enums.
pub const UPLOADER_META: [UploaderMeta; 78] = [
    m("image:Imgur", Image, "Imgur", "Imgur", "F-DST-001", "P5-06", Live),
    m(
        "image:ImageShack",
        Image,
        "ImageShack",
        "ImageShack",
        "F-DST-002",
        "P5-06",
        Unknown,
    ),
    m(
        "image:Flickr",
        Image,
        "Flickr",
        "Flickr",
        "F-DST-003",
        "P5-06",
        Live,
    ),
    m(
        "image:Photobucket",
        Image,
        "Photobucket",
        "Photobucket",
        "F-DST-004",
        "P5-06",
        Unknown,
    ),
    m(
        "image:Chevereto",
        Image,
        "Chevereto",
        "Chevereto",
        "F-DST-005",
        "P5-06",
        Live,
    ),
    m(
        "image:Vgyme",
        Image,
        "Vgyme",
        "vgy.me",
        "F-DST-006",
        "P5-06",
        Live,
    ),
    custom(m(
        "image:CustomImageUploader",
        Image,
        "CustomImageUploader",
        "CustomImageUploader",
        "F-DST-007",
        "P5-05",
        Live,
    )),
    redirect(m(
        "image:FileUploader",
        Image,
        "FileUploader",
        "FileUploader",
        "F-DST-008",
        "P5-02",
        Live,
    )),
    m(
        "text:Pastebin",
        Text,
        "Pastebin",
        "Pastebin",
        "F-DST-009",
        "P5-07",
        Live,
    ),
    m(
        "text:Paste2",
        Text,
        "Paste2",
        "Paste2",
        "F-DST-010",
        "P5-07",
        Unknown,
    ),
    m(
        "text:Slexy",
        Text,
        "Slexy",
        "Slexy",
        "F-DST-011",
        "P5-07",
        Unknown,
    ),
    m(
        "text:Paste_ee",
        Text,
        "Paste_ee",
        "Paste.ee",
        "F-DST-012",
        "P5-07",
        Live,
    ),
    m(
        "text:Gist",
        Text,
        "Gist",
        "GitHub Gist",
        "F-DST-013",
        "P5-07",
        Live,
    ),
    m(
        "text:Upaste",
        Text,
        "Upaste",
        "uPaste",
        "F-DST-014",
        "P5-07",
        Unknown,
    ),
    m(
        "text:Hastebin",
        Text,
        "Hastebin",
        "Hastebin",
        "F-DST-015",
        "P5-07",
        Unknown,
    ),
    m(
        "text:OneTimeSecret",
        Text,
        "OneTimeSecret",
        "OneTimeSecret",
        "F-DST-016",
        "P5-07",
        Live,
    ),
    m(
        "text:Pastie",
        Text,
        "Pastie",
        "Pastie",
        "F-DST-017",
        "P5-07",
        Unknown,
    ),
    m(
        "text:PrivateBin",
        Text,
        "PrivateBin",
        "PrivateBin",
        "F-DST-018",
        "P5-07",
        Live,
    ),
    custom(m(
        "text:CustomTextUploader",
        Text,
        "CustomTextUploader",
        "CustomTextUploader",
        "F-DST-019",
        "P5-05",
        Live,
    )),
    redirect(m(
        "text:FileUploader",
        Text,
        "FileUploader",
        "FileUploader",
        "F-DST-020",
        "P5-02",
        Live,
    )),
    m(
        "file:Dropbox",
        File,
        "Dropbox",
        "Dropbox",
        "F-DST-021",
        "P5-08",
        Live,
    ),
    needs(
        m("file:FTP", File, "FTP", "FTP", "F-DST-022", "P5-11", Live),
        &[PlatformFeature::UploadFtp, PlatformFeature::UploadSftp],
    ),
    m(
        "file:OneDrive",
        File,
        "OneDrive",
        "OneDrive",
        "F-DST-023",
        "P5-08",
        Live,
    ),
    m(
        "file:GoogleDrive",
        File,
        "GoogleDrive",
        "Google Drive",
        "F-DST-024",
        "P5-08",
        Live,
    ),
    m(
        "file:Puush",
        File,
        "Puush",
        "puush",
        "F-DST-025",
        "P5-10b",
        Unknown,
    ),
    m("file:Box", File, "Box", "Box", "F-DST-026", "P5-08", Live),
    m("file:Mega", File, "Mega", "MEGA", "F-DST-027", "P5-10b", Live),
    m(
        "file:AmazonS3",
        File,
        "AmazonS3",
        "Amazon S3",
        "F-DST-028",
        "P5-09",
        Live,
    ),
    m(
        "file:GoogleCloudStorage",
        File,
        "GoogleCloudStorage",
        "Google Cloud Storage",
        "F-DST-029",
        "P5-09",
        Live,
    ),
    m(
        "file:AzureStorage",
        File,
        "AzureStorage",
        "Azure Storage",
        "F-DST-030",
        "P5-09",
        Live,
    ),
    m(
        "file:BackblazeB2",
        File,
        "BackblazeB2",
        "Backblaze B2",
        "F-DST-031",
        "P5-09",
        Live,
    ),
    m(
        "file:OwnCloud",
        File,
        "OwnCloud",
        "ownCloud / Nextcloud",
        "F-DST-032",
        "P5-10a",
        Live,
    ),
    m(
        "file:Immich",
        File,
        "Immich",
        "Immich",
        "F-DST-033",
        "P5-10a",
        Live,
    ),
    m(
        "file:MediaFire",
        File,
        "MediaFire",
        "MediaFire",
        "F-DST-034",
        "P5-10b",
        Unknown,
    ),
    m(
        "file:Pushbullet",
        File,
        "Pushbullet",
        "Pushbullet",
        "F-DST-035",
        "P5-10b",
        Live,
    ),
    m(
        "file:SendSpace",
        File,
        "SendSpace",
        "SendSpace",
        "F-DST-036",
        "P5-10b",
        Unknown,
    ),
    m(
        "file:Localhostr",
        File,
        "Localhostr",
        "Hostr",
        "F-DST-037",
        "P5-10b",
        Unknown,
    ),
    m(
        "file:Lambda",
        File,
        "Lambda",
        "Lambda",
        "F-DST-038",
        "P5-10a",
        Unknown,
    ),
    m(
        "file:ImgFish",
        File,
        "ImgFish",
        "img.fish",
        "F-DST-039",
        "P5-10a",
        Unknown,
    ),
    m("file:Pomf", File, "Pomf", "Pomf", "F-DST-040", "P5-10a", Live),
    m("file:Uguu", File, "Uguu", "Uguu", "F-DST-041", "P5-10a", Unknown),
    m(
        "file:Seafile",
        File,
        "Seafile",
        "Seafile",
        "F-DST-042",
        "P5-10a",
        Live,
    ),
    m(
        "file:Streamable",
        File,
        "Streamable",
        "Streamable",
        "F-DST-043",
        "P5-10a",
        Unknown,
    ),
    m("file:Sul", File, "Sul", "s-ul", "F-DST-044", "P5-10a", Live),
    m(
        "file:Lithiio",
        File,
        "Lithiio",
        "LobFile",
        "F-DST-045",
        "P5-10a",
        Unknown,
    ),
    m(
        "file:Transfersh",
        File,
        "Transfersh",
        "transfer.sh",
        "F-DST-046",
        "P5-10a",
        Unknown,
    ),
    m("file:Plik", File, "Plik", "Plik", "F-DST-047", "P5-10a", Live),
    m(
        "file:YouTube",
        File,
        "YouTube",
        "YouTube",
        "F-DST-048",
        "P5-12",
        Live,
    ),
    needs(
        m(
            "file:SharedFolder",
            File,
            "SharedFolder",
            "SharedFolder",
            "F-DST-049",
            "P5-12",
            Live,
        ),
        &[PlatformFeature::FsWritePath],
    ),
    needs(
        m("file:Email", File, "Email", "Email", "F-DST-050", "P5-12", Live),
        &[PlatformFeature::UploadSmtp],
    ),
    custom(m(
        "file:CustomFileUploader",
        File,
        "CustomFileUploader",
        "CustomFileUploader",
        "F-DST-051",
        "P5-05",
        Live,
    )),
    m(
        "shortener:BITLY",
        Shortener,
        "BITLY",
        "bit.ly",
        "F-DST-052",
        "P5-13",
        Live,
    ),
    m(
        "shortener:ISGD",
        Shortener,
        "ISGD",
        "is.gd",
        "F-DST-053",
        "P5-13",
        Live,
    ),
    m(
        "shortener:VGD",
        Shortener,
        "VGD",
        "v.gd",
        "F-DST-054",
        "P5-13",
        Live,
    ),
    m(
        "shortener:TINYURL",
        Shortener,
        "TINYURL",
        "tinyurl.com",
        "F-DST-055",
        "P5-13",
        Live,
    ),
    m(
        "shortener:TURL",
        Shortener,
        "TURL",
        "turl.ca",
        "F-DST-056",
        "P5-13",
        Unknown,
    ),
    m(
        "shortener:YOURLS",
        Shortener,
        "YOURLS",
        "yourls.org",
        "F-DST-057",
        "P5-13",
        Live,
    ),
    m(
        "shortener:QRnet",
        Shortener,
        "QRnet",
        "qr.net",
        "F-DST-058",
        "P5-13",
        Unknown,
    ),
    m(
        "shortener:VURL",
        Shortener,
        "VURL",
        "vurl.com",
        "F-DST-059",
        "P5-13",
        Unknown,
    ),
    m(
        "shortener:TwoGP",
        Shortener,
        "TwoGP",
        "2.gp",
        "F-DST-060",
        "P5-13",
        Unknown,
    ),
    m(
        "shortener:Polr",
        Shortener,
        "Polr",
        "Polr",
        "F-DST-061",
        "P5-13",
        Live,
    ),
    m(
        "shortener:FirebaseDynamicLinks",
        Shortener,
        "FirebaseDynamicLinks",
        "Firebase Dynamic Links",
        "F-DST-062",
        "P5-13",
        Dead,
    ),
    m(
        "shortener:Kutt",
        Shortener,
        "Kutt",
        "Kutt",
        "F-DST-063",
        "P5-13",
        Live,
    ),
    m(
        "shortener:ZeroWidthShortener",
        Shortener,
        "ZeroWidthShortener",
        "Zero Width Shortener",
        "F-DST-064",
        "P5-13",
        Live,
    ),
    custom(m(
        "shortener:CustomURLShortener",
        Shortener,
        "CustomURLShortener",
        "CustomURLShortener",
        "F-DST-065",
        "P5-05",
        Live,
    )),
    needs(
        m(
            "sharing:Email",
            Sharing,
            "Email",
            "Email",
            "F-DST-066",
            "P5-14",
            Live,
        ),
        &[PlatformFeature::UploadSmtp],
    ),
    m(
        "sharing:Facebook",
        Sharing,
        "Facebook",
        "Facebook",
        "F-DST-067",
        "P5-14",
        Live,
    ),
    m(
        "sharing:Reddit",
        Sharing,
        "Reddit",
        "Reddit",
        "F-DST-068",
        "P5-14",
        Live,
    ),
    m(
        "sharing:Pinterest",
        Sharing,
        "Pinterest",
        "Pinterest",
        "F-DST-069",
        "P5-14",
        Live,
    ),
    m(
        "sharing:Tumblr",
        Sharing,
        "Tumblr",
        "Tumblr",
        "F-DST-070",
        "P5-14",
        Live,
    ),
    m(
        "sharing:LinkedIn",
        Sharing,
        "LinkedIn",
        "LinkedIn",
        "F-DST-071",
        "P5-14",
        Live,
    ),
    m(
        "sharing:StumbleUpon",
        Sharing,
        "StumbleUpon",
        "StumbleUpon",
        "F-DST-072",
        "P5-14",
        Dead,
    ),
    m(
        "sharing:Delicious",
        Sharing,
        "Delicious",
        "Delicious",
        "F-DST-073",
        "P5-14",
        Dead,
    ),
    m("sharing:VK", Sharing, "VK", "VK", "F-DST-074", "P5-14", Live),
    m(
        "sharing:Pushbullet",
        Sharing,
        "Pushbullet",
        "Pushbullet",
        "F-DST-075",
        "P5-14",
        Live,
    ),
    m(
        "sharing:GoogleImageSearch",
        Sharing,
        "GoogleImageSearch",
        "GoogleImageSearch",
        "F-DST-076",
        "P5-14",
        Live,
    ),
    m(
        "sharing:BingVisualSearch",
        Sharing,
        "BingVisualSearch",
        "BingVisualSearch",
        "F-DST-077",
        "P5-14",
        Live,
    ),
    custom(m(
        "sharing:CustomURLSharingService",
        Sharing,
        "CustomURLSharingService",
        "CustomURLSharingService",
        "F-DST-078",
        "P5-05",
        Live,
    )),
];

/// The facts of a destination, or none for an unknown id.
pub fn uploader_meta(id: &str) -> Option<&'static UploaderMeta> {
    UPLOADER_META.iter().find(|meta| meta.id == id)
}

/// The destinations of one kind, in registry order.
pub fn uploaders_of_kind(kind: UploaderKind) -> impl Iterator<Item = &'static UploaderMeta> {
    UPLOADER_META.iter().filter(move |meta| meta.kind == kind)
}

/// Original: `UploaderFilter.GetUploaderService`: a stored filter names the destination by its enum name; only the
/// image, text and file destinations count (the generic uploader services), searched in that order.
pub fn resolve_filter_destination(uploader: Option<&str>) -> Option<&'static UploaderMeta> {
    // An empty filter names nothing
    let wanted = uploader.filter(|name| !name.is_empty())?.to_lowercase();
    UPLOADER_META.iter().find(|meta| {
        matches!(meta.kind, Image | Text | File) && !meta.redirect && meta.name.to_lowercase() == wanted
    })
}

/// Why a destination could not be registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    /// A second implementation of one id is a wiring bug.
    AlreadyRegistered(String),
    /// An id the audit does not list would never be offered.
    UnknownDestination(String),
}

/// The implementations by id.
#[derive(Default)]
pub struct Registry {
    definitions: BTreeMap<String, Box<dyn Destination>>,
}

impl Registry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an implementation once and only for a listed id.
    pub fn register(&mut self, destination: Box<dyn Destination>) -> Result<(), RegistryError> {
        let id = destination.id().to_owned();
        // A second implementation of one id is a wiring bug
        if self.definitions.contains_key(&id) {
            return Err(RegistryError::AlreadyRegistered(id));
        }
        // An id the audit does not list would never be offered
        if uploader_meta(&id).is_none() {
            return Err(RegistryError::UnknownDestination(id));
        }
        self.definitions.insert(id, destination);
        Ok(())
    }

    /// The implementation, or none when it is not registered yet.
    pub fn get(&self, id: &str) -> Option<&dyn Destination> {
        self.definitions.get(id).map(|boxed| boxed.as_ref())
    }

    /// Ids that are listed but have no implementation (the redirects need none).
    pub fn missing(&self) -> Vec<&'static str> {
        UPLOADER_META
            .iter()
            .filter(|meta| !meta.redirect && !self.definitions.contains_key(meta.id))
            .map(|meta| meta.id)
            .collect()
    }
}
