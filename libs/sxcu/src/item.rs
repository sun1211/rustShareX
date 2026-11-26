//! The item of a `.sxcu` file and its reader and writer.
//!
//! Original: `CustomUploaderItem`, `CustomUploaderDestinationType`. Ported from: `$TS item.ts`, `sxcu.ts`.

use regex::Regex;
use sx_sharex_json::{Eol, Object, Value, WriteOptions, read_json, write_json};

use crate::error::SxcuError;

/// The request body kinds (`CustomUploaderBody`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Body {
    /// No body.
    #[default]
    None,
    /// `multipart/form-data`.
    MultipartFormData,
    /// `application/x-www-form-urlencoded`.
    FormUrlEncoded,
    /// `application/json`.
    Json,
    /// `application/xml`.
    Xml,
    /// The raw file.
    Binary,
}

impl Body {
    /// The enum order of the original (numeric files use it).
    const ALL: [Body; 6] = [
        Body::None,
        Body::MultipartFormData,
        Body::FormUrlEncoded,
        Body::Json,
        Body::Xml,
        Body::Binary,
    ];

    /// The name written in a file.
    pub fn name(self) -> &'static str {
        match self {
            Body::None => "None",
            Body::MultipartFormData => "MultipartFormData",
            Body::FormUrlEncoded => "FormURLEncoded",
            Body::Json => "JSON",
            Body::Xml => "XML",
            Body::Binary => "Binary",
        }
    }
}

/// What a custom uploader can be used as (`CustomUploaderDestinationType`, one bit each in this order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DestinationFlag {
    /// Image uploader.
    ImageUploader,
    /// Text uploader.
    TextUploader,
    /// File uploader.
    FileUploader,
    /// URL shortener.
    UrlShortener,
    /// URL sharing service.
    UrlSharingService,
}

impl DestinationFlag {
    /// All flags in bit order.
    pub const ALL: [DestinationFlag; 5] = [
        DestinationFlag::ImageUploader,
        DestinationFlag::TextUploader,
        DestinationFlag::FileUploader,
        DestinationFlag::UrlShortener,
        DestinationFlag::UrlSharingService,
    ];

    /// The name written in a file.
    pub fn name(self) -> &'static str {
        match self {
            DestinationFlag::ImageUploader => "ImageUploader",
            DestinationFlag::TextUploader => "TextUploader",
            DestinationFlag::FileUploader => "FileUploader",
            DestinationFlag::UrlShortener => "URLShortener",
            DestinationFlag::UrlSharingService => "URLSharingService",
        }
    }

    /// The bit of the flag.
    pub fn bit(self) -> u8 {
        match self {
            DestinationFlag::ImageUploader => 1,
            DestinationFlag::TextUploader => 2,
            DestinationFlag::FileUploader => 4,
            DestinationFlag::UrlShortener => 8,
            DestinationFlag::UrlSharingService => 16,
        }
    }
}

/// `None` or `A, B` in bit order.
pub fn format_destination_flags(mask: u8) -> String {
    let names: Vec<&str> = DestinationFlag::ALL
        .iter()
        .filter(|f| mask & f.bit() != 0)
        .map(|f| f.name())
        .collect();
    // No bit set is the original's `None`
    if names.is_empty() {
        "None".to_owned()
    } else {
        names.join(", ")
    }
}

/// One custom uploader (a `.sxcu` file).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The ShareX version that wrote the file.
    pub version: Option<String>,
    /// The display name.
    pub name: String,
    /// The destination bit mask.
    pub destination_type: u8,
    /// The HTTP method.
    pub request_method: String,
    /// The request URL template.
    pub request_url: String,
    /// Query parameters (name, template).
    pub parameters: Vec<(String, String)>,
    /// Headers (name, template).
    pub headers: Vec<(String, String)>,
    /// The body kind.
    pub body: Body,
    /// Form arguments (name, template).
    pub arguments: Vec<(String, String)>,
    /// The multipart name of the file part.
    pub file_form_name: String,
    /// The JSON or XML body template.
    pub data: String,
    /// The result URL template.
    pub url: String,
    /// The thumbnail URL template.
    pub thumbnail_url: String,
    /// The deletion URL template.
    pub deletion_url: String,
    /// The error message template.
    pub error_message: String,
    /// Keys this version does not know; they are written back untouched.
    pub extra: Object,
}

