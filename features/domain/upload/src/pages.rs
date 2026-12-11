//! The destination settings pages (S-DEST-01): which `UploadersConfig` members each uploader's page shows.
//!
//! Ported from: `$TS destination-pages.ts` (`DESTINATION_PAGE_SPECS`). Original: `DestinationSettingsPageBuilder`. The members use the
//! settings file's own key spelling; a test checks that every one exists in the schema.

/// One page of the destination settings window.
#[derive(Clone, Copy, Debug)]
pub struct PageSpec {
    /// Stable page id (deep links navigate by it).
    pub id: &'static str,
    /// The page title.
    pub title: &'static str,
    /// The navigation category id.
    pub category: &'static str,
    /// The `UploadersConfig` keys shown on the page, in order.
    pub members: &'static [&'static str],
    /// The registry ids the page configures; the page is ready when one of them passes its validator.
    pub uploaders: &'static [&'static str],
}

/// One navigation category of the window (a parent row in the page tree).
#[derive(Clone, Copy, Debug)]
pub struct Category {
    /// Stable category id (the `PageSpec::category` of its pages).
    pub id: &'static str,
    /// The icon name of the design (`image`, `file-text`, `file-up`, `link-2`).
    pub icon: &'static str,
}

/// The four categories in the original's order (URL sharing services have no page of their own).
pub const CATEGORIES: &[Category] = &[
    Category {
        id: "image-uploaders",
        icon: "image",
    },
    Category {
        id: "text-uploaders",
        icon: "file-text",
    },
    Category {
        id: "file-uploaders",
        icon: "file-up",
    },
    Category {
        id: "url-shorteners",
        icon: "link-2",
    },
];

/// A table row.
const fn page(
    id: &'static str,
    title: &'static str,
    category: &'static str,
    members: &'static [&'static str],
    uploaders: &'static [&'static str],
) -> PageSpec {
    PageSpec {
        id,
        title,
        category,
        members,
        uploaders,
    }
}

