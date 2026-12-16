//! The service cards of the destination pages: the logins that turn credentials into a key or a session (ImageShack, Pastebin,
//! puush, LobFile, MEGA with its two-factor prompt), the album and device pickers (Imgur, Pushbullet), the Paste.ee key link and the
//! Amazon S3 endpoint presets, console links and live preview address.
//!
//! Original: `DestinationSettingsAccounts` / `DestinationSettingsPageBuilder`. Ported from: `$TS service-cards.tsx`.

use super::logic::{
    PickerText, credential_key, credential_kind, is_complete, is_set, key_member_of, key_text, login_key,
    picker_items, picker_text, preset_slot, read_at, state_look, text_at, wid,
};
use super::model::{Action, Draw, Local};
use super::render::render_row;
use crate::mega::Folder;
use egui::{RichText, Ui};
use serde_json::{Value, json};
use sx_contracts::message::MessageArg;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, ICON_MD, SPACE_8};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, OverlayCardSpec, SelectOption, SelectSpec, TextFieldSpec, TextKind, TileTone,
    button_ex, button_wide, overlay_card, select, text_field,
};
use sx_uploaders::destinations::cloud::amazon_s3::ENDPOINTS;

/// What a picker card (Imgur albums, Pushbullet devices) shows.
struct Picker<'a> {
    page: &'static str,
    label: &'static str,
    refresh: &'static str,
    empty: &'static str,
    counted: &'static str,
    /// The reason nothing can be loaded yet, as a translation key.
    blocked: Option<&'static str>,
    items: Vec<Folder>,
    selected: Option<usize>,
    message: &'a str,
}

/// A small button of the card.
fn press(ui: &mut Ui, draw: &Draw<'_>, id: &str, key: &str, enabled: bool) -> bool {
    let label = draw.i18n.tr(key);
    let spec = small_button(id, &label, enabled);
    button_ex(ui, draw.theme, &spec).clicked()
}

/// A small button that the card's column stretches over its whole width.
fn press_wide(ui: &mut Ui, draw: &Draw<'_>, id: &str, key: &str, enabled: bool) -> bool {
    let width = ui.available_width();
    let label = draw.i18n.tr(key);
    let spec = small_button(id, &label, enabled);
    button_wide(ui, draw.theme, &spec, width).clicked()
}

/// The spec of a `.btn.sm` with no glyph.
fn small_button<'a>(id: &'a str, label: &'a str, enabled: bool) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_SM,
    }
}

/// The height of a state line (`.h` around a 16 px glyph and one line of text).
pub const STATE_LINE: f32 = 18.0;

/// A row of small buttons (`.h.g8`): as high as they are, 8 px apart.
pub fn render_button_row<R>(ui: &mut Ui, add_buttons: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = H_SM;
        ui.spacing_mut().item_spacing.x = SPACE_8;
        ui.horizontal(add_buttons).inner
    })
    .inner
}

/// A state line: a glyph (done or dashed) and the text.
pub fn render_state_text(ui: &mut Ui, draw: &Draw<'_>, id: &str, ok: bool, text: &str) {
    // The glyph and colour follow the state; the label carries the stable id
    let (icon, color) = state_look(ok, draw.theme.palette());
    // A state line is one text line high (`.h`), not a control high
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = STATE_LINE;
        ui.spacing_mut().item_spacing.x = SPACE_8;
        ui.horizontal(|ui| {
            ui.add(icon.image(ICON_MD).tint(color));
            let label = ui.label(RichText::new(text).color(draw.theme.palette().text_secondary));
            a11y::annotate(ui.ctx(), &label, id);
        });
    });
}

/// A state line with a translated text.
pub fn render_state(ui: &mut Ui, draw: &Draw<'_>, id: &str, ok: bool, key: &str) {
    render_state_text(ui, draw, id, ok, &draw.i18n.tr(key));
}

/// One red line with the failure text.
fn render_error_line(ui: &mut Ui, draw: &Draw<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(draw.theme.palette().error));
    a11y::annotate(ui.ctx(), &label, id);
}

/// The last failure of a step, nothing while there is none.
pub fn render_message(ui: &mut Ui, draw: &Draw<'_>, id: &str, text: &str) {
    // Nothing went wrong
    if !text.is_empty() {
        render_error_line(ui, draw, id, text);
    }
}

