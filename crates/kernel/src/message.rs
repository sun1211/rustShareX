//! Builder and lookup helpers for [`Message`] (the type itself is data in `sx-contracts`).
//!
//! Original: none. Ported from: `$TS errors/describe-error.ts` (`ErrorDescription`).

use sx_contracts::message::{Message, MessageArg};

/// A message without arguments.
pub fn message(key: &str) -> Message {
    Message {
        key: key.to_owned(),
        args: Vec::new(),
    }
}

/// Builder-style helpers for [`Message`].
pub trait MessageExt: Sized {
    /// Adds one named argument.
    #[must_use]
    fn with(self, name: &str, value: impl Into<MessageArg>) -> Self;
    /// The argument called `name`, if present.
    fn arg(&self, name: &str) -> Option<&MessageArg>;
}

impl MessageExt for Message {
    fn with(mut self, name: &str, value: impl Into<MessageArg>) -> Self {
        // Arguments keep the order they were added in.
        self.args.push((name.to_owned(), value.into()));
        self
    }

    fn arg(&self, name: &str) -> Option<&MessageArg> {
        self.args.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_keeps_order_and_lookup_works() {
        // Criterion: arguments keep their order; a missing one is None.
        let m = message("error.upload")
            .with("destination", "imgur")
            .with("status", 500u32);
        assert_eq!(m.args[0].0, "destination");
        assert_eq!(m.arg("status"), Some(&MessageArg::Int(500)));
        assert_eq!(m.arg("nope"), None);
    }
}