impl Default for Item {
    fn default() -> Self {
        Item {
            version: None,
            name: String::new(),
            destination_type: 0,
            request_method: "POST".to_owned(),
            request_url: String::new(),
            parameters: Vec::new(),
            headers: Vec::new(),
            body: Body::None,
            arguments: Vec::new(),
            file_form_name: String::new(),
            data: String::new(),
            url: String::new(),
            thumbnail_url: String::new(),
            deletion_url: String::new(),
            error_message: String::new(),
            extra: Object::new(),
        }
    }
}

impl Item {
    /// Whether the destination mask has `flag`.
    pub fn has_destination(&self, flag: DestinationFlag) -> bool {
        self.destination_type & flag.bit() != 0
    }

    /// The name, else the host of the request URL, else `Name`.
    pub fn display_name(&self) -> String {
        // An explicit name wins
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let host = host_name_of_url(&self.request_url);
        // Then the host, then the placeholder
        if host.is_empty() { "Name".to_owned() } else { host }
    }

    /// `<display name>.sxcu`.
    pub fn file_name(&self) -> String {
        format!("{}.sxcu", self.display_name())
    }
}

/// The host of an absolute URL without a leading `www.`; any other text is returned as it is.
pub fn host_name_of_url(url: &str) -> String {
    // Matches the authority of an absolute URL
    let host = Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.-]*://([^/?#:]+)")
        .ok()
        .and_then(|re| {
            re.captures(url)
                .and_then(|c| c.get(1).map(|m| m.as_str().to_owned()))
        });
    // The host comes from the authority, or the whole text is kept
    match host {
        // A leading `www.` is not part of the name
        Some(host) => host.strip_prefix("www.").map_or(host.clone(), str::to_owned),
        None => url.to_owned(),
    }
}

