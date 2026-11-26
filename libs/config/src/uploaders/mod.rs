//! UploadersConfig support: the secret split and the machine-specific file name (R2-04).

pub mod file_name;
pub mod secrets;

pub use file_name::{UploadersFile, UploadersFileRequest, resolve_uploaders_config_file, sanitize_file_name};
pub use secrets::{Split, join_secrets, list_secret_paths, split_secrets};
