//! The service-specific buttons of the destination pages (S-DEST-01): the logins that turn credentials into a key (ImageShack,
//! Pastebin, puush, LobFile, and MEGA through [`DestinationActions`]), the lists the pages pick from (Imgur albums, Pushbullet
//! devices, OneDrive, Box and MEGA folders), the Amazon S3 preview address and the fixed links of the pages. The results go into the
//! uploaders document; the window only shows them.
//!
//! Original: `DestinationSettingsAccounts` / `DestinationSettingsPageBuilder`. Ported from: `$TS destination-actions.ts`.

use crate::config::UploadersStore;
use crate::doc::read_oauth2;
use crate::engine::UploadServices;
use crate::mega::{ActionOutcome, DestinationActions, Folder, LOGIN_FAILED_MESSAGE, NO_ACCOUNT_MESSAGE};
use std::sync::Arc;
use sx_http_codec::oauth2::OAuth2Info;
use sx_http_codec::registrations::registration_for;
use sx_platform::launcher::Launcher;
use sx_sharex_json::{Number, Object, Value, read_json};
use sx_uploaders::destinations::Env;
use sx_uploaders::destinations::cloud::amazon_s3;
use sx_uploaders::destinations::cloud::dropbox::expand_folder_pattern;
use sx_uploaders::destinations::cloud::{box_com, onedrive};
use sx_uploaders::destinations::common::{combine_url, now_i64};
use sx_uploaders::destinations::files::{pushbullet, puush, small_hosts};
use sx_uploaders::destinations::image::{imageshack, imgur};
use sx_uploaders::destinations::text::pastebin;
use sx_uploaders::file_types::{
    file_name_without_extension, is_image_file_name, is_text_file_name, is_video_file_name,
};
use sx_uploaders::request::Cancelled;

/// Shown when Pushbullet is asked for its devices without an API key.
pub const NO_API_KEY_MESSAGE: &str = "API key is missing.";

/// Imgur's album listing reads up to this many pages (`$TS` default `maxPage`).
const ALBUM_PAGES: u32 = 10;
/// Imgur's album listing asks for this many albums per page (`$TS` default `perPage`).
const ALBUMS_PER_PAGE: usize = 100;

/// The fixed links of the pages and how to build them.
pub const LINKS: &[&str] = &[
    "imageshack-profile",
    "imageshack-images",
    "pastebin-register",
    "paste_ee-key",
    "s3-credentials",
    "s3-buckets",
    "s3-storage-classes",
];

/// The destination buttons over the uploaders document, the engine's HTTP client and the launcher.
pub struct HostActions {
    store: Arc<dyn UploadersStore>,
    services: Arc<UploadServices>,
    mega: Arc<DestinationActions>,
    launcher: Arc<dyn Launcher>,
}

/// The text member `key` of an object, empty when absent.
fn text_of(object: Option<&Object>, key: &str) -> String {
    object
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

/// The object stored under `member` of the document.
fn member<'a>(doc: &'a Value, name: &str) -> Option<&'a Object> {
    doc.as_object()?.get(name)?.as_object()
}

/// The OAuth account of `name` with the shipped client registration filling blanks (the folder and album calls may refresh it).
fn account_of(doc: &Value, name: &str) -> OAuth2Info {
    let stored = read_oauth2(doc, name);
    let registration = registration_for(name, Some(&stored.client_id), Some(&stored.client_secret));
    OAuth2Info {
        client_id: registration.client_id,
        client_secret: registration.client_secret,
        ..stored
    }
}

/// Whether the account holds an access token.
fn has_token(info: &OAuth2Info) -> bool {
    info.token.as_ref().is_some_and(|t| !t.access_token.is_empty())
}

/// The first error the requester collected, else `fallback`.
fn first_error(env: &Env<'_>, fallback: &str) -> String {
    env.requester
        .errors()
        .list()
        .first()
        .map_or_else(|| fallback.to_owned(), |e| e.text.clone())
}

/// The answer of a listing: the items in order.
fn listed(items: Vec<Folder>) -> ActionOutcome {
    ActionOutcome {
        items,
        ..ActionOutcome::ok()
    }
}

