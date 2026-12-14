//! What a tool says to the user, shown as a toast (the original's `ShowTip`).
//!
//! Original: the tools tell the user the outcome with a message box or a balloon tip. Ported from: `$TS`
//! `apps/desktop/src/main/index.ts:997` (`notify: notifications.showTip(text, general)`): a tip is a toast without a task,
//! drawn with the user's `GeneralSettings`.

use crate::toolbar_host::LateSender;
use serde_json::json;
use std::sync::{Arc, OnceLock};
use sx_feature_tasks::pipeline::Pipeline;

/// Posts the messages of the OCR, data and screen tools as `notifications.show_tip`.
pub struct TipSink {
    /// The shell's inbox, set once the shell exists; a tip said before that is dropped.
    sender: Arc<LateSender>,
    /// The pipeline, set once it exists: it holds the user's toast settings as the settings hook last read them.
    pipeline: OnceLock<Arc<Pipeline>>,
}

impl TipSink {
    /// A sink that posts through `sender`.
    pub fn new(sender: Arc<LateSender>) -> Self {
        Self {
            sender,
            pipeline: OnceLock::new(),
        }
    }

    /// Gives the sink the pipeline whose notification settings the tips follow.
    pub fn attach(&self, pipeline: Arc<Pipeline>) {
        // A second attach keeps the first pipeline
        let _ = self.pipeline.set(pipeline);
    }

    /// Shows `text` as a tip; an empty text says nothing.
    pub fn say(&self, text: &str) {
        // A tool with nothing to report must not open an empty toast
        if text.is_empty() {
            return;
        }
        // The user's toast settings (placement, duration, buttons); the defaults until the pipeline is attached
        let settings = self
            .pipeline
            .get()
            .map_or_else(|| json!({}), |p| p.settings().notification);
        self.sender.post(
            "notifications.show_tip",
            json!({ "text": text, "settings": settings }),
        );
    }
}
