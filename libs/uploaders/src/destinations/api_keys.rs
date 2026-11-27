//! The application's own API registrations.
//!
//! Original: `APIKeys.cs` (blank in the public source and injected at build). Ported from: `$TS destinations/api-keys.ts`.
//! They come from the release build (plan P5-04b); a destination whose keys are blank cannot connect and says so.

/// Every registration the destinations read; all blank in the public source.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiKeys {
    /// Imgur client id.
    pub imgur_client_id: String,
    /// Imgur client secret.
    pub imgur_client_secret: String,
    /// ImageShack key.
    pub image_shack_key: String,
    /// Flickr key.
    pub flickr_key: String,
    /// Flickr secret.
    pub flickr_secret: String,
    /// Photobucket consumer key.
    pub photobucket_consumer_key: String,
    /// Photobucket consumer secret.
    pub photobucket_consumer_secret: String,
    /// Pastebin key.
    pub pastebin_key: String,
    /// MediaFire app id.
    pub media_fire_app_id: String,
    /// MediaFire API key.
    pub media_fire_api_key: String,
    /// SendSpace key.
    pub send_space_key: String,
    /// Paste.ee application key.
    pub paste_ee_application_key: String,
    /// Dropbox client id.
    pub dropbox_client_id: String,
    /// Dropbox client secret.
    pub dropbox_client_secret: String,
    /// OneDrive client id.
    pub one_drive_client_id: String,
    /// OneDrive client secret.
    pub one_drive_client_secret: String,
    /// Google client id.
    pub google_client_id: String,
    /// Google client secret.
    pub google_client_secret: String,
    /// Box client id.
    pub box_client_id: String,
    /// Box client secret.
    pub box_client_secret: String,
    /// Bitly client id.
    pub bitly_client_id: String,
    /// Bitly client secret.
    pub bitly_client_secret: String,
    /// GitHub client id.
    pub github_client_id: String,
    /// GitHub client secret.
    pub github_client_secret: String,
    /// Pushbullet client id.
    pub pushbullet_client_id: String,
    /// Pushbullet client secret.
    pub pushbullet_client_secret: String,
    /// Lithiio key.
    pub lithiio_key: String,
    /// Streamable key.
    pub streamable_key: String,
}