/// The upload path of `file_name` under the S3 settings (the object prefix as a name pattern, the extension dropped by kind).
///
/// Duplicates the private `amazon_s3::upload_path` of `libs/uploaders`, which the preview needs but the library does not export.
fn s3_upload_path(env: &Env<'_>, s: &amazon_s3::Settings, file_name: &str) -> String {
    let prefix = expand_folder_pattern(s.object_prefix.trim_matches('/'), now_i64(env));
    let mut name = file_name.to_owned();
    // The settings can drop the extension per kind of file
    if (s.remove_extension_image && is_image_file_name(&name))
        || (s.remove_extension_text && is_text_file_name(&name))
        || (s.remove_extension_video && is_video_file_name(&name))
    {
        name = file_name_without_extension(&name);
    }
    combine_url(&prefix, &name)
}

impl HostActions {
    /// The buttons over `store`, sending through `services`, MEGA through `mega` and opening links with `launcher`.
    pub fn new(
        store: Arc<dyn UploadersStore>,
        services: Arc<UploadServices>,
        mega: Arc<DestinationActions>,
        launcher: Arc<dyn Launcher>,
    ) -> Self {
        Self {
            store,
            services,
            mega,
            launcher,
        }
    }

    /// Writes `key` of the object `name` in the document and schedules the save.
    fn put_member(&self, name: &str, key: &str, value: Value) {
        let mut doc = self.store.get();
        // A document that is no object cannot hold members
        if let Some(root) = doc.as_object_mut() {
            let mut inner = member(&Value::Object(root.clone()), name)
                .cloned()
                .unwrap_or_default();
            inner.insert(key, value);
            root.insert(name, Value::Object(inner));
        }
        self.store.replace(doc);
        self.store.save_soon();
    }

    /// Writes the top-level member `name` and schedules the save.
    fn put(&self, name: &str, value: Value) {
        let mut doc = self.store.get();
        // A document that is no object cannot hold members
        if let Some(root) = doc.as_object_mut() {
            root.insert(name, value);
        }
        self.store.replace(doc);
        self.store.save_soon();
    }

    /// Logs in with the page's credentials and stores what the host returned (key, token or session).
    ///
    /// `email` and `password` are the credentials of puush and LobFile (not stored); `code` is the MEGA two-factor code.
    pub fn login(&self, page: &str, email: &str, password: &str, code: Option<&str>) -> ActionOutcome {
        // One login per page, each storing what its host returns
        match page {
            "mega" => self.mega.login_mega(code),
            "imageshack" => self.login_imageshack(),
            "pastebin" => self.login_pastebin(),
            "puush" => self.login_puush(email, password),
            "lobfile" => self.login_lobfile(email, password),
            _ => ActionOutcome::failed(LOGIN_FAILED_MESSAGE),
        }
    }

    /// ImageShack: the saved user name and password give the auth token.
    fn login_imageshack(&self) -> ActionOutcome {
        let token = self.services.with_env(&[], |env| {
            let doc = self.store.get();
            let account = member(&doc, "ImageShackSettings");
            // A refused login leaves the requester's first error as the text
            match imageshack::login(
                env.requester,
                &text_of(account, "Username"),
                &text_of(account, "Password"),
            ) {
                Ok(Some(token)) => Ok(token),
                Ok(None) => Err(first_error(env, LOGIN_FAILED_MESSAGE)),
                Err(Cancelled) => Err(LOGIN_FAILED_MESSAGE.to_owned()),
            }
        });
        // The token goes into the document, the failure text to the window
        match token {
            Ok(token) => {
                self.put_member("ImageShackSettings", "Auth_token", Value::String(token));
                ActionOutcome::ok()
            }
            Err(message) => ActionOutcome::failed(message),
        }
    }

