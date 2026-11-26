//! Flag sets with the original bit values (Contract: settings files store the names or the mask).
//!
//! Original: `ShareX/Enums.cs` (`AfterCaptureTasks`, `AfterUploadTasks`, `ToastClickAction`, `FileExistAction`).
//! Ported from: `$TS domain/flags/`, `domain/models/generated/enums.ts`.
//! The text codec ("A, B" in bit order, "None" when empty, unknown names ignored) is behaviour and lives in the
//! `config` library (R2-14); the name tables below are its input.

use serde::{Deserialize, Serialize};

bitflags::bitflags! {
    /// What happens after a capture (22 flags, bit n is the n-th name of [`AFTER_CAPTURE_NAMES`]).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct AfterCaptureTasks: u32 {
        /// `ShowQuickTaskMenu`.
        const SHOW_QUICK_TASK_MENU = 1 << 0;
        /// `ShowAfterCaptureWindow`.
        const SHOW_AFTER_CAPTURE_WINDOW = 1 << 1;
        /// `BeautifyImage`.
        const BEAUTIFY_IMAGE = 1 << 2;
        /// `AddImageEffects`.
        const ADD_IMAGE_EFFECTS = 1 << 3;
        /// `AnnotateImage`.
        const ANNOTATE_IMAGE = 1 << 4;
        /// `CopyImageToClipboard`.
        const COPY_IMAGE_TO_CLIPBOARD = 1 << 5;
        /// `PinToScreen`.
        const PIN_TO_SCREEN = 1 << 6;
        /// `SendImageToPrinter`.
        const SEND_IMAGE_TO_PRINTER = 1 << 7;
        /// `SaveImageToFile`.
        const SAVE_IMAGE_TO_FILE = 1 << 8;
        /// `SaveImageToFileWithDialog`.
        const SAVE_IMAGE_TO_FILE_WITH_DIALOG = 1 << 9;
        /// `SaveThumbnailImageToFile`.
        const SAVE_THUMBNAIL_IMAGE_TO_FILE = 1 << 10;
        /// `PerformActions`.
        const PERFORM_ACTIONS = 1 << 11;
        /// `CopyFileToClipboard`.
        const COPY_FILE_TO_CLIPBOARD = 1 << 12;
        /// `CopyFilePathToClipboard`.
        const COPY_FILE_PATH_TO_CLIPBOARD = 1 << 13;
        /// `CopyFolderPathToClipboard`.
        const COPY_FOLDER_PATH_TO_CLIPBOARD = 1 << 14;
        /// `ShowInExplorer`.
        const SHOW_IN_EXPLORER = 1 << 15;
        /// `AnalyzeImage`.
        const ANALYZE_IMAGE = 1 << 16;
        /// `ScanQRCode`.
        const SCAN_QR_CODE = 1 << 17;
        /// `DoOCR`.
        const DO_OCR = 1 << 18;
        /// `ShowBeforeUploadWindow`.
        const SHOW_BEFORE_UPLOAD_WINDOW = 1 << 19;
        /// `UploadImageToHost`.
        const UPLOAD_IMAGE_TO_HOST = 1 << 20;
        /// `DeleteFile`.
        const DELETE_FILE = 1 << 21;
    }

    /// What happens after an upload (6 flags).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct AfterUploadTasks: u32 {
        /// `ShowAfterUploadWindow`.
        const SHOW_AFTER_UPLOAD_WINDOW = 1 << 0;
        /// `UseURLShortener`.
        const USE_URL_SHORTENER = 1 << 1;
        /// `ShareURL`.
        const SHARE_URL = 1 << 2;
        /// `CopyURLToClipboard`.
        const COPY_URL_TO_CLIPBOARD = 1 << 3;
        /// `OpenURL`.
        const OPEN_URL = 1 << 4;
        /// `ShowQRCode`.
        const SHOW_QR_CODE = 1 << 5;
    }
}

