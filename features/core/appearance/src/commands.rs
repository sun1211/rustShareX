//! The commands of the appearance feature (architect §7.1).

use crate::rules::{
    Accent, DEFAULT_ACCENT, Theme, ThemeChoice, derive_accent, direction, match_language, resolve_theme,
};
use crate::state::{AppearanceEnv, AppearanceState, LANGUAGE_AUTOMATIC};
use serde::{Deserialize, Serialize};
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};

/// The language to show for `choice` given the OS language, or the reason it is refused.
fn effective_language(available: &[String], choice: &str, os_language: &str) -> Result<String, CommandError> {
    // Automatic follows the OS language; an OS language we have no translation for falls back to English.
    if choice.eq_ignore_ascii_case(LANGUAGE_AUTOMATIC) {
        return Ok(match_language(available, os_language).unwrap_or("en").to_owned());
    }
    // An explicit choice must be one of the available languages.
    match_language(available, choice)
        .map(str::to_owned)
        .ok_or_else(|| CommandError::InvalidParams("unknown language".to_owned()))
}

/// Recomputes everything derived from the choices.
fn refresh(s: &mut AppearanceState, available: &[String]) -> Result<(), CommandError> {
    // Theme and accent come from the choices and the OS preference.
    s.theme = resolve_theme(s.theme_choice, s.os_prefers_dark);
    let accent: Accent = derive_accent(&s.accent_choice);
    s.accent = accent;
    s.language = effective_language(available, &s.language_choice, &s.os_language)?;
    s.direction = direction(&s.language).to_owned();
    s.revision += 1;
    Ok(())
}

/// `appearance.configure` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// `system` / `light` / `dark`.
    #[serde(default)]
    pub theme: ThemeChoice,
    /// The accent colour; absent or invalid means the default.
    #[serde(default)]
    pub accent: Option<String>,
    /// A language tag or `Automatic`.
    #[serde(default = "automatic")]
    pub language: String,
}

/// Serde default of the language.
fn automatic() -> String {
    LANGUAGE_AUTOMATIC.to_owned()
}

/// Applies the theme, accent and language choices; every open window restyles from the state (live switch, X11).
pub struct Configure;

impl Command for Configure {
    const ID: &'static str = "appearance.configure";
    type Params = ConfigureParams;
    type Output = AppearanceOut;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.appearance.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<AppearanceOut, CommandError> {
        let available = ctx.read::<AppearanceEnv>()?.languages.clone();
        let current = ctx.read::<AppearanceState>()?.clone();
        let mut next = current;
        next.theme_choice = p.theme;
        next.accent_choice = p.accent.unwrap_or_else(|| DEFAULT_ACCENT.to_owned());
        next.language_choice = p.language;
        // A refused language leaves the state as it was (the copy is dropped).
        refresh(&mut next, &available)?;
        let out = AppearanceOut::of(&next);
        ctx.write::<AppearanceState, _>(|s| *s = next)?;
        Ok(out)
    }
}

/// `appearance.os_changed` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsParams {
    /// The OS prefers a dark appearance.
    pub prefers_dark: bool,
    /// The OS language tag (for `Automatic`).
    #[serde(default)]
    pub language: Option<String>,
}

/// The OS changed its light/dark preference or language: `system` and `Automatic` follow.
pub struct OsChanged;

impl Command for OsChanged {
    const ID: &'static str = "appearance.os_changed";
    type Params = OsParams;
    type Output = AppearanceOut;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.appearance.os_changed")
    }

    fn run(ctx: &mut Ctx, p: OsParams) -> Result<AppearanceOut, CommandError> {
        let available = ctx.read::<AppearanceEnv>()?.languages.clone();
        let mut next = ctx.read::<AppearanceState>()?.clone();
        next.os_prefers_dark = p.prefers_dark;
        // The language only changes when the OS reports one.
        if let Some(language) = p.language {
            next.os_language = language;
        }
        refresh(&mut next, &available)?;
        let out = AppearanceOut::of(&next);
        ctx.write::<AppearanceState, _>(|s| *s = next)?;
        Ok(out)
    }
}

/// What a window needs to restyle itself.
#[derive(Serialize)]
pub struct AppearanceOut {
    /// `dark` or `light`.
    pub theme: Theme,
    /// Accent, gradient end and foreground.
    pub accent: Accent,
    /// The language shown.
    pub language: String,
    /// `ltr` or `rtl`.
    pub direction: String,
}

impl AppearanceOut {
    /// The answer for `s`.
    fn of(s: &AppearanceState) -> Self {
        Self {
            theme: s.theme,
            accent: s.accent.clone(),
            language: s.language.clone(),
            direction: s.direction.clone(),
        }
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Configure>()?;
    ins.command::<OsChanged>()?;
    Ok(())
}
