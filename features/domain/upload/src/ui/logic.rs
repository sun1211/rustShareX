//! The decisions of the destination settings window, kept out of the drawing code: which pages the tree shows, which texts a
//! status line takes, when a button is enabled, what a list row is called and how a picked folder is stored.
//!
//! Original: `DestinationSettingsViewModel` / `DestinationSettingsAccounts`. Ported from: `$TS destination-settings.tsx`, `editors.tsx`
//! and `service-cards.tsx`.

use crate::mega::Folder;
use crate::page_model::Heading;
use crate::pages::{CATEGORIES, PAGES};
use crate::providers::Flavour;
use serde_json::{Value, json};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Palette;
use sx_ui_kit::widgets::{TextKind, TreeNode};

/// The accounts whose tokens can be refreshed (the others keep a token that does not expire, Original: `IOAuth2Basic`).
const REFRESHABLE: &[&str] = &[
    "ImgurOAuth2Info",
    "BoxOAuth2Info",
    "OneDriveV2OAuth2Info",
    "GoogleDriveOAuth2Info",
    "YouTubeOAuth2Info",
    "GoogleCloudStorageOAuth2Info",
];

/// The widget id of a part of the window: `s-dest-<parts…>`.
pub fn wid(parts: &[&str]) -> String {
    let mut all = vec!["dest"];
    all.extend_from_slice(parts);
    a11y::make_id(&all)
}

/// The widget id of a part of a control: `s-dest-<roles…>-<control id words…>` (the control id's dashes separate its words).
pub fn cid(roles: &[&str], id: &str) -> String {
    let mut parts = vec!["dest"];
    parts.extend_from_slice(roles);
    parts.extend(id.split('-'));
    a11y::make_id(&parts)
}

/// The tree of the window: the four categories with their pages as children. While `page` is a category's first page, the
/// category is current too (`$TS` `isCurrent` with `DESTINATION_REDIRECTS`).
pub fn nav_nodes(i18n: &I18n, page: &str) -> Vec<TreeNode> {
    // One parent per category, its pages as leaves
    CATEGORIES
        .iter()
        .map(|c| {
            let pages = PAGES
                .iter()
                .filter(|p| p.category == c.id)
                .map(|p| TreeNode {
                    // A destination is a dot in the tree (`$TS` page icon "dot")
                    icon: Some(Icon::Dot),
                    ..TreeNode::leaf(&node_id(p.id), p.title)
                })
                .collect();
            let mut node = TreeNode::parent(&node_id(c.id), &i18n.tr(category_key(c.id)), pages);
            node.icon = Some(category_icon(c.icon));
            node.current = crate::pages::first_page_of(c.id).is_some_and(|first| first.id == page);
            node
        })
        .collect()
}

/// The text of a card heading.
pub fn heading_text(i18n: &I18n, heading: &Heading) -> String {
    // A fixed heading is translated, a nested object's heading is its member name
    match heading {
        Heading::Key(key) => i18n.tr(key),
        Heading::Text(text) => text.clone(),
    }
}

/// The value at a dotted member path of the config.
pub fn read_at<'a>(config: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(config, |value, part| value.get(part))
}

/// The text a field box starts with: a stored secret shows an empty box (its hint says it is stored).
pub fn shown_text(stored: &str, secret: bool) -> String {
    // A secret is never echoed, not even its mask
    if secret { String::new() } else { stored.to_owned() }
}

/// The text of a draft: the typed text while the stored one is unchanged, else the stored one.
pub fn draft_text(draft: Option<(String, String)>, base: &str) -> String {
    // A draft belongs to the stored text it was typed over
    match draft {
        Some((was, typed)) if was == base => typed,
        Some(_) | None => base.to_owned(),
    }
}

/// The widget id of a tree node (a category or a page).
pub fn node_id(id: &str) -> String {
    wid(&["nav", id])
}

/// The page or category id a tree node id stands for.
pub fn id_of_node(node: &str) -> Option<&'static str> {
    // Pages first, then categories
    PAGES
        .iter()
        .map(|p| p.id)
        .chain(CATEGORIES.iter().map(|c| c.id))
        .find(|id| node_id(id) == node)
}

