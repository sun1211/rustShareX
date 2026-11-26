//! The slice of uploader settings other features read.

use crate::ids::DestinationId;
use serde::{Deserialize, Serialize};

/// Which destinations are configured and chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadersConfigView {
    /// Destination used for images.
    pub image_destination: Option<DestinationId>,
    /// Destination used for text.
    pub text_destination: Option<DestinationId>,
    /// Destination used for other files.
    pub file_destination: Option<DestinationId>,
}
