//! A topic in the help window.

/// Registers one help topic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelpTopic {
    /// Unique id.
    pub id: &'static str,
    /// Translation key of the topic title.
    pub title_key: &'static str,
}