/// The page a tree click selects: a category selects its first page, a page itself.
pub fn page_of_node(node: &str) -> Option<&'static str> {
    let id = id_of_node(node)?;
    // A category resolves to its first page
    match crate::pages::first_page_of(id) {
        Some(first) => Some(first.id),
        None => Some(id),
    }
}

/// The translation key of a category title.
pub fn category_key(id: &str) -> &'static str {
    // One key per category
    match id {
        "image-uploaders" => "dest-cat-image-uploaders",
        "text-uploaders" => "dest-cat-text-uploaders",
        "file-uploaders" => "dest-cat-file-uploaders",
        _ => "dest-cat-url-shorteners",
    }
}

/// The glyph of a category.
pub fn category_icon(icon: &str) -> Icon {
    // One glyph per design name
    match icon {
        "image" => Icon::Image,
        "file-text" => Icon::FileText,
        "file-up" => Icon::FileUp,
        _ => Icon::Link2,
    }
}

/// The glyph of a card by its heading key.
pub fn card_icon(heading: &str) -> Option<Icon> {
    // The cards the design gives an icon
    match heading {
        "dest-card-account" => Some(Icon::UserRound),
        "dest-card-albums" => Some(Icon::Images),
        "dest-card-settings" => Some(Icon::SlidersHorizontal),
        "dest-card-puush" | "dest-card-lobfile" => Some(Icon::UserRound),
        "dest-card-devices" => Some(Icon::KeyRound),
        _ => None,
    }
}

/// The text of the page readiness line.
pub fn status_key(ready: bool) -> &'static str {
    // Ready or not
    if ready {
        "dest-status-ready"
    } else {
        "dest-status-not-ready"
    }
}

/// The text of an account's state.
pub fn account_key(connected: bool) -> &'static str {
    // Connected or not
    if connected {
        "dest-account-connected"
    } else {
        "dest-account-not-configured"
    }
}

/// The text of a login state (ImageShack, Pastebin, MEGA).
pub fn login_key(logged_in: bool) -> &'static str {
    // Logged in or not
    if logged_in {
        "dest-service-logged-in"
    } else {
        "dest-service-not-logged-in"
    }
}

/// The label of the code box of an account flavour.
pub fn code_label_key(flavour: Flavour) -> &'static str {
    // PIN, verifier or code
    match flavour {
        Flavour::Pin => "dest-account-pin",
        Flavour::Oauth1 => "dest-account-verification",
        Flavour::Code | Flavour::PkceCode | Flavour::Loopback => "dest-account-code",
    }
}

/// Whether the flavour has the paste-a-code steps (the browser flow of Google has none).
pub fn has_code_box(flavour: Flavour) -> bool {
    // Only the loopback flow skips the code box
    !matches!(flavour, Flavour::Loopback)
}

/// Whether the account's token can be refreshed.
pub fn is_refreshable(member: &str) -> bool {
    REFRESHABLE.contains(&member)
}

/// The flavour the card draws for a member (a code flow until the lookup says otherwise).
pub fn flavour_for(member: &str) -> Flavour {
    crate::providers::flavour_of(member).unwrap_or(Flavour::Code)
}

/// A text member of a JSON object, empty when absent.
pub fn text_at<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Whether a (masked) secret or text member is set.
pub fn is_set(value: &Value, key: &str) -> bool {
    !text_at(value, key).is_empty()
}

/// Whether both credentials are filled in (Original: Log in stays disabled until they are).
pub fn is_complete(user: &str, password: &str) -> bool {
    !user.trim().is_empty() && !password.is_empty()
}

/// What a list row shows: the item's `Name`, else its `Host`, else its position (`#<position>`, 1-based).
///
/// Original: `FTPAccount` / `LocalhostAccount` save PascalCase `Name` and `Host` (`libs/config/src/generated.rs`).
/// Deviates from $TS `itemLabel` (`editors.tsx`), which reads lowercase keys the saved file never has, so it always
/// showed `#n` (owner decision, labelled deviation).
pub fn item_label(item: &Value, index: usize) -> String {
    // The first non-empty of the original's keys wins; with none, the 1-based position
    ["Name", "Host"]
        .iter()
        .map(|k| text_at(item, k))
        .find(|t| !t.is_empty())
        .map_or_else(|| format!("#{}", index + 1), str::to_owned)
}

