//! The provider table of the account flows: flavour, authorization page, code exchange and refresh of each OAuth provider.
//!
//! Ported from: the `*AuthorizationUrl`, `*AccessToken` and `*RefreshToken` functions of the `$TS` destination modules (`imgur.ts`,
//! `dropbox.ts`, `box.ts`, `gist.ts`, `shorteners.ts`, `onedrive.ts`, `google.ts`). The upload side of those destinations is R7-05+.

use crate::accounts::CALLBACK_URL;
use sx_http_codec::loopback::google_refresh_request;
use sx_http_codec::oauth2::{
    OAuth2Info, OAuth2Token, build_authorization_url, exchange_code_request, refresh_request,
};
use sx_http_codec::{HttpMethod, HttpRequest};
use sx_uploaders::request::{Cancelled, Requester};

/// How an account is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavour {
    /// The provider shows a PIN to paste (Imgur).
    Pin,
    /// The provider shows a code to paste (Dropbox, Box, Gist, bit.ly).
    Code,
    /// A pasted code with a PKCE proof (OneDrive).
    PkceCode,
    /// OAuth 1.0a with a pasted verifier (Flickr, Photobucket).
    Oauth1,
    /// A loopback redirect on 127.0.0.1 (the Google services).
    Loopback,
}

/// The flavour of an account member of `UploadersConfig`.
pub fn flavour_of(member: &str) -> Option<Flavour> {
    // One arm per account member
    match member {
        "ImgurOAuth2Info" => Some(Flavour::Pin),
        "GistOAuth2Info" | "DropboxOAuth2Info" | "BoxOAuth2Info" | "BitlyOAuth2Info" => Some(Flavour::Code),
        "OneDriveV2OAuth2Info" => Some(Flavour::PkceCode),
        "FlickrOAuthInfo" | "PhotobucketOAuthInfo" => Some(Flavour::Oauth1),
        "GoogleDriveOAuth2Info" | "YouTubeOAuth2Info" | "GoogleCloudStorageOAuth2Info" => {
            Some(Flavour::Loopback)
        }
        _ => None,
    }
}

/// The scope and the profile member of a Google account.
pub fn google_account(member: &str) -> Option<(&'static str, &'static str)> {
    // One arm per Google service
    match member {
        "GoogleDriveOAuth2Info" => Some((
            "https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/userinfo.profile",
            "GoogleDriveUserInfo",
        )),
        "YouTubeOAuth2Info" => Some((
            "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/userinfo.profile",
            "YouTubeUserInfo",
        )),
        "GoogleCloudStorageOAuth2Info" => Some((
            "https://www.googleapis.com/auth/devstorage.read_write https://www.googleapis.com/auth/userinfo.profile",
            "GoogleCloudStorageUserInfo",
        )),
        _ => None,
    }
}

const IMGUR_TOKEN: &str = "https://api.imgur.com/oauth2/token";
const BOX_TOKEN: &str = "https://www.box.com/api/oauth2/token";
const DROPBOX_TOKEN: &str = "https://api.dropboxapi.com/oauth2/token";
const GIST_TOKEN: &str = "https://github.com/login/oauth/access_token";
const BITLY_TOKEN: &str = "https://api-ssl.bitly.com/oauth/access_token";
const ONEDRIVE_AUTHORIZE: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
const ONEDRIVE_TOKEN: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";

