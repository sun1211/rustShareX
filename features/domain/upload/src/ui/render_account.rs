//! The account card of an OAuth member (flow 10 §4): the state, the steps of the member's flavour (open the authorization page,
//! paste the code, or connect through the browser), Refresh token and Disconnect. The wait for the browser is the S-DEST-02
//! window (`oauth`), not a part of the card.
//!
//! Original: the account cards of `DestinationSettingsPageBuilder`. Ported from: `$TS editors.tsx` (`AccountEditor`).

use super::logic::{account_key, cid, code_label_key, flavour_for, has_code_box, is_refreshable, read_at};
use super::model::{AccountUi, Action, Draw, Local};
use super::render::render_row;
use super::render_service::{STATE_LINE, render_button_row, render_message, render_state};
use crate::page_model::Control;
use crate::providers::Flavour;
use egui::Ui;
use serde_json::{Value, json};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM, SPACE_8};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, TextFieldSpec, TextKind, button_ex, measure_button_ex, text_field_mono,
};

/// How a button of the card looks: its glyph, its variant and its height.
type Look = (Option<Icon>, ButtonVariant, f32);

/// A button of the card.
fn press(ui: &mut Ui, draw: &Draw<'_>, id: &str, key: &str, look: Look, enabled: bool) -> bool {
    let (icon, variant, height) = look;
    let spec = ButtonSpec {
        id,
        label: &draw.i18n.tr(key),
        icon,
        hint: None,
        variant,
        active: false,
        enabled,
        height,
    };
    button_ex(ui, draw.theme, &spec).clicked()
}

/// An action for a command of the account flow on one member.
fn step(command: &'static str, member: &str) -> Action {
    Action::Run(command, json!({ "member": member }))
}

/// The account card: state row, flavour steps, Refresh and Disconnect and the last failure.
pub fn render_account(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local, control: &Control) -> Vec<Action> {
    let mut actions = Vec::new();
    let member = control.path.clone().unwrap_or_default();
    let flavour = flavour_for(&member);
    let connected = read_at(draw.config, &member)
        .and_then(|a| a.get("connected"))
        .and_then(Value::as_bool)
        == Some(true);
    let state = local.accounts.entry(member.clone()).or_default();
    // The state of the account in a row of its own
    let status = cid(&["account", "status"], &control.id);
    render_status_row(ui, draw, &status, connected);
    // The code flows have the authorization page and the code box; the browser flow has Connect
    actions.extend(render_code_flow(ui, draw, state, control, flavour, &member));
    actions.extend(render_connect(ui, draw, control, flavour, &member, state.waiting));
    actions.extend(render_buttons(ui, draw, control, &member, connected));
    render_message(
        ui,
        draw,
        &cid(&["account", "message"], &control.id),
        &state.message,
    );
    actions
}

/// "Status:" with the state of the account, one text line high.
fn render_status_row(ui: &mut Ui, draw: &Draw<'_>, id: &str, connected: bool) {
    let label = draw.i18n.tr("dest-account-status");
    // The row takes the height of its text, so the words sit where the old grid put them
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = STATE_LINE;
        render_row(ui, draw, &label, |ui| {
            render_state(ui, draw, id, connected, account_key(connected))
        });
    });
}

/// Open authorization page, then the code box with Complete authorization (not for the browser flow).
fn render_code_flow(
    ui: &mut Ui,
    draw: &Draw<'_>,
    state: &mut AccountUi,
    control: &Control,
    flavour: Flavour,
    member: &str,
) -> Vec<Action> {
    let mut actions = Vec::new();
    // The browser flow has no code box
    if has_code_box(flavour) {
        actions.extend(render_code_steps(ui, draw, state, control, flavour, member));
    }
    actions
}