/// The card of one page's service-specific buttons.
pub fn render_service(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local, page: &str) -> Vec<Action> {
    // One card per page that has service-specific buttons
    match page {
        "imageshack" => render_imageshack(ui, draw, local),
        "pastebin" => render_pastebin(ui, draw, local),
        "paste_ee" => render_paste_ee(ui, draw),
        "puush" => render_credentials(ui, draw, local, "puush"),
        "lobfile" => render_credentials(ui, draw, local, "lobfile"),
        "imgur" => render_imgur(ui, draw, local),
        "pushbullet" => render_pushbullet(ui, draw, local),
        "mega" => render_mega(ui, draw, local),
        "amazons3" => render_s3(ui, draw),
        _ => Vec::new(),
    }
}

/// The open-link action of a fixed link.
fn link(name: &'static str) -> Action {
    Action::Run("upload.dest.link", json!({ "link": name }))
}

/// The note of a page's last failed step.
fn note<'a>(local: &'a Local, page: &str) -> &'a str {
    local.notes.get(page).map_or("", String::as_str)
}

/// ImageShack: the login turns the saved user name and password into a token; the profile and image links.
fn render_imageshack(ui: &mut Ui, draw: &Draw<'_>, local: &Local) -> Vec<Action> {
    let mut actions = Vec::new();
    // The saved user and the (masked) token tell whether the login can run and has run
    let settings = read_at(draw.config, "ImageShackSettings").unwrap_or(&Value::Null);
    let logged_in = is_set(settings, "Auth_token");
    render_state(
        ui,
        draw,
        &wid(&["service", "status", "imageshack"]),
        logged_in,
        login_key(logged_in),
    );
    render_button_row(ui, |ui| {
        // Log in stays disabled until both credentials are saved
        let ready = is_complete(text_at(settings, "Username"), text_at(settings, "Password"));
        let login = press(
            ui,
            draw,
            &wid(&["service", "login", "imageshack"]),
            "dest-service-login",
            ready,
        );
        actions.extend(login.then(|| Action::Run("upload.dest.login", json!({ "page": "imageshack" }))));
        let profile = press(
            ui,
            draw,
            &wid(&["service", "profile", "imageshack"]),
            "dest-service-profile",
            is_set(settings, "Username"),
        );
        actions.extend(profile.then(|| link("imageshack-profile")));
        let images = press(
            ui,
            draw,
            &wid(&["service", "images", "imageshack"]),
            "dest-service-images",
            true,
        );
        actions.extend(images.then(|| link("imageshack-images")));
    });
    render_message(
        ui,
        draw,
        &wid(&["service", "message", "imageshack"]),
        note(local, "imageshack"),
    );
    actions
}

/// Pastebin: the login turns the saved user name and password into a user key; Register opens the sign-up page.
fn render_pastebin(ui: &mut Ui, draw: &Draw<'_>, local: &Local) -> Vec<Action> {
    let mut actions = Vec::new();
    // The saved user and the (masked) user key tell whether the login can run and has run
    let settings = read_at(draw.config, "PastebinSettings").unwrap_or(&Value::Null);
    let logged_in = is_set(settings, "UserKey");
    render_state(
        ui,
        draw,
        &wid(&["service", "status", "pastebin"]),
        logged_in,
        login_key(logged_in),
    );
    render_button_row(ui, |ui| {
        let ready = is_complete(text_at(settings, "Username"), text_at(settings, "Password"));
        let login = press(
            ui,
            draw,
            &wid(&["service", "login", "pastebin"]),
            "dest-service-login",
            ready,
        );
        actions.extend(login.then(|| Action::Run("upload.dest.login", json!({ "page": "pastebin" }))));
        let register = press(
            ui,
            draw,
            &wid(&["service", "register", "pastebin"]),
            "dest-service-register",
            true,
        );
        actions.extend(register.then(|| link("pastebin-register")));
    });
    render_message(
        ui,
        draw,
        &wid(&["service", "message", "pastebin"]),
        note(local, "pastebin"),
    );
    actions
}

/// Paste.ee: the user key comes from Paste.ee's authorization page.
fn render_paste_ee(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let pressed = press_wide(
        ui,
        draw,
        &wid(&["service", "key", "paste_ee"]),
        "dest-service-get-user-key",
        true,
    );
    pressed.then(|| link("paste_ee-key")).into_iter().collect()
}

