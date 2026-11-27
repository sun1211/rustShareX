//! Start-up gate of the control channel (App. D §2).
//!
//! Original: none. Ported from: `$TS` `SHAREX_E2E`/`__sharexTest` switches. The app listens only when both
//! `SHAREX_CONTROL_PORT` and `SHAREX_CONTROL_TOKEN` are set, so a normal run never opens a port.

/// Variable holding the TCP port.
pub const PORT_VAR: &str = "SHAREX_CONTROL_PORT";
/// Variable holding the shared secret.
pub const TOKEN_VAR: &str = "SHAREX_CONTROL_TOKEN";

/// Where to listen and what to expect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlConfig {
    /// Loopback port.
    pub port: u16,
    /// The `auth` token.
    pub token: String,
}

impl ControlConfig {
    /// Reads both variables through `get`; `None` unless both are set, the port is 1..=65535 and the token is not empty.
    pub fn from_env(get: &dyn Fn(&str) -> Option<String>) -> Option<Self> {
        // A missing or unparsable port means no listener
        let port: u16 = get(PORT_VAR)?.trim().parse().ok()?;
        // A missing or empty token means no listener: an open port without a secret is never allowed
        let token = get(TOKEN_VAR).filter(|t| !t.is_empty())?;
        // Port 0 would listen somewhere the client cannot know
        if port == 0 {
            return None;
        }
        Some(Self { port, token })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lookup over fixed pairs.
    fn lookup(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn both_variables_enable_the_listener() {
        // Port and token present
        let config = ControlConfig::from_env(&lookup(&[(PORT_VAR, "47631"), (TOKEN_VAR, "t")]));
        assert_eq!(
            config,
            Some(ControlConfig {
                port: 47631,
                token: "t".to_owned()
            })
        );
    }

    #[test]
    fn a_missing_or_bad_value_disables_it() {
        // No token, no port, an empty token, a bad port and port zero all give none
        assert_eq!(ControlConfig::from_env(&lookup(&[(PORT_VAR, "47631")])), None);
        assert_eq!(ControlConfig::from_env(&lookup(&[(TOKEN_VAR, "t")])), None);
        assert_eq!(
            ControlConfig::from_env(&lookup(&[(PORT_VAR, "47631"), (TOKEN_VAR, "")])),
            None
        );
        assert_eq!(
            ControlConfig::from_env(&lookup(&[(PORT_VAR, "abc"), (TOKEN_VAR, "t")])),
            None
        );
        assert_eq!(
            ControlConfig::from_env(&lookup(&[(PORT_VAR, "0"), (TOKEN_VAR, "t")])),
            None
        );
    }
}