/// Flag names in bit order.
pub const AFTER_CAPTURE_NAMES: [&str; 22] = [
    "ShowQuickTaskMenu",
    "ShowAfterCaptureWindow",
    "BeautifyImage",
    "AddImageEffects",
    "AnnotateImage",
    "CopyImageToClipboard",
    "PinToScreen",
    "SendImageToPrinter",
    "SaveImageToFile",
    "SaveImageToFileWithDialog",
    "SaveThumbnailImageToFile",
    "PerformActions",
    "CopyFileToClipboard",
    "CopyFilePathToClipboard",
    "CopyFolderPathToClipboard",
    "ShowInExplorer",
    "AnalyzeImage",
    "ScanQRCode",
    "DoOCR",
    "ShowBeforeUploadWindow",
    "UploadImageToHost",
    "DeleteFile",
];
/// Flag names in bit order.
pub const AFTER_UPLOAD_NAMES: [&str; 6] = [
    "ShowAfterUploadWindow",
    "UseURLShortener",
    "ShareURL",
    "CopyURLToClipboard",
    "OpenURL",
    "ShowQRCode",
];

/// What clicking a toast does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToastClickAction {
    /// Close the toast.
    #[default]
    CloseNotification,
    /// Open the annotation editor.
    AnnotateImage,
    /// Copy the image.
    CopyImageToClipboard,
    /// Copy the file.
    CopyFile,
    /// Copy the file path.
    CopyFilePath,
    /// Copy the URL.
    CopyUrl,
    /// Open the file.
    OpenFile,
    /// Open the folder.
    OpenFolder,
    /// Open the URL.
    OpenUrl,
    /// Upload the file.
    Upload,
    /// Pin to screen.
    PinToScreen,
    /// Delete the file.
    DeleteFile,
}

/// What to do when the target file exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileExistAction {
    /// Ask the user.
    #[default]
    Ask,
    /// Replace the file.
    Overwrite,
    /// Pick a unique name.
    UniqueName,
    /// Cancel the operation.
    Cancel,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_22_after_capture_and_6_after_upload_flags() {
        assert_eq!(AFTER_CAPTURE_NAMES.len(), 22);
        assert_eq!(AFTER_UPLOAD_NAMES.len(), 6);
        assert_eq!(AfterCaptureTasks::all().bits().count_ones(), 22);
        assert_eq!(AfterUploadTasks::all().bits().count_ones(), 6);
    }

    /// Bit values copied from `$ORIG` Enums.cs.
    #[test]
    fn bit_values_match_the_original() {
        // Spot-check first, middle and last bits of both sets against Enums.cs.
        assert_eq!(AfterCaptureTasks::SHOW_QUICK_TASK_MENU.bits(), 1);
        assert_eq!(AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD.bits(), 1 << 5);
        assert_eq!(AfterCaptureTasks::SAVE_IMAGE_TO_FILE.bits(), 1 << 8);
        assert_eq!(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST.bits(), 1 << 20);
        assert_eq!(AfterCaptureTasks::DELETE_FILE.bits(), 1 << 21);
        assert_eq!(AfterUploadTasks::SHOW_AFTER_UPLOAD_WINDOW.bits(), 1);
        assert_eq!(AfterUploadTasks::COPY_URL_TO_CLIPBOARD.bits(), 8);
        assert_eq!(AfterUploadTasks::OPEN_URL.bits(), 16);
    }

    /// Numeric mask 1 + 8 is ShowAfterUploadWindow + CopyURLToClipboard (`$TS` test).
    #[test]
    fn numeric_masks_decode_and_unknown_bits_are_dropped() {
        let flags = AfterUploadTasks::from_bits_truncate(1 + 8 + 128);
        assert_eq!(
            flags,
            AfterUploadTasks::SHOW_AFTER_UPLOAD_WINDOW | AfterUploadTasks::COPY_URL_TO_CLIPBOARD
        );
    }

    #[test]
    fn names_are_in_bit_order() {
        // Every name sits at the index equal to its bit position.
        for (index, name) in AFTER_CAPTURE_NAMES.iter().enumerate() {
            let flag = AfterCaptureTasks::from_bits_truncate(1 << index);
            assert_eq!(
                flag.iter_names()
                    .next()
                    .map(|(n, _)| n.replace('_', "").to_lowercase()),
                Some(name.to_lowercase())
            );
        }
    }

    #[test]
    fn toast_and_file_exist_names_match_the_ts_enums() {
        assert_eq!(
            serde_json::to_string(&ToastClickAction::CopyUrl).unwrap(),
            "\"CopyUrl\""
        );
        assert_eq!(
            serde_json::to_string(&FileExistAction::UniqueName).unwrap(),
            "\"UniqueName\""
        );
    }
}