/// puush and LobFile: credentials that are not stored turn into the API key.
fn render_credentials(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local, page: &'static str) -> Vec<Action> {
    let mut actions = Vec::new();
    // puush keeps its key at the top level, LobFile inside its settings object
    let key_member = key_member_of(page);
    let has_key = read_at(draw.config, key_member)
        .and_then(Value::as_str)
        .is_some_and(|k| !k.is_empty());
    let message = note(local, page).to_owned();
    let typed = local.credentials.entry(page.to_owned()).or_default();
    render_credential_field(ui, draw, page, "email", &mut typed.email);
    render_credential_field(ui, draw, page, "password", &mut typed.password);
    let ready = is_complete(&typed.email, &typed.password);
    let login = press_wide(
        ui,
        draw,
        &wid(&["service", "login", page]),
        "dest-service-login",
        ready,
    );
    actions.extend(login.then(|| {
        Action::Run(
            "upload.dest.login",
            json!({ "page": page, "email": typed.email.trim(), "password": typed.password }),
        )
    }));
    let id = wid(&["service", "status", page]);
    // A failed login says why; otherwise the key state
    match key_text(has_key, &message) {
        Ok(key) => render_state(ui, draw, &id, has_key, key),
        Err(text) => render_state_text(ui, draw, &id, false, &text),
    }
    actions
}

/// One credential box of a puush or LobFile card.
fn render_credential_field(ui: &mut Ui, draw: &Draw<'_>, page: &str, role: &'static str, text: &mut String) {
    let label = draw.i18n.tr(credential_key(role));
    let spec = TextFieldSpec {
        id: &wid(&["service", role, page]),
        label: &label,
        hint: "",
        kind: credential_kind(role),
        invalid: false,
        enabled: true,
        width: 320.0,
    };
    render_row(ui, draw, &label, |ui| text_field(ui, draw.theme, &spec, text));
}