/// The two steps of a code flow: open the authorization page, then paste the code.
fn render_code_steps(
    ui: &mut Ui,
    draw: &Draw<'_>,
    state: &mut AccountUi,
    control: &Control,
    flavour: Flavour,
    member: &str,
) -> Vec<Action> {
    let mut actions = Vec::new();
    // Open authorization page starts the flow in the browser
    let open = press(
        ui,
        draw,
        &cid(&["account", "open"], &control.id),
        "dest-account-open",
        (Some(Icon::ExternalLink), ButtonVariant::Default, H_MD),
        true,
    );
    actions.extend(open.then(|| step("upload.account.start", member)));
    actions.extend(render_code_row(ui, draw, state, control, flavour, member));
    actions
}

/// The code box and the Complete authorization button: the box takes what the button leaves of the row
/// (`$TS`: `<div className="h g8" style={{ width: "100%" }}>`).
fn render_code_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    state: &mut AccountUi,
    control: &Control,
    flavour: Flavour,
    member: &str,
) -> Option<Action> {
    let label = draw.i18n.tr(code_label_key(flavour));
    let words = draw.i18n.tr("dest-account-complete");
    let id = cid(&["account", "complete"], &control.id);
    // Complete authorization stays disabled until a code is typed
    let button = ButtonSpec {
        id: &id,
        label: &words,
        icon: None,
        hint: None,
        variant: ButtonVariant::Primary,
        active: false,
        enabled: !state.code.trim().is_empty(),
        height: H_SM,
    };
    let code = render_row(ui, draw, &label, |ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let spec = TextFieldSpec {
            id: &cid(&["account", "code"], &control.id),
            label: &label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width() - measure_button_ex(ui, &button) - SPACE_8,
        };
        text_field_mono(ui, draw.theme, &spec, &mut state.code);
        button_ex(ui, draw.theme, &button).clicked()
    });
    code.then(|| {
        Action::Run(
            "upload.account.complete",
            json!({ "member": member, "code": state.code.trim() }),
        )
    })
}

/// Connect account, the button of the browser flow (off while the S-DEST-02 window waits for the browser).
fn render_connect(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    flavour: Flavour,
    member: &str,
    waiting: bool,
) -> Vec<Action> {
    let mut actions = Vec::new();
    // Only the browser-flow accounts have a Connect button
    if flavour == Flavour::Loopback {
        actions.extend(render_connect_button(ui, draw, control, member, !waiting));
    }
    actions
}

/// The Connect account button.
fn render_connect_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    member: &str,
    enabled: bool,
) -> Option<Action> {
    let pressed = press(
        ui,
        draw,
        &cid(&["account", "connect"], &control.id),
        "dest-account-connect",
        (Some(Icon::LogIn), ButtonVariant::Default, H_MD),
        enabled,
    );
    pressed.then(|| step("upload.account.connect", member))
}

/// Refresh token (accounts whose token expires) and Disconnect.
fn render_buttons(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    member: &str,
    connected: bool,
) -> Vec<Action> {
    let mut actions = Vec::new();
    render_button_row(ui, |ui| {
        // Accounts with non-expiring tokens have nothing to refresh
        if is_refreshable(member) {
            actions.extend(render_refresh(ui, draw, control, member, connected));
        }
        let disconnect = press(
            ui,
            draw,
            &cid(&["account", "disconnect"], &control.id),
            "dest-account-disconnect",
            (Some(Icon::LogOut), ButtonVariant::Danger, H_SM),
            connected,
        );
        actions
            .extend(disconnect.then(|| Action::Run("upload.config.disconnect", json!({ "path": member }))));
    });
    actions
}

/// The Refresh token button.
fn render_refresh(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    member: &str,
    connected: bool,
) -> Option<Action> {
    let refresh = press(
        ui,
        draw,
        &cid(&["account", "refresh"], &control.id),
        "dest-account-refresh",
        (Some(Icon::RefreshCw), ButtonVariant::Default, H_SM),
        connected,
    );
    refresh.then(|| step("upload.account.refresh", member))
}
