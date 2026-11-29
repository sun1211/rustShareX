//! The task pipeline's upload port over the real upload engine (plan B-30): destinations run on the platform HTTP client with
//! the uploaders settings of the document, so a capture that uploads reaches its host instead of failing with "engine not available".
//!
//! Original: `WorkerTask.DoUpload`'s call into `UploaderFactory`. Ported from: `$TS` `upload-service.ts` (`runUpload`).

use std::sync::Arc;
use sx_contracts::cancel::Cancel;
use sx_feature_tasks::pipeline::upload::{
    Attempt, UploadError, UploadPort, UploadRequest, UploadSettings, UploadSettingsPatch,
};
use sx_feature_upload::{Outcome, Refused, UploadServices};

/// The port: every call goes to the engine.
pub struct DesktopUploads {
    engine: Arc<UploadServices>,
    http: Arc<dyn sx_platform::net::HttpClient>,
}

impl DesktopUploads {
    /// A port over `engine`; `http` downloads the URLs of the URL upload.
    pub fn new(engine: Arc<UploadServices>, http: Arc<dyn sx_platform::net::HttpClient>) -> Self {
        Self { engine, http }
    }
}

/// The pipeline's view of an engine outcome.
fn attempt_of(outcome: Outcome) -> Attempt {
    Attempt {
        url: outcome.url,
        thumbnail_url: outcome.thumbnail_url,
        deletion_url: outcome.deletion_url,
        response: outcome.response,
        errors: outcome.errors,
    }
}

/// The pipeline's view of a refusal.
fn error_of(refused: Refused) -> UploadError {
    // One error per refusal
    match refused {
        Refused::NotConfigured => UploadError::NotConfigured,
        Refused::Cancelled => UploadError::Cancelled,
    }
}

impl UploadPort for DesktopUploads {
    fn is_known(&self, id: &str) -> bool {
        self.engine.is_known(id)
    }

    fn upload(&self, request: &UploadRequest, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        // The task's stop token goes down to the HTTP client, so Stop ends the request in flight
        self.engine
            .upload(
                &request.destination,
                &request.file_name,
                &request.data,
                request.custom_uploader_index,
                cancel,
            )
            .map(attempt_of)
            .map_err(error_of)
    }

    fn shorten(&self, url: &str, destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.engine
            .link(&format!("shortener:{destination}"), url, cancel)
            .map(attempt_of)
            .map_err(error_of)
    }

    fn share(&self, url: &str, destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.engine
            .link(&format!("sharing:{destination}"), url, cancel)
            .map(attempt_of)
            .map_err(error_of)
    }

    fn offered(&self, data_type: &str) -> Vec<String> {
        self.engine.offered(data_type)
    }

    fn download(&self, url: &str) -> Result<(String, Vec<u8>), String> {
        let request = sx_platform::net::HttpRequest {
            method: "GET".to_owned(),
            url: url.to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
            timeout_ms: None,
            follow_redirects: true,
        };
        let response = self
            .http
            .request(&request, &sx_platform::net::HttpOptions::default())
            .map_err(|e| e.to_string())?;
        // A 4xx or 5xx answer is not the file
        if response.status >= 400 {
            return Err(format!("The download failed with status {}.", response.status));
        }
        // The file name is the last path segment of the final URL, without query or fragment
        let path = response.url.split(['?', '#']).next().unwrap_or_default();
        let name = path
            .rsplit('/')
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or("download")
            .to_owned();
        Ok((name, response.body))
    }
}

/// The upload settings before the settings documents choose: the original's default destinations, copy-URL after the upload.
pub fn default_upload_settings() -> UploadSettings {
    UploadSettingsPatch {
        image_destination: Some("Imgur".to_owned()),
        text_destination: Some("Pastebin".to_owned()),
        image_file_destination: Some("Dropbox".to_owned()),
        text_file_destination: Some("Dropbox".to_owned()),
        file_destination: Some("Dropbox".to_owned()),
        ..UploadSettingsPatch::default()
    }
    .apply(UploadSettings::default())
}
