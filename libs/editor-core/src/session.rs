//! Pure session helpers of the editor (start screen, recent files, after-task behaviour).

/// Recent image files with their cap (`MaxRecentImageFiles`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFiles {
    /// Newest first.
    pub files: Vec<String>,
    /// Most files kept.
    pub max: usize,
}

/// What to do after a task action finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskActionOutcome {
    /// Show the action's notification.
    pub notify: bool,
    /// Close the editor.
    pub close: bool,
}

/// Original: `SubmitUrl`: an absolute http or https URL with a host.
#[must_use]
pub fn is_http_url(text: &str) -> bool {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    // Only web schemes can be downloaded
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        // Not a web scheme
        return false;
    };
    // The authority ends at the first path, query or fragment mark
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // A host is required and may not contain whitespace
    !authority.is_empty() && !authority.chars().any(char::is_whitespace)
}

/// Original: `PrepareStartScreenUrlInputAsync`: prefill only with an http(s) URL from the clipboard.
#[must_use]
pub fn start_screen_url_from_clipboard(clipboard_text: Option<&str>) -> String {
    let text = clipboard_text.unwrap_or("").trim();
    // Anything else leaves the box empty
    if !text.is_empty() && is_http_url(text) {
        return text.to_string();
    }
    String::new()
}

/// Original: `CanSubmitUrl`: Load is enabled with text while nothing loads.
#[must_use]
pub fn can_submit_start_screen_url(url: &str, loading: bool) -> bool {
    !loading && !url.trim().is_empty()
}

/// Original: `AddRecentImageFile`: newest first, no duplicates, capped.
#[must_use]
pub fn add_recent_image_file(recent: &RecentFiles, path: &str) -> RecentFiles {
    // A picture without a file is not remembered
    if path.trim().is_empty() {
        return recent.clone();
    }
    let mut files = vec![path.to_string()];
    files.extend(recent.files.iter().filter(|p| p.as_str() != path).cloned());
    files.truncate(recent.max);
    RecentFiles {
        files,
        max: recent.max,
    }
}

/// Original: `RemoveRecentImageFile`: unknown paths change nothing.
#[must_use]
pub fn remove_recent_image_file(recent: &RecentFiles, path: &str) -> RecentFiles {
    // Nothing to save for an unknown path
    if !recent.files.iter().any(|p| p == path) {
        return recent.clone();
    }
    RecentFiles {
        files: recent
            .files
            .iter()
            .filter(|p| p.as_str() != path)
            .cloned()
            .collect(),
        max: recent.max,
    }
}

/// After a task action: notify, or close without a notification when auto-close is on; nothing when it did not happen.
#[must_use]
pub fn task_action_outcome(auto_close_editor_on_task: bool, done: bool) -> TaskActionOutcome {
    // Cancelled dialogs do nothing
    if !done {
        return TaskActionOutcome {
            notify: false,
            close: false,
        };
    }
    TaskActionOutcome {
        notify: !auto_close_editor_on_task,
        close: auto_close_editor_on_task,
    }
}

/// Original: `QueueAutoCopyImageToClipboard`: only with the option on and a picture open.
#[must_use]
pub fn should_auto_copy(auto_copy_image_to_clipboard: bool, has_image: bool) -> bool {
    auto_copy_image_to_clipboard && has_image
}

/// Original: `EditorView.OnLoadFromUrlRequested`: the download gives up after this many milliseconds.
pub const IMAGE_DOWNLOAD_TIMEOUT_MS: u64 = 30_000;

/// A GET request of the editor's URL download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// The address (trimmed).
    pub url: String,
    /// The `User-Agent` header.
    pub user_agent: String,
    /// Gives up after this many milliseconds.
    pub timeout_ms: u64,
    /// Redirects are followed.
    pub follow_redirects: bool,
}

/// The answer to an [`HttpRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    /// The HTTP status code.
    pub status: u16,
    /// The body.
    pub body: Vec<u8>,
}

/// The HTTP client the editor downloads pictures with (the host's network layer; faked in tests).
pub trait HttpGet {
    /// Sends the request; an `Err` is a network error or timeout with its message.
    fn get(&self, request: &HttpRequest) -> Result<HttpReply, String>;
}

/// The outcome of a picture download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageDownloadResult {
    /// The bytes of the body, for the editor to decode.
    Ok(Vec<u8>),
    /// The box did not hold an http(s) URL; nothing was requested.
    InvalidUrl,
    /// The request or the status failed, with the message to show.
    Failed(String),
}

/// Original: `EditorView.OnLoadFromUrlRequested`: GET with a 30 s timeout and the `ShareX` user agent; a non-success status is an
/// error ("Response status code does not indicate success: 404."). The caller decodes the bytes.
#[must_use]
pub fn download_editor_image(http: &dyn HttpGet, url: &str) -> ImageDownloadResult {
    let target = url.trim();
    // 1. The box is validated before any request
    if !is_http_url(target) {
        return ImageDownloadResult::InvalidUrl;
    }
    let request = HttpRequest {
        url: target.to_string(),
        user_agent: "ShareX".to_string(),
        timeout_ms: IMAGE_DOWNLOAD_TIMEOUT_MS,
        follow_redirects: true,
    };
    // 2. Network errors and timeouts become their message
    let reply = match http.get(&request) {
        Ok(reply) => reply,
        Err(message) => return ImageDownloadResult::Failed(message),
    };
    // 3. Original: `EnsureSuccessStatusCode`: only 2xx bodies are pictures
    if !(200..=299).contains(&reply.status) {
        return ImageDownloadResult::Failed(format!(
            "Response status code does not indicate success: {}.",
            reply.status
        ));
    }
    ImageDownloadResult::Ok(reply.body)
}

/// Where the editor saves a picture that has no path, and the counter value for the host to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultSavePath {
    /// The full path.
    pub path: String,
    /// The name parser's auto-increment number after this name (`%i`).
    pub auto_increment_number: i64,
}

/// The naming rules behind the default save path: the task's image format, the screenshots folder and the file name pattern.
/// The host implements it over the name parser and the folder rules; the editor only combines them.
pub trait SavePathSource {
    /// The task's image format name (`PNG`, `JPEG`, ...).
    fn image_format(&self) -> String;
    /// The folder screenshots go to.
    fn screenshots_folder(&self) -> String;
    /// The file name for an extension (without the dot) and the picture size (`%width`, `%height`), with the new counter value.
    fn file_name(&self, extension: &str, size: Option<(u32, u32)>) -> (String, i64);
    /// Joins a folder and a file name with the platform's separator.
    fn join(&self, folder: &str, file: &str) -> String;
}

/// Original: `TaskHelpers.AnnotateImageModern` `SaveImageRequested`: a picture without a path is saved into the screenshots folder
/// under the name pattern with the `ImageFormat` extension (also the start path of Save as).
#[must_use]
pub fn editor_default_save_path(source: &dyn SavePathSource, size: Option<(u32, u32)>) -> DefaultSavePath {
    // 1. The extension of the task's image format (JPEG is written .jpg); unknown formats are PNG
    let extension = match source.image_format().to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "jpg",
        "gif" => "gif",
        "bmp" => "bmp",
        _ => "png",
    };
    // 2. Name from the pattern, folder from the screenshots rules
    let (file, auto_increment_number) = source.file_name(extension, size);
    DefaultSavePath {
        path: source.join(&source.screenshots_folder(), &file),
        auto_increment_number,
    }
}
