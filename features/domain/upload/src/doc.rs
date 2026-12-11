//! Account objects of the uploaders document: the codec types read from and written to `UploadersConfig` members.
//!
//! The keys are the settings file's own (`Client_ID`, `Token`, `AuthToken` …); the codec types are what `libs/http-codec` works on.

use sx_http_codec::oauth1_flow::OAuth1Info;
use sx_http_codec::oauth2::{OAuth2Info, OAuth2Token};
use sx_sharex_json::{Number, Object, Value};

/// A text member, empty when absent or not text.
fn text(obj: &Object, key: &str) -> String {
    obj.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

/// A text member that is `None` when absent, null or empty.
fn opt_text(obj: &Object, key: &str) -> Option<String> {
    Some(text(obj, key)).filter(|t| !t.is_empty())
}

/// The object stored under `member`.
fn member_object<'a>(doc: &'a Value, member: &str) -> Option<&'a Object> {
    doc.as_object()?.get(member)?.as_object()
}

/// Stores `value` under `member` of the document.
fn put(doc: &mut Value, member: &str, value: Value) {
    // A document that is no object cannot hold members
    if let Some(obj) = doc.as_object_mut() {
        obj.insert(member, value);
    }
}

/// Text value helper.
fn s(value: &str) -> Value {
    Value::String(value.to_owned())
}

