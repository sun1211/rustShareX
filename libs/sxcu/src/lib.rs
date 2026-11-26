//! The custom uploader (`.sxcu`) engine: the item model and file format, backward compatibility, secrets, the
//! template syntax with its 14 functions, JSONPath / XPath / .NET-style regex, and request and response mapping.
//! It is sans-IO: nothing here sends a request; the caller supplies the response and the prompts.
//!
//! Original: `CustomUploader/*`, `ShareXSyntaxParser`. Ported from: `$TS packages/core/src/features/custom-uploader/`.
#![forbid(unsafe_code)]
#![deny(clippy::indexing_slicing)]

mod compat;
mod error;
mod functions;
mod import;
mod item;
mod jsonpath;
mod request;
mod response;
mod secrets;
mod syntax;
mod xpath;

pub use compat::{
    check_backward_compatibility, compare_version, migrate_old_syntax, move_query_to_parameters,
};
pub use error::SxcuError;
pub use functions::{FUNCTION_NAMES, NoPrompts, ParserOptions, Prompts, ResponseInfo, parse_template};
pub use import::{PreparedImport, prepare_import};
pub use item::{
    Body, DestinationFlag, Item, decode_sxcu, encode_sxcu, format_destination_flags, host_name_of_url,
};
pub use jsonpath::select_token;
pub use request::{
    Env, InputValues, content_type, file_form_name, request_arguments, request_data, request_headers,
    request_url,
};
pub use response::{ParsedResponse, parse_response, try_parse_response};
pub use secrets::{SecretGroup, extract_secrets, has_inline_secrets, inline_secrets, is_secret_name};
pub use syntax::parse_syntax;