/// The provider page the user signs in on; `None` for members without one.
pub fn authorization_url(member: &str, client_id: &str, challenge: Option<&str>) -> Option<String> {
    // One arm per provider
    match member {
        "ImgurOAuth2Info" => Some(build_authorization_url(
            "https://api.imgur.com/oauth2/authorize",
            &[("client_id", client_id), ("response_type", "pin")],
        )),
        "DropboxOAuth2Info" => Some(build_authorization_url(
            "https://www.dropbox.com/oauth2/authorize",
            &[("response_type", "code"), ("client_id", client_id)],
        )),
        "BoxOAuth2Info" => Some(build_authorization_url(
            "https://www.box.com/api/oauth2/authorize",
            &[("response_type", "code"), ("client_id", client_id)],
        )),
        "GistOAuth2Info" => Some(build_authorization_url(
            "https://github.com/login/oauth/authorize",
            &[
                ("client_id", client_id),
                ("redirect_uri", CALLBACK_URL),
                ("scope", "gist"),
            ],
        )),
        "BitlyOAuth2Info" => Some(build_authorization_url(
            "https://bitly.com/oauth/authorize",
            &[("client_id", client_id), ("redirect_uri", CALLBACK_URL)],
        )),
        "OneDriveV2OAuth2Info" => {
            let mut args = vec![
                ("client_id", client_id),
                ("scope", "offline_access files.readwrite"),
                ("response_type", "code"),
                ("redirect_uri", CALLBACK_URL),
            ];
            // The PKCE challenge rides along when the flow started one
            if let Some(challenge) = challenge {
                args.push(("code_challenge", challenge));
                args.push(("code_challenge_method", "S256"));
            }
            Some(build_authorization_url(ONEDRIVE_AUTHORIZE, &args))
        }
        _ => None,
    }
}

/// Posts a multipart form (Imgur, Box, Dropbox and Gist take their token calls this way).
fn multipart(
    http: &Requester<'_>,
    url: &str,
    args: &[(&str, &str)],
    headers: &[(&str, &str)],
) -> Result<Option<String>, Cancelled> {
    http.send_multipart(url, args, headers, HttpMethod::Post)
}

/// A call to a provider's token endpoint.
pub enum TokenCall {
    /// A multipart form: URL, fields and extra headers.
    Multipart(
        &'static str,
        Vec<(String, String)>,
        &'static [(&'static str, &'static str)],
    ),
    /// A ready codec request.
    Http(HttpRequest),
}

impl TokenCall {
    /// Sends the call; the answer text, or `None` after a failed request (the requester holds the error).
    pub fn send(&self, http: &Requester<'_>) -> Result<Option<String>, Cancelled> {
        // One arm per body style
        match self {
            // Multipart forms
            TokenCall::Multipart(url, args, headers) => {
                let borrowed: Vec<(&str, &str)> =
                    args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                multipart(http, url, &borrowed, headers)
            }
            // Url-encoded forms
            TokenCall::Http(request) => {
                // One arm per case
                let body = match &request.body {
                    // Bytes in memory
                    sx_http_codec::Body::Bytes(b) => b.clone(),
                    // Nothing to send
                    sx_http_codec::Body::Empty => Vec::new().into(),
                };
                let options = sx_uploaders::request::RequestOptions {
                    body,
                    content_type: request.header("Content-Type").unwrap_or("").to_owned(),
                    ..Default::default()
                };
                http.send_text(request.method, &request.url, &options)
            }
        }
    }
}

