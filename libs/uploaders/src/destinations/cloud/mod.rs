//! Cloud storage (cards C-10, C-11 / R7-08, R7-09): `dropbox`, `onedrive`, `google-drive`, `box`, `amazon-s3`, `google-cloud-storage`, `azure-storage`, `backblaze-b2`.
//!
//! Original: `ShareX.UploadersLib/FileUploaders` (the cloud ones). Ported from: `$TS destinations/{dropbox,onedrive,google-drive,box}.ts`.

pub mod amazon_s3;
pub mod azure_storage;
pub mod backblaze_b2;
pub mod box_com;
pub mod dropbox;
pub mod google_cloud_storage;
pub mod google_drive;
pub mod oauth;
pub mod onedrive;

use super::{Action, Entry};

/// The cloud destinations of the registry.
pub const ENTRIES: &[Entry] = &[
    Entry {
        id: "file:Dropbox",
        check: |c, _| dropbox::check_config(c),
        action: Action::File(dropbox::upload),
    },
    Entry {
        id: "file:OneDrive",
        check: |c, _| onedrive::check_config(c),
        action: Action::File(onedrive::upload),
    },
    Entry {
        id: "file:GoogleDrive",
        check: |c, _| google_drive::check_config(c),
        action: Action::File(google_drive::upload),
    },
    Entry {
        id: "file:Box",
        check: |c, _| box_com::check_config(c),
        action: Action::File(box_com::upload),
    },
    Entry {
        id: "file:AmazonS3",
        check: |c, _| amazon_s3::check_config(c),
        action: Action::File(amazon_s3::upload),
    },
    Entry {
        id: "file:GoogleCloudStorage",
        check: |c, _| google_cloud_storage::check_config(c),
        action: Action::File(google_cloud_storage::upload),
    },
    Entry {
        id: "file:AzureStorage",
        check: |c, _| azure_storage::check_config(c),
        action: Action::File(azure_storage::upload),
    },
    Entry {
        id: "file:BackblazeB2",
        check: |c, _| backblaze_b2::check_config(c),
        action: Action::File(backblaze_b2::upload),
    },
];
