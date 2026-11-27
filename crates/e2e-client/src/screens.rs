//! Helpers every screen suite shares (`$TS` `support/screens.ts`): a screen's root id and its controls by id.

use serde_json::Value;

/// The accessibility id of a screen root: `S-SHELL-01` is `s-shell-01`.
pub fn screen_root(screen_id: &str) -> String {
    screen_id.to_lowercase()
}

/// Every accessibility id in an inspect reply, in tree order (the screen's control inventory).
pub fn test_ids_in(inspect: &Value) -> Vec<String> {
    inspect["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| node["id"].as_str())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Every non-empty text (label or value) in an inspect reply, in tree order.
pub fn texts_in(inspect: &Value) -> Vec<String> {
    inspect["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        // A node shows its text as the label or as the value
        .flat_map(|node| [node["label"].as_str(), node["value"].as_str()])
        .flatten()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The y of a node's top edge is the second bound (`[x0, y0, x1, y1]`).
pub fn top_of(inspect: &Value, id: &str) -> Option<f64> {
    inspect["nodes"]
        .as_array()?
        .iter()
        .find(|node| node["id"].as_str() == Some(id))
        .and_then(|node| node["bounds"][1].as_f64())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Texts come from labels and values; empty ones are skipped.
    #[test]
    fn texts_in_reads_labels_and_values() {
        let tree = json!({"nodes": [{"label": "A", "value": null}, {"label": "", "value": "B"}]});
        assert_eq!(texts_in(&tree), vec!["A".to_owned(), "B".to_owned()]);
    }

    /// A node without bounds has no position.
    #[test]
    fn top_of_is_none_without_bounds() {
        let tree = json!({"nodes": [{"id": "x"}]});
        assert_eq!(top_of(&tree, "x"), None);
    }
}

/// The light or dark theme of a visual comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Light theme.
    Light,
    /// Dark theme.
    Dark,
}

impl Theme {
    /// The name used in baseline file names.
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}