/// A combo over loaded items with a Refresh button and a count (Imgur albums, Pushbullet devices).
fn render_picker(ui: &mut Ui, draw: &Draw<'_>, picker: &Picker<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    let label = draw.i18n.tr(picker.label);
    // The combo lists the loaded names; it is disabled while there are none
    let names: Vec<&str> = picker.items.iter().map(|f| f.name.as_str()).collect();
    let options: Vec<SelectOption<'_>> = names
        .iter()
        .map(|n| SelectOption {
            label: n,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: &wid(&["service", "pick", picker.page]),
        label: &label,
        options: &options,
        placeholder: "",
        enabled: !picker.items.is_empty(),
        width: 320.0,
    };
    let mut chosen = picker.selected;
    render_row(ui, draw, &label, |ui| select(ui, draw.theme, &spec, &mut chosen));
    // A pick of another entry goes to the backend by its id
    let picked = chosen
        .filter(|_| chosen != picker.selected)
        .and_then(|i| picker.items.get(i));
    actions.extend(
        picked.map(|f| Action::Run("upload.dest.select", json!({ "page": picker.page, "id": f.id }))),
    );
    let refresh = press_wide(
        ui,
        draw,
        &wid(&["service", "refresh", picker.page]),
        picker.refresh,
        picker.blocked.is_none(),
    );
    actions.extend(refresh.then(|| Action::Run("upload.dest.list", json!({ "page": picker.page }))));
    render_picker_status(ui, draw, picker);
    actions
}

/// The picker's status line.
fn render_picker_status(ui: &mut Ui, draw: &Draw<'_>, picker: &Picker<'_>) {
    let id = wid(&["service", "status", picker.page]);
    let ok = !picker.items.is_empty();
    // The missing account, a failure, nothing loaded, or the count
    match picker_text(
        picker.blocked,
        picker.message,
        picker.items.len(),
        picker.empty,
        picker.counted,
    ) {
        PickerText::Blocked(key) | PickerText::Empty(key) => render_state(ui, draw, &id, ok, key),
        PickerText::Failed(text) => render_state_text(ui, draw, &id, ok, &text),
        PickerText::Count(key, count) => render_state_text(
            ui,
            draw,
            &id,
            ok,
            &draw
                .i18n
                .tr_args(key, &[("count", MessageArg::Int(count as i64))], None),
        ),
    }
}

/// Imgur: the album the uploads go to.
fn render_imgur(ui: &mut Ui, draw: &Draw<'_>, local: &Local) -> Vec<Action> {
    // The stored album list, the account state and the picked album
    let albums = picker_items(
        read_at(draw.config, "ImgurAlbumList").unwrap_or(&Value::Null),
        "id",
        "title",
    );
    let connected = read_at(draw.config, "ImgurOAuth2Info")
        .and_then(|a| a.get("connected"))
        .and_then(Value::as_bool)
        == Some(true);
    let chosen = read_at(draw.config, "ImgurSelectedAlbum").map_or("", |a| text_at(a, "id"));
    let selected = albums.iter().position(|f| f.id == chosen);
    let picker = Picker {
        page: "imgur",
        label: "dest-service-upload-to-album",
        refresh: "dest-service-refresh-albums",
        empty: "dest-service-no-albums",
        counted: "dest-service-albums",
        blocked: (!connected).then_some("dest-service-connect-imgur"),
        items: albums,
        selected,
        message: note(local, "imgur"),
    };
    render_picker(ui, draw, &picker)
}

/// Pushbullet: the device the pushes go to.
fn render_pushbullet(ui: &mut Ui, draw: &Draw<'_>, local: &Local) -> Vec<Action> {
    // The stored device list and the selected position in it
    let settings = read_at(draw.config, "PushbulletSettings").unwrap_or(&Value::Null);
    let devices = picker_items(settings.get("DeviceList").unwrap_or(&Value::Null), "Key", "Name");
    let index = settings
        .get("SelectedDevice")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let picker = Picker {
        page: "pushbullet",
        label: "dest-service-device",
        refresh: "dest-service-refresh-devices",
        empty: "dest-service-no-devices",
        counted: "dest-service-devices",
        blocked: (!is_set(settings, "UserAPIKey")).then_some("dest-service-api-key-first"),
        selected: (index < devices.len()).then_some(index),
        items: devices,
        message: note(local, "pushbullet"),
    };
    render_picker(ui, draw, &picker)
}

/// MEGA: Log in with the saved e-mail and password (the two-factor prompt opens when MEGA asks), Disconnect.
fn render_mega(ui: &mut Ui, draw: &Draw<'_>, local: &Local) -> Vec<Action> {
    let mut actions = Vec::new();
    // A stored session means logged in; the e-mail and password are the page's own fields
    let config = draw.config;
    let logged_in = is_set(config, "MegaSessionID");
    render_state(
        ui,
        draw,
        &wid(&["service", "status", "mega"]),
        logged_in,
        login_key(logged_in),
    );
    render_button_row(ui, |ui| {
        // Log in stays disabled until both credentials are saved
        let ready = is_complete(text_at(config, "MegaEmail"), text_at(config, "MegaPassword"));
        let login = press(
            ui,
            draw,
            &wid(&["service", "login", "mega"]),
            "dest-service-login",
            ready,
        );
        actions.extend(login.then(|| Action::Run("upload.dest.login", json!({ "page": "mega" }))));
        let logout = press(
            ui,
            draw,
            &wid(&["service", "logout", "mega"]),
            "dest-account-disconnect",
            logged_in,
        );
        actions.extend(logout.then_some(Action::Run("upload.mega.logout", Value::Null)));
    });
    render_message(
        ui,
        draw,
        &wid(&["service", "message", "mega"]),
        note(local, "mega"),
    );
    actions
}

/// Amazon S3: the endpoint presets (endpoint and region), the console links and the live preview address.
fn render_s3(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    // The combo's first entry is "Custom", the 26 presets follow
    let settings = read_at(draw.config, "AmazonS3Settings").unwrap_or(&Value::Null);
    let custom = draw.i18n.tr("dest-service-custom-endpoint");
    let names: Vec<&str> = std::iter::once(custom.as_str())
        .chain(ENDPOINTS.iter().map(|e| e.name))
        .collect();
    let options: Vec<SelectOption<'_>> = names
        .iter()
        .map(|n| SelectOption {
            label: n,
            enabled: true,
        })
        .collect();
    let label = draw.i18n.tr("dest-service-endpoints");
    let spec = SelectSpec {
        id: &wid(&["service", "endpoint", "amazons3"]),
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: 320.0,
    };
    // The preset whose endpoint is the current one is shown as chosen
    let before = preset_slot(text_at(settings, "Endpoint"));
    let mut chosen = Some(before);
    render_row(ui, draw, &label, |ui| select(ui, draw.theme, &spec, &mut chosen));
    // A preset sets the endpoint and its region; "Custom" leaves the fields as they are
    let preset = chosen
        .filter(|slot| *slot != before)
        .and_then(|slot| slot.checked_sub(1))
        .and_then(|i| ENDPOINTS.get(i));
    actions.extend(preset.into_iter().flat_map(|p| {
        [
            Action::Set("AmazonS3Settings.Endpoint".to_owned(), json!(p.endpoint)),
            Action::Set(
                "AmazonS3Settings.Region".to_owned(),
                json!(p.region.unwrap_or("")),
            ),
        ]
    }));
    render_button_row(ui, |ui| {
        let credentials = press(
            ui,
            draw,
            &wid(&["service", "credentials", "amazons3"]),
            "dest-service-s3-credentials",
            true,
        );
        actions.extend(credentials.then(|| link("s3-credentials")));
        let buckets = press(
            ui,
            draw,
            &wid(&["service", "buckets", "amazons3"]),
            "dest-service-s3-buckets",
            true,
        );
        actions.extend(buckets.then(|| link("s3-buckets")));
        let classes = press(
            ui,
            draw,
            &wid(&["service", "classes", "amazons3"]),
            "dest-service-s3-classes",
            true,
        );
        actions.extend(classes.then(|| link("s3-storage-classes")));
    });
    render_preview(ui, draw);
    actions
}

/// The live preview address of an upload under the current S3 settings.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>) {
    let text = format!("{} {}", draw.i18n.tr("dest-service-preview"), draw.preview);
    let label = ui.label(
        RichText::new(text)
            .small()
            .monospace()
            .color(draw.theme.palette().text_tertiary),
    );
    a11y::annotate(ui.ctx(), &label, &wid(&["service", "preview", "amazons3"]));
}

