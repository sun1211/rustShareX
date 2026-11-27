//! The application registrations ShareX uses at each provider (plan P5-04b, ADR 0015).
//!
//! Original: `APIKeys/APIKeys.cs` (blank in the public source, injected at build).
//! Ported from: `$TS packages/core/src/features/oauth/registrations.ts`.
//!
//! This build ships no ids yet, so connecting an account without a key of its own says so instead of failing at the
//! provider. A non-empty value in the settings (hand-edited, or imported from the original) wins over this table.

/// A client id and secret.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientRegistration {
    /// Public client id (consumer key for OAuth 1).
    pub client_id: String,
    /// Client secret (consumer secret for OAuth 1).
    pub client_secret: String,
}

/// The shipped registrations, by `UploadersConfig` key of the account. Empty until P5-04b fills them in.
pub const CLIENT_REGISTRATIONS: &[(&str, ClientRegistration)] = &[
    ("ImgurOAuth2Info", ClientRegistration::empty()),
    ("GistOAuth2Info", ClientRegistration::empty()),
    ("DropboxOAuth2Info", ClientRegistration::empty()),
    ("OneDriveV2OAuth2Info", ClientRegistration::empty()),
    ("BoxOAuth2Info", ClientRegistration::empty()),
    ("BitlyOAuth2Info", ClientRegistration::empty()),
    ("GoogleDriveOAuth2Info", ClientRegistration::empty()),
    ("YouTubeOAuth2Info", ClientRegistration::empty()),
    ("GoogleCloudStorageOAuth2Info", ClientRegistration::empty()),
    ("FlickrOAuthInfo", ClientRegistration::empty()),
    ("PhotobucketOAuthInfo", ClientRegistration::empty()),
];

impl ClientRegistration {
    /// A registration with no id and no secret (usable in a `const` table).
    pub const fn empty() -> Self {
        Self {
            client_id: String::new(),
            client_secret: String::new(),
        }
    }
}

/// The registration for an account member, the settings' own non-empty values taking precedence.
pub fn registration_for(member: &str, own_id: Option<&str>, own_secret: Option<&str>) -> ClientRegistration {
    // The shipped row, or an empty one for a member without a registration
    let shipped = CLIENT_REGISTRATIONS
        .iter()
        .find(|(name, _)| *name == member)
        .map(|(_, row)| row.clone())
        .unwrap_or_default();
    // Each half is the settings' value when it is not blank, else the shipped one
    let pick = |own: Option<&str>, fallback: String| match own {
        Some(text) if !text.is_empty() => text.to_owned(),
        Some(_) | None => fallback,
    };
    ClientRegistration {
        client_id: pick(own_id, shipped.client_id),
        client_secret: pick(own_secret, shipped.client_secret),
    }
}
