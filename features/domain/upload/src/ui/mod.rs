//! The destination settings window (S-DEST-01), the authorization window of the browser sign-in (S-DEST-02, `oauth`) and the custom
//! uploader settings window (S-CU-01, the `custom*` parts). `logic` holds the decisions, `model` the data the parts share, `render*`
//! draw, and `window` connects them to the shell.

pub mod custom;
pub mod custom_kv;
pub mod custom_logic;
pub mod custom_model;
pub mod custom_overlays;
pub mod custom_render;
pub mod custom_sections;
pub mod logic;
pub mod model;
pub mod oauth;
pub mod render;
pub mod render_account;
pub mod render_lists;
pub mod render_service;
pub mod window;

pub use custom::CustomUploaderSettingsWindow;
pub use oauth::OAuthListenerWindow;
pub use window::DestinationSettingsWindow;
