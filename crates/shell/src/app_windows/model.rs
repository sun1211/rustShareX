//! The rules of the About window and the start screen, free of drawing.
//!
//! Original: `AboutForm` (update status), `StartScreenViewModel.RefreshStartWithWindows`. Ported from: `$TS`
//! `app-windows/{about,start-screen}.tsx` (`copyrightText`, `toAboutUpdateState`, `getStartupRow`, `getHeroNote`).

use crate::host::{AboutLink, HostOs, StartupState, os_label};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;

/// The About update panel states; `Disabled` hides the panel (`DisableUpdateCheck`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutUpdateState {
    /// The probe is running.
    Checking,
    /// The probe failed.
    Failed,
    /// Nothing newer exists.
    UpToDate,
    /// A newer version exists.
    UpdateAvailable,
    /// The policy forbids update checks.
    Disabled,
}

/// Maps the host's probe status to a panel state; no status yet is the running check, anything unknown a failure.
pub fn to_about_update_state(status: Option<&str>) -> AboutUpdateState {
    // Only the known statuses pass through
    match status {
        None => AboutUpdateState::Checking,
        Some("up-to-date") => AboutUpdateState::UpToDate,
        Some("update-available") => AboutUpdateState::UpdateAvailable,
        Some("disabled") => AboutUpdateState::Disabled,
        Some(_) => AboutUpdateState::Failed,
    }
}

/// A group of links.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AboutSection {
    /// `team` or `links`.
    pub id: &'static str,
    /// The links with their visible text.
    pub items: &'static [(&'static str, AboutLink)],
}

/// Team and link sections of the original (the Steam and Microsoft Store links are left out: plan D11).
pub const ABOUT_SECTIONS: [AboutSection; 2] = [
    AboutSection {
        id: "team",
        items: &[("Jaex", AboutLink::Jaex), ("McoreD", AboutLink::McoreD)],
    },
    AboutSection {
        id: "links",
        items: &[
            ("Website", AboutLink::Website),
            ("Project page", AboutLink::Github),
            ("Changelog", AboutLink::Changelog),
            ("Privacy policy", AboutLink::Privacy),
            ("Donate", AboutLink::Donate),
            ("X", AboutLink::X),
            ("Discord", AboutLink::Discord),
            ("Reddit", AboutLink::Reddit),
        ],
    },
];

/// The id word of a link (`website`), used in widget ids.
pub fn link_slug(link: AboutLink) -> &'static str {
    // One word per link
    match link {
        AboutLink::Website => "website",
        AboutLink::Github => "github",
        AboutLink::Changelog => "changelog",
        AboutLink::Privacy => "privacy",
        AboutLink::Donate => "donate",
        AboutLink::X => "x",
        AboutLink::Discord => "discord",
        AboutLink::Reddit => "reddit",
        AboutLink::Jaex => "jaex",
        AboutLink::McoreD => "mcored",
    }
}

/// The copyright line: the original's year range ending in `year`.
pub fn copyright_text(i18n: &I18n, year: i32) -> String {
    // The year goes in as text so the translator does not group its digits
    i18n.tr_args(
        "about-copyright",
        &[("year", MessageArg::from(year.to_string().as_str()))],
        None,
    )
}

/// "Open source • Built for <OS>" for the hero panel.
pub fn get_hero_note(i18n: &I18n, os: HostOs) -> String {
    i18n.tr_args("start-hero-note", &[("os", MessageArg::from(os_label(os)))], None)
}

/// The run-at-startup toggle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupRow {
    /// The label (a locked state replaces it with the reason).
    pub label: String,
    /// The switch is on.
    pub checked: bool,
    /// The switch can be changed.
    pub enabled: bool,
}

/// The toggle from the startup integration state (Original: `StartScreenViewModel.RefreshStartWithWindows`).
pub fn get_startup_row(i18n: &I18n, state: StartupState, os: HostOs) -> StartupRow {
    let label = i18n.tr_args("start-startup", &[("os", MessageArg::from(os_label(os)))], None);
    let checked = matches!(state, StartupState::Enabled | StartupState::EnabledByPolicy);
    // Locked states replace the label with the reason and disable the toggle; unknown is disabled too
    let (label, enabled) = match state {
        StartupState::DisabledByUser if os == HostOs::Windows => {
            (i18n.tr("start-startup-task-manager"), false)
        }
        StartupState::DisabledByUser => (i18n.tr("start-startup-system-settings"), false),
        StartupState::DisabledByPolicy => (i18n.tr("start-startup-disabled-policy"), false),
        StartupState::EnabledByPolicy => (i18n.tr("start-startup-enabled-policy"), false),
        StartupState::Enabled | StartupState::Disabled => (label, true),
        StartupState::Unknown => (label, false),
    };
    StartupRow {
        label,
        checked,
        enabled,
    }
}

/// `#RRGGBB` of a stored accent; an unset or malformed accent shows the default blue.
pub fn accent_of(value: Option<&str>) -> String {
    // A stored colour may carry an alpha: only the first seven characters count
    let head = value.and_then(|text| text.get(..7));
    match head {
        Some(hex) if is_hex_colour(hex) => hex.to_owned(),
        _ => "#1074C1".to_owned(),
    }
}

/// Whether the text is `#` and six hex digits.
fn is_hex_colour(text: &str) -> bool {
    // The `#`, then exactly six hex digits
    text.strip_prefix('#')
        .is_some_and(|digits| digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
}
