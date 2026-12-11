//! The cards and controls of a destination settings page (S-DEST-01): the page specs of `pages` reflected over the
//! `UploadersConfig` schema, as the original's `DestinationSettingsPageBuilder` does.
//!
//! Ported from: `$TS destination-pages.ts` (`destinationCards`, `fieldControls`, `formatMemberLabel`). The model is pure data:
//! the window draws it and the rules of what each card holds live here, not in the drawing code.

use crate::pages::PageSpec;
use sx_config::{Field, Ty, class, enum_def};

/// One option of a combo: the stored value and its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The stored enum member.
    pub value: String,
    /// The formatted member name.
    pub label: String,
}

/// What a control edits and how it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind {
    /// A check box over a bool.
    Check,
    /// A text box; a secret one shows the "stored securely" placeholder.
    Text {
        /// The member is a secret (kept out of the file, shown masked).
        secret: bool,
    },
    /// A numeric box from 0 to `max`.
    Number {
        /// The largest value (ports are 16-bit).
        max: f64,
    },
    /// A combo over an enum.
    Select {
        /// The enum members.
        options: Vec<Choice>,
    },
    /// The account card of an OAuth member (status, authorization steps, Disconnect).
    Account {
        /// OAuth 1 (verification code) instead of OAuth 2.
        oauth1: bool,
    },
    /// A list of objects with Add / Duplicate / Remove and the details of the selected one.
    ObjectList {
        /// The class of one item.
        class: &'static str,
    },
    /// A picked remote folder (or drive): its name and a reset; OneDrive, Box and MEGA also browse.
    SelectedFolder {
        /// The class of the stored folder.
        class: &'static str,
    },
    /// A list of strings, one per line.
    StringList,
    /// The page readiness line ("Ready to upload" / "Not configured yet").
    Status,
    /// The service-specific card of the page (logins, pickers, S3 presets).
    Service,
    /// A fixed note.
    Note,
    /// A button that runs a page command.
    Action {
        /// The page command (`open-remote-storage`).
        command: &'static str,
        /// Enabled only while the page is ready.
        ready_only: bool,
    },
}

/// One control of a card.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// Page and path with every non-alphanumeric run replaced by a dash; the base of the widget ids.
    pub id: String,
    /// The formatted member name.
    pub label: String,
    /// The member path in `UploadersConfig` (file spelling, nested members joined by `.`).
    pub path: Option<String>,
    /// What it edits.
    pub kind: ControlKind,
}

/// The heading of a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heading {
    /// A fixed heading, by its translation key.
    Key(&'static str),
    /// A heading made from a member name (a nested object's card).
    Text(String),
}

/// One card of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Page id and role (`imgur-account`); the base of the card's widget id.
    pub id: String,
    /// The heading.
    pub heading: Heading,
    /// The controls in order.
    pub controls: Vec<Control>,
}

/// The largest integer the original's numeric boxes take.
const INT_MAX: f64 = 2_147_483_647.0;

/// The member-name prefix removed from the labels of a page (`DropboxUploadPath` gives "Upload path").
fn strip_of(page_id: &str) -> Option<&'static str> {
    // One prefix per page that has one (the table of `$TS DESTINATION_PAGE_SPECS`)
    match page_id {
        "imgur" => Some("imgur"),
        "chevereto" => Some("chevereto"),
        "vgyme" => Some("vgyme"),
        "paste_ee" => Some("paste_ee"),
        "gist" => Some("gist"),
        "upaste" => Some("upaste"),
        "hastebin" => Some("hastebin"),
        "onetimesecret" => Some("oneTimeSecret"),
        "pastie" => Some("pastie"),
        "dropbox" => Some("dropbox"),
        "onedrive" => Some("oneDrive"),
        "googledrive" => Some("googleDrive"),
        "puush" => Some("puush"),
        "box" => Some("box"),
        "mega" => Some("mega"),
        "googlecloudstorage" => Some("googleCloudStorage"),
        "azurestorage" => Some("azureStorage"),
        "b2" => Some("b2"),
        "owncloud" => Some("ownCloud"),
        "immich" => Some("immich"),
        "mediafire" => Some("mediaFire"),
        "sendspace" => Some("sendSpace"),
        "hostr" => Some("localhostr"),
        "seafile" => Some("seafile"),
        "sul" => Some("sul"),
        "streamable" => Some("streamable"),
        "youtube" => Some("youTube"),
        "email" => Some("email"),
        "bitly" => Some("bitly"),
        "yourls" => Some("yourls"),
        "polr" => Some("polr"),
        "firebase" => Some("firebase"),
        "zerowidth" => Some("zeroWidthShortener"),
        _ => None,
    }
}

