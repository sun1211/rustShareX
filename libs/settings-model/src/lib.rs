//! The page model of the application settings window: pages, cards, controls and the rules that show, hide or disable
//! them.
//!
//! Original: `ApplicationSettingsWindow` (the controls of each tab). Ported from: `$TS packages/core/src/features/
//! settings-ui/model.ts`. Pure data and decisions; nothing here draws.

pub mod build;

use sx_sharex_json::Value;

/// A literal a condition compares with.
#[derive(Clone, Debug, PartialEq)]
pub enum Lit {
    /// A boolean.
    Bool(bool),
    /// A text (an enum member name).
    Str(&'static str),
}

/// When a control is visible or enabled, as a function of the configuration.
#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    /// The value at the path is `true`.
    Key(&'static str),
    /// The value at the path equals the literal.
    Is(&'static str, Lit),
    /// The condition does not hold.
    Not(Box<Condition>),
    /// Every condition holds.
    All(Vec<Condition>),
    /// At least one condition holds.
    Any(Vec<Condition>),
}

/// One entry of a combo box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The stored value (text, or the number as text).
    pub value: String,
    /// The shown text.
    pub label: String,
}

/// What a control edits.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind {
    /// A check box; `invert` shows the opposite of the stored flag.
    Check {
        /// The stored flag is shown inverted.
        invert: bool,
    },
    /// A number box limited to `min..=max`.
    Number {
        /// Lowest value.
        min: f64,
        /// Highest value.
        max: f64,
    },
    /// A text box; `secret` hides the characters.
    Text {
        /// The characters are masked.
        secret: bool,
    },
    /// A combo box; `numeric` stores the choice as a number.
    Select {
        /// The choices.
        options: Vec<Choice>,
        /// The stored value is a number.
        numeric: bool,
    },
    /// A paragraph of text.
    Note,
    /// A button that asks the host to run `command`.
    Action {
        /// The host command name.
        command: &'static str,
    },
    /// A job picker (the hotkey pages own it).
    Job,
    /// A colour box.
    Color,
    /// A width and a height.
    Size,
    /// A folder path box with a browse button.
    Folder,
    /// A control another editor draws (named by `editor`).
    Custom {
        /// The editor that draws it.
        editor: &'static str,
    },
}

/// One control of a card.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// Stable id (the test id is `s-control-<id>`).
    pub id: &'static str,
    /// The kind and its limits.
    pub kind: ControlKind,
    /// The configuration path (camel-case, as the `$TS` model names it); `None` for notes, buttons and custom rows.
    pub path: Option<&'static str>,
    /// The control is drawn only when this holds.
    pub visible_when: Option<Condition>,
    /// The control is editable only when this holds.
    pub enabled_when: Option<Condition>,
    /// The platform feature the control needs.
    pub feature: Option<&'static str>,
    /// Platforms the control belongs to (empty: all).
    pub platforms: &'static [&'static str],
    /// Changing it needs a restart.
    pub restart: bool,
    /// A fixed hint under the control.
    pub hint: bool,
    /// The step of a number box (the window's default when `None`).
    pub step: Option<f64>,
    /// A button whose card is not built yet names it here and is drawn disabled (`$TS` `pending`).
    pub pending: Option<&'static str>,
}

impl Control {
    /// The translation key of the control's label.
    pub fn label_key(&self) -> String {
        format!("set-c-{}", self.id)
    }
}

/// A titled group of controls.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Stable id.
    pub id: &'static str,
    /// The controls.
    pub controls: Vec<Control>,
}

impl Card {
    /// The translation key of the heading.
    pub fn heading_key(&self) -> String {
        format!("set-card-{}", self.id)
    }
}

/// One page of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Stable id.
    pub id: &'static str,
    /// The cards, top to bottom.
    pub cards: Vec<Card>,
    /// The page this one is listed under in the navigation tree.
    pub parent: Option<&'static str>,
}

impl Page {
    /// The translation key of the page title.
    pub fn title_key(&self) -> String {
        format!("set-page-{}", self.id)
    }
}

/// How well the platform supports a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Works.
    Yes,
    /// Works in part: the control is shown disabled with a reason.
    Partial,
    /// Does not work: the control is hidden.
    No,
}

/// What the rules read.
pub struct Ctx<'a> {
    /// The application configuration.
    pub config: &'a Value,
    /// Platform support by feature name.
    pub features: &'a dyn Fn(&str) -> Support,
    /// The platform name (`windows`, `macos`, `linux`).
    pub platform: &'a str,
}

/// How a control is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlState {
    /// Not drawn.
    Hidden,
    /// Editable.
    Enabled,
    /// Greyed out; the reason key when the platform is the cause.
    Disabled(Option<&'static str>),
}

/// Model segments whose document key is not just the segment with a capital.
const SPELLED: [(&str, &str); 3] = [
    ("pngStripColorSpaceInformation", "PNGStripColorSpaceInformation"),
    ("urlEncodeIgnoreEmoji", "URLEncodeIgnoreEmoji"),
    ("username", "UserName"),
];