    /// Pastebin: the saved user name and password give the user key.
    fn login_pastebin(&self) -> ActionOutcome {
        let key = self.services.with_env(&[], |env| {
            let doc = self.store.get();
            let account = member(&doc, "PastebinSettings");
            // A refused login leaves the requester's first error as the text
            match pastebin::login(
                env.requester,
                &env.keys.pastebin_key,
                &text_of(account, "Username"),
                &text_of(account, "Password"),
            ) {
                Ok(Some(key)) => Ok(key),
                Ok(None) => Err(first_error(env, LOGIN_FAILED_MESSAGE)),
                Err(Cancelled) => Err(LOGIN_FAILED_MESSAGE.to_owned()),
            }
        });
        // The user key goes into the document, the failure text to the window
        match key {
            Ok(key) => {
                self.put_member("PastebinSettings", "UserKey", Value::String(key));
                ActionOutcome::ok()
            }
            Err(message) => ActionOutcome::failed(message),
        }
    }

    /// puush: the typed e-mail and password give the API key ("Login failed" when puush answers without one).
    fn login_puush(&self, email: &str, password: &str) -> ActionOutcome {
        let key = self
            .services
            .with_env(&[], |env| puush::login(env, email, password));
        // A key goes into the document; no key is a failed login
        match key {
            Ok(Some(key)) if !key.is_empty() => {
                self.put("PuushAPIKey", Value::String(key));
                ActionOutcome::ok()
            }
            Ok(Some(_) | None) | Err(Cancelled) => ActionOutcome::failed(LOGIN_FAILED_MESSAGE),
        }
    }

    /// LobFile: the typed e-mail and password give the API key; the host's own refusal text is the failure.
    fn login_lobfile(&self, email: &str, password: &str) -> ActionOutcome {
        let fetched = self.services.with_env(&[], |env| {
            small_hosts::fetch_lobfile_api_key(env, email, password)
        });
        // A key goes into the document; a refusal brings its own text
        match fetched {
            Ok(small_hosts::KeyFetch::Key(key)) => {
                self.put_member("LithiioSettings", "UserAPIKey", Value::String(key));
                ActionOutcome::ok()
            }
            Ok(small_hosts::KeyFetch::Refused(text)) if !text.is_empty() => ActionOutcome::failed(text),
            Ok(small_hosts::KeyFetch::Refused(_) | small_hosts::KeyFetch::Missing) | Err(Cancelled) => {
                ActionOutcome::failed(LOGIN_FAILED_MESSAGE)
            }
        }
    }

    /// The remote items of a page: folders under `parent_id` (OneDrive, Box, MEGA) or the account's albums and devices (stored as
    /// the original does).
    pub fn list(&self, page: &str, parent_id: &str) -> ActionOutcome {
        // One listing per page
        match page {
            "imgur" => self.list_imgur(),
            "pushbullet" => self.list_pushbullet(),
            "onedrive" => self.list_onedrive(parent_id),
            "box" => self.list_box(parent_id),
            "mega" => self.mega.list_mega(parent_id),
            _ => ActionOutcome::failed(LOGIN_FAILED_MESSAGE),
        }
    }

    /// The Imgur albums of the connected account, stored in `ImgurAlbumList`.
    fn list_imgur(&self) -> ActionOutcome {
        let albums = self.services.with_env(&[], |env| {
            let account = account_of(&self.store.get(), "ImgurOAuth2Info");
            // The listing needs the account
            if !has_token(&account) {
                return Err(NO_ACCOUNT_MESSAGE.to_owned());
            }
            // A failed listing leaves the requester's first error as the text
            match imgur::get_albums(env.requester, &account, ALBUM_PAGES, ALBUMS_PER_PAGE) {
                Ok(Some(albums)) => Ok(albums),
                Ok(None) => Err(first_error(env, LOGIN_FAILED_MESSAGE)),
                Err(Cancelled) => Err(LOGIN_FAILED_MESSAGE.to_owned()),
            }
        });
        // A failed listing ends here with its text
        let albums = match albums {
            Ok(albums) => albums,
            // The failure text goes to the window
            Err(message) => return ActionOutcome::failed(message),
        };
        let items = albums
            .iter()
            .map(|a| {
                let id = a
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let title = a.get("title").and_then(serde_json::Value::as_str).unwrap_or("");
                // An album without a title is named by its id
                let name = if title.is_empty() {
                    id.clone()
                } else {
                    title.to_owned()
                };
                Folder { name, id }
            })
            .collect();
        // The albums go into the document as the list the settings keep (an unreadable text keeps the old list)
        if let Ok(list) = read_json(&serde_json::Value::Array(albums).to_string()) {
            self.put("ImgurAlbumList", list);
        }
        listed(items)
    }