/// "UploadPath" gives "Upload path", "APIKey" gives "API key", "UseGIFV" gives "Use GIFV": the original's formatted member name.
pub fn format_member_label(key: &str, strip: Option<&str>) -> String {
    // The prefix goes only when the key is longer than it
    let stripped = match strip {
        Some(prefix)
            if key.len() > prefix.len()
                && key
                    .get(..prefix.len())
                    .is_some_and(|head| head.eq_ignore_ascii_case(prefix)) =>
        {
            key.get(prefix.len()..).unwrap_or(key)
        }
        _ => key,
    };
    let chars: Vec<char> = stripped.chars().collect();
    let mut spaced = String::new();
    // Walk the characters, adding a space at each word boundary
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).and_then(|j| chars.get(j)).copied();
        let after = chars.get(i + 1).copied();
        // A capital after a lower-case letter or digit starts a word ("UploadPath")
        let after_lower =
            c.is_ascii_uppercase() && before.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        // The last capital of an acronym followed by a lower-case letter starts a word ("API|Key")
        let acronym_end = c.is_ascii_uppercase()
            && before.is_some_and(|b| b.is_ascii_uppercase())
            && after.is_some_and(|a| a.is_ascii_lowercase());
        // Underscores become spaces
        if c == '_' {
            spaced.push(' ');
            continue;
        }
        // A boundary adds the space before the capital
        if after_lower || acronym_end {
            spaced.push(' ');
        }
        spaced.push(c);
    }
    // Acronyms stay as they are; other words go lower case; the label starts with a capital
    let sentence = spaced
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(|w| {
            // A word of two or more capitals is an acronym
            if w.chars().count() > 1 && w == w.to_uppercase() {
                w.to_owned()
            } else {
                w.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut letters = sentence.chars();
    // An empty label stays empty
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The options of an enum: each member with its formatted name.
fn options_of(name: &str) -> Vec<Choice> {
    // An unknown enum has no options
    let Some(def) = enum_def(name) else {
        return Vec::new();
    };
    def.members
        .iter()
        .map(|m| Choice {
            value: (*m).to_owned(),
            label: format_member_label(m, None),
        })
        .collect()
}

/// The id base of a control: page and path with every non-alphanumeric run replaced by a dash.
fn control_id(page_id: &str, path: &str) -> String {
    let mut id = String::from(page_id);
    let mut gap = true;
    // Each run of other characters becomes one dash
    for c in path.chars() {
        // Letters and digits stay, anything else is a separator
        if c.is_ascii_alphanumeric() {
            // A pending separator is written before the next letter
            if gap {
                id.push('-');
                gap = false;
            }
            id.push(c);
        } else {
            gap = true;
        }
    }
    id
}

/// Controls and nested-object cards one field contributes.
#[derive(Default)]
struct Reflected {
    controls: Vec<Control>,
    cards: Vec<Card>,
}

/// What the reflection carries down the members.
struct Walk<'a> {
    page_id: &'a str,
    strip: Option<&'a str>,
}

/// The controls (and nested cards) of one schema field.
fn field_controls(walk: &Walk<'_>, field: &Field, parent: &str, depth: usize) -> Reflected {
    // A top-level member's path is its key; a nested one is joined to its parent's path
    let path = if parent.is_empty() {
        field.key.to_owned()
    } else {
        format!("{parent}.{}", field.key)
    };
    // Only the top level loses the page's prefix
    let strip = if depth == 0 { walk.strip } else { None };
    let label = format_member_label(field.key, strip);
    let id = control_id(walk.page_id, &path);
    let one = |kind: ControlKind| Reflected {
        controls: vec![Control {
            id: id.clone(),
            label: label.clone(),
            path: Some(path.clone()),
            kind,
        }],
        cards: Vec::new(),
    };
    // One rule per kind of member, as the original's reflection
    match field.ty {
        Ty::Bool => one(ControlKind::Check),
        Ty::Str => one(ControlKind::Text { secret: field.secret }),
        // Ports are 16-bit; every other number may be as large as the original's numeric box allows
        Ty::Int | Ty::Float => one(ControlKind::Number {
            // A key ending in "port" is a network port
            max: if field.key.to_ascii_lowercase().ends_with("port") {
                65_535.0
            } else {
                INT_MAX
            },
        }),
        Ty::Enum(name) => one(ControlKind::Select {
            options: options_of(name),
        }),
        Ty::List(inner) => list_controls(*inner, one),
        Ty::Object(name) => object_controls(walk, name, (&id, &label, &path), depth),
        // Flag sets, dictionaries and opaque values have no editor in the original's pages either
        Ty::Flags(_) | Ty::Dict(_) | Ty::Opaque => Reflected::default(),
    }
}

/// A list member: objects get the list editor, strings the string list, anything else nothing.
fn list_controls(inner: Ty, one: impl FnOnce(ControlKind) -> Reflected) -> Reflected {
    // One editor per item type
    match inner {
        Ty::Object(name) => one(ControlKind::ObjectList { class: name }),
        Ty::Str => one(ControlKind::StringList),
        Ty::Bool
        | Ty::Int
        | Ty::Float
        | Ty::Enum(_)
        | Ty::Flags(_)
        | Ty::List(_)
        | Ty::Dict(_)
        | Ty::Opaque => Reflected::default(),
    }
}

/// An object member: an account, a picked folder, or a nested card of its own fields.
fn object_controls(walk: &Walk<'_>, name: &'static str, own: (&str, &str, &str), depth: usize) -> Reflected {
    let (id, label, path) = own;
    let single = |kind: ControlKind| Reflected {
        controls: vec![Control {
            id: id.to_owned(),
            label: label.to_owned(),
            path: Some(path.to_owned()),
            kind,
        }],
        cards: Vec::new(),
    };
    // Tokens belong to the account card, which only reports the state and offers Disconnect
    match name {
        "OAuth2Info" => return single(ControlKind::Account { oauth1: false }),
        "OAuthInfo" => return single(ControlKind::Account { oauth1: true }),
        // Profiles are filled by the login and shown in the account status
        "OAuthUserInfo" | "PhotobucketAccountInfo" => return Reflected::default(),
        // A picked remote folder or album: shown with a reset button
        "OneDriveFileInfo"
        | "BoxFileEntry"
        | "MegaFolderInfo"
        | "GoogleDriveSharedDrive"
        | "ImgurAlbumData" => {
            // The folder editor replaces the object's own fields
            return single(ControlKind::SelectedFolder { class: name });
        }
        _ => {}
    }
    // An unknown class or one nested too deep has nothing to edit
    let Some(schema) = class(name).filter(|_| depth < 2) else {
        return Reflected::default();
    };
    let mut controls = Vec::new();
    let mut cards = Vec::new();
    // The object becomes its own card ("Edit {0}" for complex values in the original); deeper cards follow it
    for field in schema.fields {
        let nested = field_controls(walk, field, path, depth + 1);
        controls.extend(nested.controls);
        cards.extend(nested.cards);
    }
    let mut all = vec![Card {
        id: id.to_owned(),
        heading: Heading::Text(label.to_owned()),
        controls,
    }];
    all.extend(cards);
    Reflected {
        controls: Vec::new(),
        cards: all,
    }
}

/// The controls of one settings class with paths relative to an instance (the list editor edits one item at a time).
pub fn class_field_controls(cls: &str, page_id: &str) -> Vec<Control> {
    // An unknown class has no fields
    let Some(schema) = class(cls) else {
        return Vec::new();
    };
    let walk = Walk { page_id, strip: None };
    schema
        .fields
        .iter()
        .flat_map(|f| field_controls(&walk, f, "", 1).controls)
        .collect()
}

/// The members a service card edits instead of the reflected controls (the original's pages do not show them as fields either).
const SERVICE_COVERED: &[&str] = &[
    "ImgurAlbumList",
    "ImgurSelectedAlbum",
    "PushbulletSettings.DeviceList",
    "PushbulletSettings.SelectedDevice",
];

/// Whether a reflected control stays on the page (not covered by the page's service card).
fn is_reflected(control: &Control) -> bool {
    control
        .path
        .as_deref()
        .is_none_or(|p| !SERVICE_COVERED.contains(&p))
}

/// The heading of the service card of a page, `None` for pages without one.
fn service_heading(page_id: &str) -> Option<&'static str> {
    // The pages that have service-specific buttons
    match page_id {
        "imgur" => Some("dest-card-albums"),
        "imageshack" | "pastebin" | "paste_ee" | "mega" => Some("dest-card-account"),
        "puush" => Some("dest-card-puush"),
        "lobfile" => Some("dest-card-lobfile"),
        "pushbullet" => Some("dest-card-devices"),
        "amazons3" => Some("dest-card-s3"),
        _ => None,
    }
}

/// A card with one fixed heading.
fn card_of(page_id: &str, role: &str, heading: &'static str, controls: Vec<Control>) -> Card {
    Card {
        id: format!("{page_id}-{role}"),
        heading: Heading::Key(heading),
        controls,
    }
}

/// A control that edits no member.
fn bare(id: String, label: &str, kind: ControlKind) -> Control {
    Control {
        id,
        label: label.to_owned(),
        path: None,
        kind,
    }
}

/// The cards of one destination page, in the original's order: status, account, service card, settings (lists and picked
/// folders stay in it), the nested classes' cards, and for FTP and Amazon S3 the Remote Storage Browser button.
pub fn page_cards(spec: &PageSpec) -> Vec<Card> {
    let walk = Walk {
        page_id: spec.id,
        strip: strip_of(spec.id),
    };
    let mut controls: Vec<Control> = Vec::new();
    let mut nested: Vec<Card> = Vec::new();
    // Reflect every member the page lists; one the schema does not know contributes nothing
    for member in spec.members {
        // The member's schema field, when the schema has it
        let Some(field) = class("UploadersConfig").and_then(|c| c.fields.iter().find(|f| f.key == *member))
        else {
            // Not a schema member: nothing to show
            continue;
        };
        let reflected = field_controls(&walk, field, "", 0);
        controls.extend(reflected.controls.into_iter().filter(is_reflected));
        // Members a service card edits leave the nested cards too
        for mut card in reflected.cards {
            card.controls.retain(is_reflected);
            nested.push(card);
        }
    }
    let status = bare(format!("{}-status", spec.id), "Status", ControlKind::Status);
    let mut cards = vec![card_of(spec.id, "status", "dest-card-status", vec![status])];
    let (accounts, rest): (Vec<Control>, Vec<Control>) = controls
        .into_iter()
        .partition(|c| matches!(c.kind, ControlKind::Account { .. }));
    // Account card first (the original's order)
    if !accounts.is_empty() {
        cards.push(card_of(spec.id, "account", "dest-card-account", accounts));
    }
    // The service card follows the account (logins, album and device pickers, S3 links)
    if let Some(heading) = service_heading(spec.id) {
        let control = bare(format!("{}-service", spec.id), heading, ControlKind::Service);
        cards.push(card_of(spec.id, "service", heading, vec![control]));
    }
    // The settings card holds the remaining members, then the nested classes' cards follow
    if !rest.is_empty() {
        cards.push(card_of(spec.id, "settings", "dest-card-settings", rest));
    }
    cards.extend(nested);
    // FTP and Amazon S3 pages end with the browser button, usable once the account is valid (design S-DEST-01 item 6)
    if spec.id == "ftp" || spec.id == "amazons3" {
        let button = bare(
            format!("{}-browser", spec.id),
            "Remote Storage Browser...",
            ControlKind::Action {
                command: "open-remote-storage",
                ready_only: true,
            },
        );
        cards.push(card_of(spec.id, "browser", "dest-card-remote", vec![button]));
    }
    // A page with nothing to configure says so (design: "does not require additional configuration")
    if cards.len() == 1 {
        let note = bare(format!("{}-none", spec.id), "none", ControlKind::Note);
        cards.push(card_of(spec.id, "settings", "dest-card-settings", vec![note]));
    }
    cards
}
