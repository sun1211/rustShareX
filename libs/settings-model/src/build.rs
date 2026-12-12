//! Constructors for the page tables (pure data builders shared by every settings window).
//!
//! Original: none (the `$TS` model literals). Ported from: `$TS packages/core/src/features/settings-ui/model.ts`.

use crate::{Card, Choice, Condition, Control, ControlKind, Page};

/// Builds a control with no rules.
pub fn control(id: &'static str, path: Option<&'static str>, kind: ControlKind) -> Control {
    Control {
        id,
        kind,
        path,
        visible_when: None,
        enabled_when: None,
        feature: None,
        platforms: &[],
        restart: false,
        hint: false,
        step: None,
        pending: None,
    }
}

/// A check box.
pub fn check(id: &'static str, path: &'static str) -> Control {
    control(id, Some(path), ControlKind::Check { invert: false })
}

/// A number box.
pub fn number(id: &'static str, path: &'static str, min: f64, max: f64) -> Control {
    control(id, Some(path), ControlKind::Number { min, max })
}

/// A text box.
pub fn text(id: &'static str, path: &'static str) -> Control {
    control(id, Some(path), ControlKind::Text { secret: false })
}

/// A job picker.
pub fn job(id: &'static str, path: &'static str) -> Control {
    control(id, Some(path), ControlKind::Job)
}

/// A button that runs a host command.
pub fn action(id: &'static str, command: &'static str) -> Control {
    control(id, None, ControlKind::Action { command })
}

/// A paragraph.
pub fn note(id: &'static str) -> Control {
    control(id, None, ControlKind::Note)
}

/// A control another editor draws.
pub fn custom(id: &'static str, editor: &'static str, path: Option<&'static str>) -> Control {
    control(id, path, ControlKind::Custom { editor })
}

/// `UnaccentedName` → `Unaccented name`, for choices that come straight from an enum member.
pub fn words(member: &str) -> String {
    let mut out = String::new();
    let mut previous: Option<char> = None;
    // A lower-case letter or digit followed by a capital starts a new word
    for ch in member.chars() {
        // Break the word here
        if ch.is_uppercase() && previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit()) {
            out.push(' ');
        }
        // An underscore reads as a space
        out.push(if ch == '_' { ' ' } else { ch });
        previous = Some(ch);
    }
    out
}

/// A combo over fixed members.
pub fn select_of(id: &'static str, path: &'static str, members: &[&str]) -> Control {
    let options = members
        .iter()
        .map(|m| Choice {
            value: (*m).to_owned(),
            label: words(m),
        })
        .collect();
    control(
        id,
        Some(path),
        ControlKind::Select {
            options,
            numeric: false,
        },
    )
}

impl Control {
    /// Shows the control only when the rule holds.
    pub fn visible(mut self, rule: Condition) -> Self {
        self.visible_when = Some(rule);
        self
    }

    /// Enables the control only when the rule holds.
    pub fn enabled(mut self, rule: Condition) -> Self {
        self.enabled_when = Some(rule);
        self
    }

    /// The control needs a platform feature.
    pub fn needs(mut self, feature: &'static str) -> Self {
        self.feature = Some(feature);
        self
    }

    /// Changing the control needs a restart.
    pub fn restarts(mut self) -> Self {
        self.restart = true;
        self
    }

    /// A number box moves by `step`.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// A check box shows the opposite of the stored flag.
    pub fn inverted(mut self) -> Self {
        // Only a check box has an inverted view
        if let ControlKind::Check { invert } = &mut self.kind {
            *invert = true;
        }
        self
    }

    /// The control belongs to the listed platforms only.
    pub fn on(mut self, platforms: &'static [&'static str]) -> Self {
        self.platforms = platforms;
        self
    }

    /// A button whose card is not built yet: it is drawn disabled, naming `card` as the reason.
    pub fn pending(mut self, card: &'static str) -> Self {
        // Only a button can wait for a card
        if matches!(self.kind, ControlKind::Action { .. }) {
            self.pending = Some(card);
        }
        self
    }

    /// The control has a fixed hint.
    pub fn hinted(mut self) -> Self {
        self.hint = true;
        self
    }
}

/// A card of controls.
pub fn card(id: &'static str, controls: Vec<Control>) -> Card {
    Card { id, controls }
}

/// A page of cards.
pub fn page(id: &'static str, cards: Vec<Card>) -> Page {
    Page {
        id,
        cards,
        parent: None,
    }
}

impl Page {
    /// Lists the page under another one in the navigation tree.
    pub fn child_of(mut self, parent: &'static str) -> Self {
        self.parent = Some(parent);
        self
    }
}

/// A combo over explicit `(value, label)` choices (the original shows its own text, not the member name).
pub fn select_labelled(id: &'static str, path: &'static str, choices: &[(&str, &str)]) -> Control {
    let options = choices
        .iter()
        .map(|(value, label)| Choice {
            value: (*value).to_owned(),
            label: (*label).to_owned(),
        })
        .collect();
    control(
        id,
        Some(path),
        ControlKind::Select {
            options,
            numeric: false,
        },
    )
}