    /// The Pushbullet devices of the API key, stored in `PushbulletSettings.DeviceList`.
    fn list_pushbullet(&self) -> ActionOutcome {
        let devices = self.services.with_env(&[], |env| {
            let doc = self.store.get();
            // The API key is needed to ask for the devices
            if text_of(member(&doc, "PushbulletSettings"), "UserAPIKey").is_empty() {
                return Err(NO_API_KEY_MESSAGE.to_owned());
            }
            // A failed listing leaves the requester's first error as the text
            pushbullet::devices(env).map_err(|Cancelled| first_error(env, LOGIN_FAILED_MESSAGE))
        });
        // A failed listing ends here with its text
        let devices = match devices {
            Ok(devices) => devices,
            // The failure text goes to the window
            Err(message) => return ActionOutcome::failed(message),
        };
        let list = devices
            .iter()
            .map(|d| {
                let mut item = Object::new();
                item.insert("Key", Value::String(d.key.clone()));
                item.insert("Name", Value::String(d.name.clone()));
                Value::Object(item)
            })
            .collect();
        let doc = self.store.get();
        let selected = member(&doc, "PushbulletSettings")
            .and_then(|o| o.get("SelectedDevice"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        // The selected index stays when it still points into the new list, else the first device
        let keep = selected >= 0.0 && (selected as usize) < devices.len();
        // The list and the index are stored together
        self.put_member("PushbulletSettings", "DeviceList", Value::Array(list));
        // The kept index, else the first device
        let index = if keep { selected as i64 } else { 0 };
        self.put_member(
            "PushbulletSettings",
            "SelectedDevice",
            Value::Number(Number::from_i64(index)),
        );
        listed(
            devices
                .into_iter()
                .map(|d| Folder {
                    id: d.key,
                    name: d.name,
                })
                .collect(),
        )
    }

    /// The sub-folders of a OneDrive folder.
    fn list_onedrive(&self, parent_id: &str) -> ActionOutcome {
        let folders = self.services.with_env(&[], |env| {
            let account = account_of(&self.store.get(), "OneDriveV2OAuth2Info");
            // The browser needs the account
            if !has_token(&account) {
                return Err(NO_ACCOUNT_MESSAGE.to_owned());
            }
            // No usable account or a failed request leaves the requester's first error as the text
            match onedrive::folders(env.requester, &account, parent_id, now_i64(env)) {
                Ok(Some(folders)) => Ok(folders),
                Ok(None) => Err(first_error(env, NO_ACCOUNT_MESSAGE)),
                Err(Cancelled) => Err(LOGIN_FAILED_MESSAGE.to_owned()),
            }
        });
        // The folders as id and name
        match folders {
            Ok(folders) => listed(
                folders
                    .into_iter()
                    .map(|(id, name)| Folder { id, name })
                    .collect(),
            ),
            Err(message) => ActionOutcome::failed(message),
        }
    }

    /// The sub-folders of a Box folder (Box names its root "0"; only folders are offered).
    fn list_box(&self, parent_id: &str) -> ActionOutcome {
        let answer = self.services.with_env(&[], |env| {
            let account = account_of(&self.store.get(), "BoxOAuth2Info");
            // The browser needs the account
            if !has_token(&account) {
                return Err(NO_ACCOUNT_MESSAGE.to_owned());
            }
            // Box names its root folder "0"
            let folder = if parent_id.is_empty() { "0" } else { parent_id };
            // No usable account or a failed request leaves the requester's first error as the text
            match box_com::folder_items(env.requester, &account, folder, now_i64(env)) {
                Ok(Some(items)) => Ok(items),
                Ok(None) => Err(first_error(env, NO_ACCOUNT_MESSAGE)),
                Err(Cancelled) => Err(LOGIN_FAILED_MESSAGE.to_owned()),
            }
        });
        // A failed listing ends here with its text
        let items = match answer {
            Ok(items) => items,
            // The failure text goes to the window
            Err(message) => return ActionOutcome::failed(message),
        };
        let text = |e: &serde_json::Value, key: &str| {
            e.get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        listed(
            items
                .get("entries")
                .and_then(serde_json::Value::as_array)
                .map(|entries| {
                    entries
                        .iter()
                        // Only folders are offered
                        .filter(|e| text(e, "type") == "folder")
                        .map(|e| Folder {
                            id: text(e, "id"),
                            name: text(e, "name"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        )
    }

    /// Picks a loaded Imgur album or Pushbullet device by id; false for an id that is not in the loaded list.
    pub fn select(&self, page: &str, id: &str) -> bool {
        let doc = self.store.get();
        // Imgur keeps the whole album; Pushbullet keeps the device's position in its list
        match page {
            "imgur" => {
                let album = doc
                    .as_object()
                    .and_then(|o| o.get("ImgurAlbumList"))
                    .and_then(Value::as_array)
                    .and_then(|list| list.iter().find(|a| text_of(a.as_object(), "id") == id).cloned());
                // An album that is not in the loaded list cannot be picked
                let Some(album) = album else {
                    return false;
                };
                self.put("ImgurSelectedAlbum", album);
                true
            }
            "pushbullet" => {
                let index = member(&doc, "PushbulletSettings")
                    .and_then(|o| o.get("DeviceList"))
                    .and_then(Value::as_array)
                    .and_then(|list| list.iter().position(|d| text_of(d.as_object(), "Key") == id));
                // A device that is not in the loaded list cannot be picked
                let Some(index) = index else {
                    return false;
                };
                self.put_member(
                    "PushbulletSettings",
                    "SelectedDevice",
                    Value::Number(Number::from_i64(i64::try_from(index).unwrap_or(0))),
                );
                true
            }
            _ => false,
        }
    }

    /// The address an upload of `example.png` would get with the current Amazon S3 settings (Original: `GetPreviewURL`).
    pub fn s3_preview_url(&self) -> String {
        self.services.with_env(&[], |env| {
            let settings = amazon_s3::settings(env.config);
            amazon_s3::generate_url(&settings, &s3_upload_path(env, &settings, "example.png"))
        })
    }

    /// The address of one of the fixed links of the pages; `None` for a name that is not one of them.
    pub fn link_url(&self, link: &str) -> Option<String> {
        // One address per fixed link
        match link {
            "imageshack-profile" => {
                let doc = self.store.get();
                let user = text_of(member(&doc, "ImageShackSettings"), "Username");
                Some(format!(
                    "https://imageshack.com/user/{}",
                    sx_http_codec::url_encoding::url_encode(&user, true)
                ))
            }
            "imageshack-images" => Some("https://imageshack.com/my/images".to_owned()),
            "pastebin-register" => Some("https://pastebin.com/signup".to_owned()),
            // Original: `UploaderConfigurationClient.GetPasteEeAuthorizationURL`
            "paste_ee-key" => Some(format!(
                "https://paste.ee/account/api/authorize/{}",
                self.services
                    .with_env(&[], |env| env.keys.paste_ee_application_key.clone())
            )),
            "s3-credentials" => {
                Some("https://console.aws.amazon.com/iam/home?#security_credential".to_owned())
            }
            "s3-buckets" => Some("https://console.aws.amazon.com/s3/home".to_owned()),
            "s3-storage-classes" => Some("https://aws.amazon.com/s3/storage-classes/".to_owned()),
            _ => None,
        }
    }

    /// Opens one of the fixed links in the browser; false for an unknown link or a launcher that refused.
    pub fn open_link(&self, link: &str) -> bool {
        // Only the fixed links open; anything else is refused
        let Some(url) = self.link_url(link) else {
            return false;
        };
        self.launcher.open_url(&url).is_ok()
    }
}