/// The selected position of a list, kept inside it.
pub fn clamp_selected(selected: usize, len: usize) -> Option<usize> {
    // An empty list has no selection
    len.checked_sub(1).map(|last| selected.min(last))
}

/// The name of the picked folder (several classes name it differently), `None` when none was picked.
pub fn folder_name(folder: &Value) -> Option<&str> {
    ["name", "title", "Name"]
        .iter()
        .map(|k| text_at(folder, k))
        .find(|t| !t.is_empty())
}

/// What a picked folder is stored as: Box entries carry their type, MEGA names its keys `ID` and `Name`.
pub fn stored_folder(class: &str, folder: &Folder) -> Value {
    // One shape per class
    match class {
        "BoxFileEntry" => json!({ "type": "folder", "id": folder.id, "name": folder.name }),
        "MegaFolderInfo" => json!({ "ID": folder.id, "Name": folder.name }),
        _ => json!({ "id": folder.id, "name": folder.name }),
    }
}

/// The browsable service of a picked-folder class (OneDrive, Box and MEGA browse; the others only show and reset).
pub fn browsable(class: &str) -> Option<&'static str> {
    // The classes of the three browsable services
    match class {
        "OneDriveFileInfo" => Some("onedrive"),
        "BoxFileEntry" => Some("box"),
        "MegaFolderInfo" => Some("mega"),
        _ => None,
    }
}

/// The browser's status line: "select Refresh", "no folders" or the count; `None` while a failure is shown instead.
pub fn browser_status(items: Option<&[Folder]>, message: &str) -> Option<(&'static str, Option<usize>)> {
    // A failed listing is shown by the caller as its message
    if !message.is_empty() {
        return None;
    }
    // Nothing loaded yet, nothing in the folder, or a count
    Some(match items {
        None => ("dest-folder-select-refresh", None),
        Some([]) => ("dest-folder-no-children", None),
        Some(list) => ("dest-folder-count", Some(list.len())),
    })
}