/// The configuration key of a model path: the document uses PascalCase names (`showTray` is `ShowTray`).
pub fn document_path(path: &str) -> String {
    // Each dotted segment starts with a capital; the previous segment tells which class spells it
    let mut parent = "";
    path.split('.')
        .map(|segment| {
            let before = std::mem::replace(&mut parent, segment);
            // ProxyInfo spells its user name `Username`, so the two-word spelling is not applied below it
            let spelled = SPELLED.iter().find(|(model, _)| {
                *model == segment && !(before == "proxySettings" && segment == "username")
            });
            // The keys the original spells with an acronym or two words
            if let Some((_, spelled)) = spelled {
                return (*spelled).to_owned();
            }
            let mut chars = segment.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// The value at a dotted model path, or `None` when a segment is absent.
pub fn read_path<'a>(config: &'a Value, path: &str) -> Option<&'a Value> {
    let mut node = config;
    // Walk one PascalCase segment per round
    for segment in document_path(path).split('.') {
        node = node.as_object()?.get(segment)?;
    }
    Some(node)
}

/// Whether the condition holds for the configuration.
pub fn evaluate(condition: &Condition, config: &Value) -> bool {
    // One arm per condition shape
    match condition {
        Condition::Key(path) => read_path(config, path).and_then(Value::as_bool) == Some(true),
        Condition::Is(path, literal) => match (read_path(config, path), literal) {
            (Some(value), Lit::Bool(b)) => value.as_bool() == Some(*b),
            (Some(value), Lit::Str(s)) => value.as_str() == Some(s),
            // An absent key equals the literal `false` only
            (None, Lit::Bool(b)) => !*b,
            (None, Lit::Str(_)) => false,
        },
        Condition::Not(inner) => !evaluate(inner, config),
        Condition::All(all) => all.iter().all(|c| evaluate(c, config)),
        Condition::Any(any) => any.iter().any(|c| evaluate(c, config)),
    }
}

/// How `control` is drawn under `ctx`.
pub fn control_state(control: &Control, ctx: &Ctx<'_>) -> ControlState {
    // Platforms the control does not belong to hide it
    if !control.platforms.is_empty() && !control.platforms.contains(&ctx.platform) {
        // Not drawn on this platform
        return ControlState::Hidden;
    }
    // A feature the platform lacks hides it; a partial one disables it with a reason
    let support = control.feature.map_or(Support::Yes, |f| (ctx.features)(f));
    // The feature is missing
    if support == Support::No {
        // Nothing to draw
        return ControlState::Hidden;
    }
    // A visibility rule that fails hides it
    if let Some(rule) = &control.visible_when
        && !evaluate(rule, ctx.config)
    {
        // The rule says not now
        return ControlState::Hidden;
    }
    // Partial support shows the control with the reason
    if support == Support::Partial {
        // Disabled, naming the cause
        return ControlState::Disabled(Some("set-partial-support"));
    }
    // An enabling rule that fails greys it out; a button whose card is not built yet is greyed out and says so
    match (&control.enabled_when, control.pending) {
        (Some(rule), _) if !evaluate(rule, ctx.config) => ControlState::Disabled(None),
        (_, Some(_)) => ControlState::Disabled(Some("set-not-available-yet")),
        _ => ControlState::Enabled,
    }
}

/// The controls of `card` that are not hidden.
pub fn visible_controls<'a>(card: &'a Card, ctx: &Ctx<'_>) -> Vec<&'a Control> {
    card.controls
        .iter()
        .filter(|c| control_state(c, ctx) != ControlState::Hidden)
        .collect()
}

/// `value` limited to `min..=max`; a NaN reads as the minimum.
pub fn clamp_number(min: f64, max: f64, value: f64) -> f64 {
    // NaN compares false with everything, so it is caught first
    if value.is_nan() {
        return min;
    }
    value.clamp(min, max)
}

/// Whether the check box is shown ticked for the stored value.
pub fn check_shown(invert: bool, stored: &Value) -> bool {
    let flag = stored.as_bool() == Some(true);
    // An inverted check shows the opposite
    if invert { !flag } else { flag }
}

/// One search result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The page the control is on.
    pub page: &'static str,
    /// The card the control is in.
    pub card: &'static str,
    /// The control id.
    pub control: &'static str,
}

/// The visible controls whose label, card heading or page title contains `query` (ignoring case).
pub fn search_controls(pages: &[Page], query: &str, ctx: &Ctx<'_>, tr: &dyn Fn(&str) -> String) -> Vec<Hit> {
    let needle = query.trim().to_lowercase();
    // An empty query matches nothing: the window shows the page instead
    if needle.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    // Page, card, control: any of the three names may match
    // One pass over every page
    for page in pages {
        let page_hit = tr(&page.title_key()).to_lowercase().contains(&needle);
        // Then each of its cards
        for card in &page.cards {
            let card_hit = tr(&card.heading_key()).to_lowercase().contains(&needle);
            // Then each control the user can see
            for control in visible_controls(card, ctx) {
                let label_hit = tr(&control.label_key()).to_lowercase().contains(&needle);
                // Notes are text, not settings
                if (page_hit || card_hit || label_hit) && !matches!(control.kind, ControlKind::Note) {
                    hits.push(Hit {
                        page: page.id,
                        card: card.id,
                        control: control.id,
                    });
                }
            }
        }
    }
    hits
}