/// Every page, in the original's order.
pub const PAGES: &[PageSpec] = &[
    page(
        "imgur",
        "Imgur",
        "image-uploaders",
        &[
            "ImgurOAuth2Info",
            "ImgurAccountType",
            "ImgurDirectLink",
            "ImgurThumbnailType",
            "ImgurUseGIFV",
            "ImgurUploadSelectedAlbum",
            "ImgurSelectedAlbum",
            "ImgurAlbumList",
        ],
        &["image:Imgur"],
    ),
    page(
        "imageshack",
        "ImageShack",
        "image-uploaders",
        &["ImageShackSettings"],
        &["image:ImageShack"],
    ),
    page(
        "flickr",
        "Flickr",
        "image-uploaders",
        &["FlickrOAuthInfo", "FlickrSettings"],
        &["image:Flickr"],
    ),
    page(
        "photobucket",
        "Photobucket",
        "image-uploaders",
        &["PhotobucketOAuthInfo", "PhotobucketAccountInfo"],
        &["image:Photobucket"],
    ),
    page(
        "chevereto",
        "Chevereto",
        "image-uploaders",
        &["CheveretoUploader", "CheveretoDirectURL"],
        &["image:Chevereto"],
    ),
    page(
        "vgyme",
        "vgy.me",
        "image-uploaders",
        &["VgymeUserKey"],
        &["image:Vgyme"],
    ),
    page(
        "pastebin",
        "Pastebin",
        "text-uploaders",
        &["PastebinSettings"],
        &["text:Pastebin"],
    ),
    page(
        "paste_ee",
        "Paste.ee",
        "text-uploaders",
        &["Paste_eeUserKey", "Paste_eeEncryptPaste"],
        &["text:Paste_ee"],
    ),
    page(
        "gist",
        "GitHub Gist",
        "text-uploaders",
        &[
            "GistOAuth2Info",
            "GistPublishPublic",
            "GistRawURL",
            "GistCustomURL",
        ],
        &["text:Gist"],
    ),
    page(
        "upaste",
        "uPaste",
        "text-uploaders",
        &["UpasteUserKey", "UpasteIsPublic"],
        &["text:Upaste"],
    ),
    page(
        "hastebin",
        "Hastebin",
        "text-uploaders",
        &[
            "HastebinCustomDomain",
            "HastebinSyntaxHighlighting",
            "HastebinUseFileExtension",
        ],
        &["text:Hastebin"],
    ),
    page(
        "onetimesecret",
        "OneTimeSecret",
        "text-uploaders",
        &["OneTimeSecretAPIUsername", "OneTimeSecretAPIKey"],
        &["text:OneTimeSecret"],
    ),
    page(
        "pastie",
        "Pastie",
        "text-uploaders",
        &["PastieIsPublic"],
        &["text:Pastie"],
    ),
    page(
        "privatebin",
        "PrivateBin",
        "text-uploaders",
        &["PrivateBinSettings"],
        &["text:PrivateBin"],
    ),
    page(
        "ftp",
        "FTP / FTPS / SFTP",
        "file-uploaders",
        &["FTPAccountList"],
        &["file:FTP"],
    ),
    page(
        "dropbox",
        "Dropbox",
        "file-uploaders",
        &[
            "DropboxOAuth2Info",
            "DropboxUploadPath",
            "DropboxAutoCreateShareableLink",
            "DropboxUseDirectLink",
        ],
        &["file:Dropbox"],
    ),
    page(
        "onedrive",
        "OneDrive",
        "file-uploaders",
        &[
            "OneDriveV2OAuth2Info",
            "OneDriveV2SelectedFolder",
            "OneDriveAutoCreateShareableLink",
            "OneDriveUseDirectLink",
        ],
        &["file:OneDrive"],
    ),
    page(
        "googledrive",
        "Google Drive",
        "file-uploaders",
        &[
            "GoogleDriveOAuth2Info",
            "GoogleDriveIsPublic",
            "GoogleDriveDirectLink",
            "GoogleDriveUseFolder",
            "GoogleDriveFolderID",
            "GoogleDriveSelectedDrive",
        ],
        &["file:GoogleDrive"],
    ),
    page(
        "puush",
        "puush",
        "file-uploaders",
        &["PuushAPIKey"],
        &["file:Puush"],
    ),
    page(
        "box",
        "Box",
        "file-uploaders",
        &[
            "BoxOAuth2Info",
            "BoxSelectedFolder",
            "BoxShare",
            "BoxShareAccessLevel",
        ],
        &["file:Box"],
    ),
    page(
        "mega",
        "MEGA",
        "file-uploaders",
        &["MegaEmail", "MegaPassword", "MegaSelectedFolder"],
        &["file:Mega"],
    ),
    page(
        "amazons3",
        "Amazon S3",
        "file-uploaders",
        &["AmazonS3Settings"],
        &["file:AmazonS3"],
    ),
    page(
        "googlecloudstorage",
        "Google Cloud Storage",
        "file-uploaders",
        &[
            "GoogleCloudStorageOAuth2Info",
            "GoogleCloudStorageBucket",
            "GoogleCloudStorageDomain",
            "GoogleCloudStorageObjectPrefix",
            "GoogleCloudStorageRemoveExtensionImage",
            "GoogleCloudStorageRemoveExtensionVideo",
            "GoogleCloudStorageRemoveExtensionText",
            "GoogleCloudStorageSetPublicACL",
        ],
        &["file:GoogleCloudStorage"],
    ),
    page(
        "azurestorage",
        "Azure Storage",
        "file-uploaders",
        &[
            "AzureStorageAccountName",
            "AzureStorageAccountAccessKey",
            "AzureStorageContainer",
            "AzureStorageEnvironment",
            "AzureStorageCustomDomain",
            "AzureStorageUploadPath",
            "AzureStorageCacheControl",
        ],
        &["file:AzureStorage"],
    ),
    page(
        "b2",
        "Backblaze B2",
        "file-uploaders",
        &[
            "B2ApplicationKeyId",
            "B2ApplicationKey",
            "B2BucketName",
            "B2UploadPath",
            "B2UseCustomUrl",
            "B2CustomUrl",
        ],
        &["file:BackblazeB2"],
    ),
    page(
        "owncloud",
        "ownCloud / Nextcloud",
        "file-uploaders",
        &[
            "OwnCloudHost",
            "OwnCloudUsername",
            "OwnCloudPassword",
            "OwnCloudPath",
            "OwnCloudExpiryTime",
            "OwnCloudCreateShare",
            "OwnCloudDirectLink",
            "OwnCloud81Compatibility",
            "OwnCloudUsePreviewLinks",
            "OwnCloudAppendFileNameToURL",
            "OwnCloudAutoExpire",
        ],
        &["file:OwnCloud"],
    ),
    page(
        "immich",
        "Immich",
        "file-uploaders",
        &[
            "ImmichURL",
            "ImmichAPIKey",
            "ImmichAutoCreateShareableLink",
            "ImmichShowMetadata",
        ],
        &["file:Immich"],
    ),
    page(
        "mediafire",
        "MediaFire",
        "file-uploaders",
        &[
            "MediaFireUsername",
            "MediaFirePassword",
            "MediaFirePath",
            "MediaFireUseLongLink",
        ],
        &["file:MediaFire"],
    ),
    page(
        "pushbullet",
        "Pushbullet",
        "file-uploaders",
        &["PushbulletSettings"],
        &["file:Pushbullet", "sharing:Pushbullet"],
    ),
    page(
        "sendspace",
        "SendSpace",
        "file-uploaders",
        &["SendSpaceAccountType", "SendSpaceUsername", "SendSpacePassword"],
        &["file:SendSpace"],
    ),
    page(
        "hostr",
        "Hostr",
        "file-uploaders",
        &["LocalhostrEmail", "LocalhostrPassword", "LocalhostrDirectURL"],
        &["file:Localhostr"],
    ),
    page(
        "lambda",
        "Lambda",
        "file-uploaders",
        &["LambdaSettings"],
        &["file:Lambda"],
    ),
    page(
        "imgfish",
        "img.fish",
        "file-uploaders",
        &["ImgFishSettings"],
        &["file:ImgFish"],
    ),
    page(
        "lobfile",
        "LobFile",
        "file-uploaders",
        &["LithiioSettings"],
        &["file:Lithiio"],
    ),
    page(
        "pomf",
        "Pomf",
        "file-uploaders",
        &["PomfUploader"],
        &["file:Pomf", "file:Uguu"],
    ),
    page(
        "seafile",
        "Seafile",
        "file-uploaders",
        &[
            "SeafileAPIURL",
            "SeafileAuthToken",
            "SeafileRepoID",
            "SeafilePath",
            "SeafileIsLibraryEncrypted",
            "SeafileEncryptedLibraryPassword",
            "SeafileCreateShareableURL",
            "SeafileCreateShareableURLRaw",
            "SeafileShareDaysToExpire",
            "SeafileSharePassword",
        ],
        &["file:Seafile"],
    ),
    page("sul", "s-ul", "file-uploaders", &["SulAPIKey"], &["file:Sul"]),
    page(
        "streamable",
        "Streamable",
        "file-uploaders",
        &[
            "StreamableUsername",
            "StreamablePassword",
            "StreamableUseDirectURL",
        ],
        &["file:Streamable"],
    ),
    page(
        "plik",
        "Plik",
        "file-uploaders",
        &["PlikSettings"],
        &["file:Plik"],
    ),
    page(
        "youtube",
        "YouTube",
        "file-uploaders",
        &[
            "YouTubeOAuth2Info",
            "YouTubePrivacyType",
            "YouTubeUseShortenedLink",
            "YouTubeShowDialog",
        ],
        &["file:YouTube"],
    ),
    page(
        "sharedfolder",
        "Shared folder",
        "file-uploaders",
        &["LocalhostAccountList"],
        &["file:SharedFolder"],
    ),
    page(
        "email",
        "Email",
        "file-uploaders",
        &[
            "EmailSmtpServer",
            "EmailSmtpPort",
            "EmailFrom",
            "EmailPassword",
            "EmailRememberLastTo",
            "EmailLastTo",
            "EmailDefaultSubject",
            "EmailDefaultBody",
            "EmailAutomaticSend",
            "EmailAutomaticSendTo",
        ],
        &["file:Email", "sharing:Email"],
    ),
    page(
        "bitly",
        "bit.ly",
        "url-shorteners",
        &["BitlyOAuth2Info", "BitlyDomain"],
        &["shortener:BITLY"],
    ),
    page(
        "yourls",
        "YOURLS",
        "url-shorteners",
        &[
            "YourlsAPIURL",
            "YourlsSignature",
            "YourlsUsername",
            "YourlsPassword",
        ],
        &["shortener:YOURLS"],
    ),
    page(
        "polr",
        "Polr",
        "url-shorteners",
        &["PolrAPIHostname", "PolrAPIKey", "PolrIsSecret", "PolrUseAPIv1"],
        &["shortener:Polr"],
    ),
    page(
        "firebase",
        "Firebase Dynamic Links",
        "url-shorteners",
        &[
            "FirebaseWebAPIKey",
            "FirebaseDynamicLinkDomain",
            "FirebaseIsShort",
        ],
        &["shortener:FirebaseDynamicLinks"],
    ),
    page(
        "kutt",
        "Kutt",
        "url-shorteners",
        &["KuttSettings"],
        &["shortener:Kutt"],
    ),
    page(
        "zerowidth",
        "Zero Width Shortener",
        "url-shorteners",
        &["ZeroWidthShortenerURL", "ZeroWidthShortenerToken"],
        &["shortener:ZeroWidthShortener"],
    ),
];

