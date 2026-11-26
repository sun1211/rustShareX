//! Task and step vocabulary shared by every planner: job kinds, statuses, data types and the step lists the executor
//! runs (the executor is R4; here they are plain data).

/// What a task does (`$ORIG TaskJob`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskJob {
    /// A capture "job" (image taken by the app).
    Job,
    /// Upload of in-memory data.
    DataUpload,
    /// Upload of a file.
    FileUpload,
    /// Upload of text.
    TextUpload,
    /// URL shortening only.
    ShortenUrl,
    /// URL sharing only.
    ShareUrl,
    /// Download only.
    Download,
    /// Download, then upload.
    DownloadUpload,
}

/// Lifecycle of a task (`$ORIG TaskStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskStatus {
    /// Waiting in the queue.
    InQueue,
    /// Preparing.
    Preparing,
    /// Running.
    Working,
    /// A stop was requested.
    Stopping,
    /// Stopped by the user.
    Stopped,
    /// Finished with errors.
    Failed,
    /// Finished successfully.
    Completed,
    /// Loaded from history.
    History,
}

/// Kind of data a task carries (`$ORIG EDataType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DataType {
    /// An image.
    Image,
    /// Text.
    Text,
    /// Any other file.
    File,
}

/// One step of the after-capture stage, in execution order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterCaptureStep {
    /// Beautify the image.
    Beautify,
    /// Apply the image effects.
    ImageEffects,
    /// Open the annotation editor.
    Annotate,
    /// Copy the image to the clipboard.
    CopyImage,
    /// Pin the image to the screen.
    Pin,
    /// Print the image.
    Print,
    /// Encode once into the upload stream.
    Encode,
    /// Save to the configured folder.
    SaveFile,
    /// Save through a dialog.
    SaveWithDialog,
    /// Write the thumbnail.
    SaveThumbnail,
    /// X2: write the encoded image to the recovery folder when nothing is on disk yet.
    PersistRecovery,
}

impl AfterCaptureStep {
    /// The kebab-case name the `$TS` plans use.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        // One name per step
        match self {
            Self::Beautify => "beautify",
            Self::ImageEffects => "image-effects",
            Self::Annotate => "annotate",
            Self::CopyImage => "copy-image",
            Self::Pin => "pin",
            Self::Print => "print",
            Self::Encode => "encode",
            Self::SaveFile => "save-file",
            Self::SaveWithDialog => "save-with-dialog",
            Self::SaveThumbnail => "save-thumbnail",
            Self::PersistRecovery => "persist-recovery",
        }
    }
}

/// One step that runs on the saved file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileJobStep {
    /// Run the active external programs.
    RunActions,
    /// Put the file on the clipboard.
    CopyFile,
    /// Put the file path on the clipboard.
    CopyFilePath,
    /// Put the folder path on the clipboard.
    CopyFolderPath,
    /// Reveal the file in the file manager.
    ShowInExplorer,
    /// Analyse the image.
    AnalyzeImage,
    /// Scan the image for a QR code.
    ScanQrCode,
}

impl FileJobStep {
    /// The kebab-case name the `$TS` plans use.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        // One name per step
        match self {
            Self::RunActions => "run-actions",
            Self::CopyFile => "copy-file",
            Self::CopyFilePath => "copy-file-path",
            Self::CopyFolderPath => "copy-folder-path",
            Self::ShowInExplorer => "show-in-explorer",
            Self::AnalyzeImage => "analyze-image",
            Self::ScanQrCode => "scan-qr-code",
        }
    }
}

/// One step that runs on the upload result URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterUploadStep {
    /// Rewrite the URL with the user's regex.
    UrlRegexReplace {
        /// Regex pattern.
        pattern: String,
        /// Replacement text.
        replacement: String,
    },
    /// Force the `https` scheme.
    ForceHttps,
    /// Shorten the URL.
    ShortenUrl,
    /// Share the URL.
    ShareUrl,
    /// Copy the URL.
    CopyUrl,
    /// Open the URL.
    OpenUrl,
    /// Show the URL as a QR code.
    ShowQrCode,
}

impl AfterUploadStep {
    /// The kebab-case name the `$TS` plans use.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        // One name per step
        match self {
            Self::UrlRegexReplace { .. } => "url-regex-replace",
            Self::ForceHttps => "force-https",
            Self::ShortenUrl => "shorten-url",
            Self::ShareUrl => "share-url",
            Self::CopyUrl => "copy-url",
            Self::OpenUrl => "open-url",
            Self::ShowQrCode => "show-qr-code",
        }
    }
}

/// One step of a task's worker thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskThreadStep {
    /// Clear the clipboard before an upload.
    ClearClipboard,
    /// Download the source.
    Download,
    /// The after-capture stage.
    AfterCapture(Vec<AfterCaptureStep>),
    /// The file jobs.
    FileJobs(Vec<FileJobStep>),
    /// The text-task steps.
    TextJobs {
        /// Save the text as a file.
        save_as_file: bool,
    },
    /// OCR after saving.
    Ocr,
    /// Rewind the upload stream.
    RewindStream,
}

impl TaskThreadStep {
    /// The kebab-case name the `$TS` plans use.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        // One name per step
        match self {
            Self::ClearClipboard => "clear-clipboard",
            Self::Download => "download",
            Self::AfterCapture(_) => "after-capture",
            Self::FileJobs(_) => "file-jobs",
            Self::TextJobs { .. } => "text-jobs",
            Self::Ocr => "ocr",
            Self::RewindStream => "rewind-stream",
        }
    }
}