/// The OAuth 2 account stored under `member`; an empty account when absent.
pub fn read_oauth2(doc: &Value, member: &str) -> OAuth2Info {
    // Without the expected shape there is nothing to do here
    let Some(obj) = member_object(doc, member) else {
        // Stop here: the rest does not apply
        return OAuth2Info::default();
    };
    let token = obj.get("Token").and_then(Value::as_object).map(|t| OAuth2Token {
        access_token: text(t, "access_token"),
        refresh_token: opt_text(t, "refresh_token"),
        expires_in: t
            .get("expires_in")
            .and_then(Value::as_f64)
            .map_or(0, |n| n as i64),
        token_type: opt_text(t, "token_type"),
        scope: opt_text(t, "scope"),
        expire_date: opt_text(t, "ExpireDate"),
    });
    OAuth2Info {
        client_id: text(obj, "Client_ID"),
        client_secret: text(obj, "Client_Secret"),
        token,
        needs_reauth: obj.get("NeedsReauth").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// Stores an OAuth 2 account; the member's other keys stay.
pub fn write_oauth2(doc: &mut Value, member: &str, info: &OAuth2Info) {
    let mut obj = member_object(doc, member).cloned().unwrap_or_default();
    obj.insert("Client_ID", s(&info.client_id));
    obj.insert("Client_Secret", s(&info.client_secret));
    // The token is an object, or null when the account has none
    let token = match &info.token {
        Some(t) => {
            let mut o = Object::new();
            o.insert("access_token", s(&t.access_token));
            o.insert("refresh_token", t.refresh_token.as_deref().map_or(Value::Null, s));
            o.insert("expires_in", Value::Number(Number::from_i64(t.expires_in)));
            o.insert("token_type", t.token_type.as_deref().map_or(Value::Null, s));
            o.insert("scope", t.scope.as_deref().map_or(Value::Null, s));
            o.insert("ExpireDate", t.expire_date.as_deref().map_or(Value::Null, s));
            Value::Object(o)
        }
        None => Value::Null,
    };
    obj.insert("Token", token);
    // The re-authorisation flag is stored only while set
    if info.needs_reauth {
        obj.insert("NeedsReauth", Value::Bool(true));
    } else {
        obj.remove("NeedsReauth");
    }
    put(doc, member, Value::Object(obj));
}

/// The OAuth 1 account stored under `member`.
pub fn read_oauth1(doc: &Value, member: &str) -> OAuth1Info {
    // Without the expected shape there is nothing to do here
    let Some(obj) = member_object(doc, member) else {
        // Stop here: the rest does not apply
        return OAuth1Info::default();
    };
    OAuth1Info {
        consumer_key: text(obj, "ConsumerKey"),
        consumer_secret: text(obj, "ConsumerSecret"),
        auth_token: text(obj, "AuthToken"),
        auth_secret: text(obj, "AuthSecret"),
        auth_verifier: text(obj, "AuthVerifier"),
        user_token: text(obj, "UserToken"),
        user_secret: text(obj, "UserSecret"),
    }
}

/// Stores an OAuth 1 account; the member's other keys stay.
pub fn write_oauth1(doc: &mut Value, member: &str, info: &OAuth1Info) {
    let mut obj = member_object(doc, member).cloned().unwrap_or_default();
    // Each part of the account
    for (key, value) in [
        ("ConsumerKey", &info.consumer_key),
        ("ConsumerSecret", &info.consumer_secret),
        ("AuthToken", &info.auth_token),
        ("AuthSecret", &info.auth_secret),
        ("AuthVerifier", &info.auth_verifier),
        ("UserToken", &info.user_token),
        ("UserSecret", &info.user_secret),
    ] {
        obj.insert(key, s(value));
    }
    put(doc, member, Value::Object(obj));
}

/// Stores the profile of a Google account (only the profile's own keys).
pub fn write_user_info(doc: &mut Value, member: &str, profile: &Object) {
    let mut out = member_object(doc, member).cloned().unwrap_or_default();
    // Only the keys of `OAuthUserInfo` are kept
    for key in ["sub", "name", "given_name", "picture", "locale"] {
        // A key the answer lacks keeps its old value
        if let Some(v) = profile.get(key) {
            out.insert(key, v.clone());
        }
    }
    put(doc, member, Value::Object(out));
}

/// Stores Photobucket's sub-domain and user name.
pub fn write_photobucket_account(doc: &mut Value, subdomain: &str, album_id: &str) {
    let mut obj = member_object(doc, "PhotobucketAccountInfo")
        .cloned()
        .unwrap_or_default();
    obj.insert("Subdomain", s(subdomain));
    obj.insert("AlbumID", s(album_id));
    put(doc, "PhotobucketAccountInfo", Value::Object(obj));
}

/// Writes one setting a destination asked to save (`Env::save`) into the document: `key` is the member's own path, text `value`.
///
/// Two shapes of key exist: an OAuth 2 account member (`ImgurOAuth2Info.Token.access_token`, `….NeedsReauth`) and a plain top-level
/// setting (`FTPAccountList`, `EmailLastTo`). Anything else is not a setting a destination saves and is left out.
pub fn apply_saved(doc: &mut Value, key: &str, value: &str) {
    // A key with a dot names a part of an account; one without names a top-level setting
    let Some((member, part)) = key.split_once('.') else {
        let current = doc.as_object().and_then(|o| o.get(key));
        // A list or an object travels as JSON text and is written back as the value it was; any other setting is text
        let next = match current {
            Some(Value::Array(_) | Value::Object(_)) => sx_sharex_json::read_json(value).ok(),
            _ => Some(s(value)),
        };
        // A text that no longer parses leaves the setting as it was
        if let Some(next) = next {
            put(doc, key, next);
        }
        // A top-level setting has no account part to set
        return;
    };
    // The account as it is now, the one part changed, and the account written back whole (the token keeps its object shape)
    let mut info = read_oauth2(doc, member);
    set_account_part(&mut info, part, value);
    write_oauth2(doc, member, &info);
}

/// Sets one part of an OAuth 2 account from its saved text; a part that is no member of the account changes nothing.
fn set_account_part(info: &mut OAuth2Info, part: &str, value: &str) {
    // A saved empty text is an absent optional member
    let optional = Some(value).filter(|v| !v.is_empty()).map(str::to_owned);
    // One arm per member of the account that `save_oauth2` writes
    match part {
        "Client_ID" => info.client_id = value.to_owned(),
        "Client_Secret" => info.client_secret = value.to_owned(),
        "NeedsReauth" => info.needs_reauth = value.eq_ignore_ascii_case("true"),
        // No access token means no token: the account is signed out
        "Token.access_token" if value.is_empty() => info.token = None,
        "Token.access_token" => token_of(info).access_token = value.to_owned(),
        "Token.refresh_token" => token_of(info).refresh_token = optional,
        "Token.expires_in" => token_of(info).expires_in = value.trim().parse().unwrap_or(0),
        "Token.token_type" => token_of(info).token_type = optional,
        "Token.scope" => token_of(info).scope = optional,
        "Token.ExpireDate" => token_of(info).expire_date = optional,
        // Not a member of the account
        _ => {}
    }
}

/// The token of the account, created empty when the account has none yet.
fn token_of(info: &mut OAuth2Info) -> &mut OAuth2Token {
    info.token.get_or_insert_with(OAuth2Token::default)
}