/// The albums or devices of a picker as id and name.
pub fn picker_items(list: &Value, id_key: &str, name_key: &str) -> Vec<Folder> {
    list.as_array()
        .map(|items| {
            items
                .iter()
                .map(|i| {
                    let id = text_at(i, id_key).to_owned();
                    let name = text_at(i, name_key);
                    // An item without a name is shown by its id
                    let name = if name.is_empty() {
                        id.clone()
                    } else {
                        name.to_owned()
                    };
                    Folder { id, name }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The index of the endpoint preset whose endpoint is the current one (`None` for a custom endpoint).
pub fn preset_of(endpoint: &str) -> Option<usize> {
    sx_uploaders::destinations::cloud::amazon_s3::ENDPOINTS
        .iter()
        .position(|e| e.endpoint == endpoint)
}

/// The selected position inside the options of the S3 preset combo: 0 is "Custom", the presets follow.
pub fn preset_slot(endpoint: &str) -> usize {
    preset_of(endpoint).map_or(0, |i| i + 1)
}

/// The text of a picker's status line.
pub enum PickerText {
    /// The account or the key is missing: its translation key.
    Blocked(&'static str),
    /// The last failure.
    Failed(String),
    /// Nothing loaded: its translation key.
    Empty(&'static str),
    /// The count: its translation key.
    Count(&'static str, usize),
}

/// The picker's line: the missing account, a failure, nothing loaded, or the count.
pub fn picker_text(
    blocked: Option<&'static str>,
    message: &str,
    count: usize,
    empty: &'static str,
    counted: &'static str,
) -> PickerText {
    // Without the account nothing can be loaded
    if let Some(key) = blocked {
        return PickerText::Blocked(key);
    }
    // A failed refresh says why
    if !message.is_empty() {
        return PickerText::Failed(message.to_owned());
    }
    // Nothing loaded, or the count
    if count == 0 {
        PickerText::Empty(empty)
    } else {
        PickerText::Count(counted, count)
    }
}

/// The text of the credential cards' status line (puush, LobFile).
pub fn key_text(has_key: bool, message: &str) -> Result<&'static str, String> {
    // A failed login says why
    if !message.is_empty() {
        return Err(message.to_owned());
    }
    // A key was retrieved, or the credentials are still to be entered
    Ok(if has_key {
        "dest-service-key-retrieved"
    } else {
        "dest-service-enter-credentials"
    })
}

/// A copy of a list item for Duplicate: the same members, with `name` (the source's label plus " (copy)") saved
/// under the original's `Name` key.
///
/// Deviates from $TS, which wrote a lowercase `name` key the original never reads (owner decision, labelled).
pub fn duplicate_of(item: &Value, name: &str) -> Value {
    let mut copy = item.clone();
    // Only an object carries a name
    if let Some(object) = copy.as_object_mut() {
        // PascalCase `Name` replaces the source's own; no lowercase `name` member is added
        object.insert("Name".to_owned(), Value::String(name.to_owned()));
    }
    copy
}

/// A list with `item` added.
pub fn appended(list: &[Value], item: Value) -> Value {
    let mut all = list.to_vec();
    all.push(item);
    Value::Array(all)
}

/// A list without the item at `index`.
pub fn without(list: &[Value], index: usize) -> Value {
    Value::Array(
        list.iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, v)| v.clone())
            .collect(),
    )
}

/// A list with the member `key` of the item at `index` replaced.
pub fn with_member(list: &[Value], index: usize, key: &str, value: Value) -> Value {
    Value::Array(
        list.iter()
            .enumerate()
            .map(|(i, item)| {
                let mut copy = item.clone();
                // Only the edited item changes, and only an object has members
                if let (true, Some(object)) = (i == index, copy.as_object_mut()) {
                    object.insert(key.to_owned(), value.clone());
                }
                copy
            })
            .collect(),
    )
}

/// The lines of a string list as the list value ("empty lines are not entries").
pub fn lines_value(text: &str) -> Value {
    Value::Array(
        text.lines()
            .filter(|l| !l.is_empty())
            .map(|l| Value::String(l.to_owned()))
            .collect(),
    )
}

/// The lines of a string list member as text.
pub fn lines_text(list: &Value) -> String {
    list.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// The kind of a text box: a secret hides its characters.
pub fn text_kind(secret: bool) -> TextKind {
    // Secrets are masked while typed
    if secret {
        TextKind::Password
    } else {
        TextKind::Single
    }
}

/// The hint of an empty box: a stored secret says it is stored.
pub fn secret_hint<'a>(secret: bool, stored: &str, hint: &'a str) -> &'a str {
    // Only a secret that has a stored value shows the hint
    if secret && !stored.is_empty() { hint } else { "" }
}

/// Whether the Remote Storage Browser button works: once the page is ready (the FTP and S3 pages' rule).
pub fn remote_enabled(ready: bool, ready_only: bool) -> bool {
    ready || !ready_only
}

/// The glyph and colour of a state line: done in the success colour, dashed in the muted one.
pub fn state_look(ok: bool, p: &Palette) -> (Icon, egui::Color32) {
    // A ready or connected state is green, anything else muted
    if ok {
        (Icon::CircleCheck, p.success)
    } else {
        (Icon::CircleDashed, p.text_tertiary)
    }
}

/// The member that holds the API key of a credential page (puush at the top level, LobFile inside its settings).
pub fn key_member_of(page: &str) -> &'static str {
    // One key member per page
    match page {
        "puush" => "PuushAPIKey",
        _ => "LithiioSettings.UserAPIKey",
    }
}

/// The translation key of a credential box.
pub fn credential_key(role: &str) -> &'static str {
    // E-mail or password
    match role {
        "email" => "dest-service-email",
        _ => "dest-service-password",
    }
}

/// The kind of a credential box: the password is masked.
pub fn credential_kind(role: &str) -> TextKind {
    // E-mail in the clear, password masked
    match role {
        "email" => TextKind::Single,
        _ => TextKind::Password,
    }
}
