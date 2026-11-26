//! User-facing text as data: a translation key plus named arguments (convention §10, R1-12).
//!
//! Original: none (the original builds strings inline). Ported from: `$TS errors/describe-error.ts`
//! (`ErrorDescription { key, params }`).

use serde::{Deserialize, Serialize};

/// One named argument of a [`Message`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MessageArg {
    /// Text such as a destination name or a permission kind.
    Text(String),
    /// A whole number such as an HTTP status or an exit code.
    Int(i64),
}

impl From<&str> for MessageArg {
    fn from(value: &str) -> Self {
        MessageArg::Text(value.to_owned())
    }
}

impl From<String> for MessageArg {
    fn from(value: String) -> Self {
        MessageArg::Text(value)
    }
}

impl From<i64> for MessageArg {
    fn from(value: i64) -> Self {
        MessageArg::Int(value)
    }
}

impl From<u32> for MessageArg {
    fn from(value: u32) -> Self {
        MessageArg::Int(i64::from(value))
    }
}

/// User text, translated by the UI: a stable key and ordered named arguments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// Stable translation key, e.g. `error.cancelled`.
    pub key: String,
    /// Named arguments in declaration order.
    pub args: Vec<(String, MessageArg)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_round_trips_through_json() {
        // Criterion: control-channel JSON keeps text and numbers apart.
        let m = Message {
            key: "k".into(),
            args: vec![("a".into(), "x".into()), ("b".into(), 3u32.into())],
        };
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Message>(&json).unwrap(), m);
    }
}