/// The page with this id, for a deep link (`NavigateTo(pageId)`).
pub fn page_by_id(id: &str) -> Option<&'static PageSpec> {
    PAGES.iter().find(|p| p.id == id)
}

/// The first page of a category: selecting a category selects it.
pub fn first_page_of(category: &str) -> Option<&'static PageSpec> {
    PAGES.iter().find(|p| p.category == category)
}

/// The page that configures a registry id (`file:Dropbox` gives `dropbox`); `None` for ids without a page.
pub fn page_of_uploader(uploader_id: &str) -> Option<&'static PageSpec> {
    PAGES.iter().find(|p| p.uploaders.contains(&uploader_id))
}

/// Whether `member` is shown on some page.
pub fn is_page_member(member: &str) -> bool {
    // One page listing it is enough
    PAGES.iter().any(|p| p.members.contains(&member))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CU-12][S-DEST-01]
    #[test]
    fn every_page_member_exists_in_the_uploaders_schema() {
        let cls = sx_config::class("UploadersConfig").expect("UploadersConfig schema");
        // Each member of each page must be a key of the file
        for p in PAGES {
            // Visit the page's members
            for m in p.members {
                assert!(
                    cls.fields.iter().any(|f| f.key == *m),
                    "page {} lists unknown member {m}",
                    p.id
                );
            }
        }
    }
}