/// The code exchange of `member` as a call.
pub fn exchange_call(
    member: &str,
    info: &OAuth2Info,
    code: &str,
    verifier: Option<&str>,
) -> Option<TokenCall> {
    let id = info.client_id.as_str();
    let secret = info.client_secret.as_str();
    let pairs = |p: &[(&str, &str)]| {
        p.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect::<Vec<_>>()
    };
    // One arm per provider
    match member {
        "ImgurOAuth2Info" => Some(TokenCall::Multipart(
            IMGUR_TOKEN,
            pairs(&[
                ("client_id", id),
                ("client_secret", secret),
                ("grant_type", "pin"),
                ("pin", code),
            ]),
            &[],
        )),
        "BoxOAuth2Info" => Some(TokenCall::Multipart(
            BOX_TOKEN,
            pairs(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("client_id", id),
                ("client_secret", secret),
            ]),
            &[],
        )),
        "DropboxOAuth2Info" => Some(TokenCall::Multipart(
            DROPBOX_TOKEN,
            pairs(&[
                ("client_id", id),
                ("client_secret", secret),
                ("grant_type", "authorization_code"),
                ("code", code),
            ]),
            &[],
        )),
        "GistOAuth2Info" => Some(TokenCall::Multipart(
            GIST_TOKEN,
            pairs(&[("client_id", id), ("client_secret", secret), ("code", code)]),
            // GitHub answers JSON only when asked to
            &[("Accept", "application/json")],
        )),
        "BitlyOAuth2Info" => Some(TokenCall::Http(HttpRequest::form(
            HttpMethod::Post,
            BITLY_TOKEN,
            &[
                ("client_id", id),
                ("client_secret", secret),
                ("code", code),
                ("redirect_uri", CALLBACK_URL),
            ],
        ))),
        "OneDriveV2OAuth2Info" => {
            let mut extra = vec![("redirect_uri", CALLBACK_URL)];
            // The PKCE verifier matches the challenge of the start
            if let Some(v) = verifier {
                extra.push(("code_verifier", v));
            }
            Some(TokenCall::Http(exchange_code_request(
                ONEDRIVE_TOKEN,
                info,
                code,
                &extra,
            )))
        }
        _ => None,
    }
}

/// Sends the code exchange of `member`.
pub fn exchange(
    http: &Requester<'_>,
    member: &str,
    info: &OAuth2Info,
    code: &str,
    verifier: Option<&str>,
) -> Result<Option<String>, Cancelled> {
    // A member without an exchange has no answer
    match exchange_call(member, info, code, verifier) {
        Some(call) => call.send(http),
        None => Ok(None),
    }
}

/// bit.ly answers a query string with the token and no expiry or refresh token.
pub fn bitly_token(info: &OAuth2Info, answer: &str) -> Option<OAuth2Info> {
    let query = sx_http_codec::forms::parse_query(answer).ok()?;
    let token = query
        .iter()
        .find(|(k, _)| k == "access_token")
        .map(|(_, v)| v.clone())?;
    // An empty token is no token
    if token.is_empty() {
        return None;
    }
    Some(OAuth2Info {
        token: Some(OAuth2Token {
            access_token: token,
            ..OAuth2Token::default()
        }),
        ..info.clone()
    })
}

/// The refresh call of `member`; `None` for accounts without one or without credentials and a refresh token.
pub fn refresh_request_for(member: &str, info: &OAuth2Info) -> Option<TokenCall> {
    // One arm per refreshable provider
    match member {
        // Imgur and Box refresh with a multipart form; the codec request is the guard for credentials and refresh token
        "ImgurOAuth2Info" | "BoxOAuth2Info" => {
            // Only this case takes the branch
            let url = if member == "ImgurOAuth2Info" {
                IMGUR_TOKEN
            } else {
                BOX_TOKEN
            };
            refresh_request(url, info, &[])?;
            let refresh = info.token.as_ref()?.refresh_token.clone()?;
            Some(TokenCall::Multipart(
                // Only this case takes the branch
                if member == "ImgurOAuth2Info" {
                    IMGUR_TOKEN
                } else {
                    BOX_TOKEN
                },
                vec![
                    ("refresh_token".into(), refresh),
                    ("client_id".into(), info.client_id.clone()),
                    ("client_secret".into(), info.client_secret.clone()),
                    ("grant_type".into(), "refresh_token".into()),
                ],
                &[],
            ))
        }
        "OneDriveV2OAuth2Info" => refresh_request(ONEDRIVE_TOKEN, info, &[]).map(TokenCall::Http),
        "GoogleDriveOAuth2Info" | "YouTubeOAuth2Info" | "GoogleCloudStorageOAuth2Info" => {
            google_refresh_request(info).map(TokenCall::Http)
        }
        _ => None,
    }
}