/// The MEGA two-factor prompt, open after MEGA answered the login with error -26.
pub fn render_two_factor(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    let mut actions = Vec::new();
    // The prompt shows only after MEGA asked for the second factor
    if let Some(code) = local.two_factor.as_mut() {
        actions.extend(render_two_factor_dialog(ui, draw, code));
    }
    actions
}

/// The dialog (`service-cards.tsx:249`): 420 wide, a `shield-check` tile with the prompt as its title, the code box, and a footer
/// with OK (disabled while the code is empty) then Cancel. Electron gives the dialog no `onCancel`, so Escape and a press on the
/// scrim do nothing: only the Cancel button closes it.
fn render_two_factor_dialog(ui: &mut Ui, draw: &Draw<'_>, code: &mut String) -> Option<Action> {
    // The head shows the prompt (the dialog's accessible name is the same text here; Electron names it "ShareX - MEGA")
    let prompt = draw.i18n.tr("dest-service-two-factor");
    let spec = OverlayCardSpec {
        id: &wid(&["mega", "2fa"]),
        title: &prompt,
        width: 420.0,
        icon: Icon::ShieldCheck,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: false,
        role: egui::accesskit::Role::Dialog,
        child_focus: true,
    };
    // The code is read by both closures (the box fills it, the footer needs to know it is not empty)
    let filled = std::cell::Cell::new(!code.trim().is_empty());
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_two_factor_box(ui, draw, &prompt, (code, &filled)),
        |ui, _| render_two_factor_footer(ui, draw, filled.get()),
    );
    // Enter in the box sends the code like OK; the footer answers with OK or Cancel
    let answer = Answer::of(outcome.foot.0, outcome.body, outcome.foot.1);
    answer.map(|a| Action::TwoFactor(a.code(code)))
}

/// The code box; true when Enter sent a non-empty code. `filled` follows the text as it is typed.
fn render_two_factor_box(
    ui: &mut Ui,
    draw: &Draw<'_>,
    prompt: &str,
    (code, filled): (&mut String, &std::cell::Cell<bool>),
) -> bool {
    let field = TextFieldSpec {
        id: &wid(&["mega", "2fa", "code"]),
        label: prompt,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: ui.available_width(),
    };
    let response = text_field(ui, draw.theme, &field, code);
    // Enter ends the line edit and takes its focus; this is read before the focus request below, which would give the
    // focus back at once and hide that the box lost it
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    // The box takes the focus on open
    response.request_focus();
    filled.set(!code.trim().is_empty());
    // Enter in the box sends the code like OK does, but only when there is one
    entered && filled.get()
}

/// The footer: OK then Cancel, left to right; OK needs a code. Returns `(ok, cancel)`.
fn render_two_factor_footer(ui: &mut Ui, draw: &Draw<'_>, filled: bool) -> (bool, bool) {
    // Laid out right to left, so Cancel is added first
    let cancel = press(ui, draw, &wid(&["mega", "2fa", "cancel"]), "common-cancel", true);
    let ok = press(ui, draw, &wid(&["mega", "2fa", "ok"]), "common-ok", filled);
    (ok, cancel)
}

/// How the two-factor prompt was answered.
#[derive(Clone, Copy)]
enum Answer {
    Ok,
    Cancel,
}

impl Answer {
    /// The answer of a frame: `None` while nothing was pressed.
    fn of(ok: bool, sent: bool, cancel: bool) -> Option<Self> {
        // OK (or Enter) wins over Cancel pressed in the same frame
        match (ok || sent, cancel) {
            (true, _) => Some(Self::Ok),
            (false, true) => Some(Self::Cancel),
            (false, false) => None,
        }
    }

    /// The code to log in with, `None` for Cancel.
    fn code(self, typed: &str) -> Option<String> {
        // Only OK sends the code
        match self {
            Self::Ok => Some(typed.trim().to_owned()),
            Self::Cancel => None,
        }
    }
}
