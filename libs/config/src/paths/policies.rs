//! System policies (registry on Windows, a JSON file on Linux): layering and lenient parsing.
//!
//! Original: `ShareX.HelpersLib.Policy`; X5. Ported from: `$TS .../settings/policies.ts`.
use sx_sharex_json::{Value, read_json};

/// One policy source; `None` means "not set there".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolicyLayer {
    /// Disables the update check.
    pub disable_update_check: Option<bool>,
    /// Disables uploading.
    pub disable_upload: Option<bool>,
    /// Disables logging.
    pub disable_logging: Option<bool>,
    /// Forces the personal folder.
    pub personal_path: Option<String>,
}

/// The policies in force after layering.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policies {
    /// The update check is disabled.
    pub disable_update_check: bool,
    /// Uploading is disabled.
    pub disable_upload: bool,
    /// Logging is disabled.
    pub disable_logging: bool,
    /// The forced personal folder.
    pub personal_path: Option<String>,
}

/// Machine policies win over user policies; an unset flag is false.
pub fn merge_policy_layers(machine: &PolicyLayer, user: &PolicyLayer) -> Policies {
    Policies {
        disable_update_check: machine
            .disable_update_check
            .or(user.disable_update_check)
            .unwrap_or(false),
        disable_upload: machine.disable_upload.or(user.disable_upload).unwrap_or(false),
        disable_logging: machine.disable_logging.or(user.disable_logging).unwrap_or(false),
        personal_path: machine
            .personal_path
            .clone()
            .or_else(|| user.personal_path.clone()),
    }
}

/// Reads the Linux policy file: anything that is not a JSON object, and every wrong-typed value, is ignored.
pub fn parse_policy_json(text: &str) -> PolicyLayer {
    // Bad JSON and non-objects are no policies
    let Ok(Value::Object(object)) = read_json(text) else {
        return PolicyLayer::default();
    };
    let flag = |key: &str| object.get(key).and_then(Value::as_bool);
    PolicyLayer {
        disable_update_check: flag("DisableUpdateCheck"),
        disable_upload: flag("DisableUpload"),
        disable_logging: flag("DisableLogging"),
        personal_path: object
            .get("PersonalPath")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

/// Reads policies from a platform source; no source or a failing one means no policies.
pub fn read_policies(source: Option<&dyn Fn() -> Result<PolicyLayer, String>>) -> PolicyLayer {
    // Platforms without a policy source have none
    let Some(read) = source else {
        return PolicyLayer::default();
    };
    // A failing source is treated like a missing one
    read().unwrap_or_default()
}