/// A scalar as the text Newtonsoft would put in a string property.
fn scalar_text(value: &Value) -> Option<String> {
    // Only scalars have a text form
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => {
            // .NET writes booleans capitalised
            let text = if *flag { "True" } else { "False" };
            Some(text.to_owned())
        }
        Value::Number(number) => Some(number.text().to_owned()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// A string dictionary; null values and non-scalars are dropped.
fn read_pairs(value: &Value) -> Vec<(String, String)> {
    // Anything but an object is an empty dictionary
    let Some(object) = value.as_object() else {
        // Nothing to read
        return Vec::new();
    };
    object
        .iter()
        .filter_map(|(key, v)| scalar_text(v).map(|text| (key.to_owned(), text)))
        .collect()
}

/// The destination mask of a string (`A, B`) or a number.
fn read_destination(value: &Value) -> u8 {
    // A number is the mask, a string lists the flags
    match value {
        Value::Number(number) => number.as_u64().map_or(0, |n| u8::try_from(n & 31).unwrap_or(0)),
        Value::String(text) => text.split(',').fold(0u8, |mask, part| {
            let part = part.trim();
            // A part is a flag name (any case) or a number
            let bit = DestinationFlag::ALL
                .iter()
                .find(|f| f.name().eq_ignore_ascii_case(part))
                .map_or_else(|| part.parse::<u8>().map_or(0, |n| n & 31), |f| f.bit());
            mask | bit
        }),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => 0,
    }
}

/// The body of a string name or a number.
fn read_body(value: &Value) -> Body {
    match value {
        Value::String(text) => Body::ALL
            .iter()
            .copied()
            .find(|b| b.name().eq_ignore_ascii_case(text.trim()))
            .unwrap_or(Body::None),
        Value::Number(number) => number
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .and_then(|n| Body::ALL.get(n).copied())
            .unwrap_or(Body::None),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => Body::None,
    }
}

/// Reads a `.sxcu` file (comments, trailing commas and case-insensitive keys are tolerated).
pub fn decode_sxcu(text: &str) -> Result<Item, SxcuError> {
    let value = read_json(text).map_err(|e| SxcuError::Unsupported(e.to_string()))?;
    // The root must be an object
    let Some(object) = value.as_object() else {
        return Err(SxcuError::Unsupported(
            "A custom uploader file must be a JSON object.".to_owned(),
        ));
    };
    let mut item = Item::default();
    let mut seen: Vec<String> = Vec::new();
    // Each key fills its field; the first spelling of a key wins, unknown keys are kept
    for (key, v) in object.iter() {
        let lower = key.to_ascii_lowercase();
        // Newtonsoft matches the first property, so a repeated spelling is ignored
        if seen.contains(&lower) {
            continue;
        }
        let text_of = || scalar_text(v).unwrap_or_default();
        // The key picks the field (case-insensitively)
        match lower.as_str() {
            "version" => item.version = scalar_text(v),
            "name" => item.name = text_of(),
            "destinationtype" => item.destination_type = read_destination(v),
            "requestmethod" => {
                item.request_method = scalar_text(v)
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "POST".to_owned())
            }
            "requesturl" => item.request_url = text_of(),
            "parameters" => item.parameters = read_pairs(v),
            "headers" => item.headers = read_pairs(v),
            "body" => item.body = read_body(v),
            "arguments" => item.arguments = read_pairs(v),
            "fileformname" => item.file_form_name = text_of(),
            "data" => item.data = text_of(),
            "url" => item.url = text_of(),
            "thumbnailurl" => item.thumbnail_url = text_of(),
            "deletionurl" => item.deletion_url = text_of(),
            "errormessage" => item.error_message = text_of(),
            // Unknown keys are kept for the writer
            _ => {
                item.extra.insert(key, v.clone());
                continue;
            }
        }
        seen.push(lower);
    }
    Ok(item)
}

/// A string dictionary as a JSON object.
fn pairs_value(pairs: &[(String, String)]) -> Value {
    let mut object = Object::new();
    // Each pair becomes a string member
    for (key, value) in pairs {
        object.insert(key.clone(), Value::String(value.clone()));
    }
    Value::Object(object)
}

/// Writes the item in the original's property order, leaving out what is empty or default.
pub fn encode_sxcu(item: &Item) -> Result<String, SxcuError> {
    let mut out = Object::new();
    let text = |s: &str| Value::String(s.to_owned());
    // The version is written when present
    if let Some(version) = item.version.as_deref().filter(|v| !v.is_empty()) {
        out.insert("Version", text(version));
    }
    // The name is left out when it only repeats the host
    if !item.name.is_empty() && item.name != host_name_of_url(&item.request_url) {
        out.insert("Name", text(&item.name));
    }
    // No destination is left out
    if item.destination_type != 0 {
        out.insert(
            "DestinationType",
            text(&format_destination_flags(item.destination_type)),
        );
    }
    out.insert("RequestMethod", text(&item.request_method));
    // An empty request URL is left out
    if !item.request_url.is_empty() {
        out.insert("RequestURL", text(&item.request_url));
    }
    // Parameters and headers only when there are some
    if !item.parameters.is_empty() {
        out.insert("Parameters", pairs_value(&item.parameters));
    }
    // Headers likewise
    if !item.headers.is_empty() {
        out.insert("Headers", pairs_value(&item.headers));
    }
    // The body kind decides which request fields are written
    if item.body != Body::None {
        out.insert("Body", text(item.body.name()));
    }
    // Arguments belong to the two form bodies
    if matches!(item.body, Body::MultipartFormData | Body::FormUrlEncoded) && !item.arguments.is_empty() {
        out.insert("Arguments", pairs_value(&item.arguments));
    }
    // The file part name belongs to multipart
    if item.body == Body::MultipartFormData && !item.file_form_name.is_empty() {
        out.insert("FileFormName", text(&item.file_form_name));
    }
    // The data template belongs to JSON and XML
    if matches!(item.body, Body::Json | Body::Xml) && !item.data.is_empty() {
        out.insert("Data", text(&item.data));
    }
    // Response templates are written only when set
    for (key, value) in [
        ("URL", &item.url),
        ("ThumbnailURL", &item.thumbnail_url),
        ("DeletionURL", &item.deletion_url),
        ("ErrorMessage", &item.error_message),
    ] {
        // An empty template is not written
        if !value.is_empty() {
            out.insert(key, text(value));
        }
    }
    // Unknown keys go last
    for (key, value) in item.extra.iter() {
        out.insert(key, value.clone());
    }
    write_json(&Value::Object(out), WriteOptions { eol: Eol::Lf })
        .map_err(|e| SxcuError::Unsupported(e.to_string()))
}
