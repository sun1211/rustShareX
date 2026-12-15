//! The browser extension's message (flow 18 §2): `-NativeMessagingInput <file>` hands the app a JSON file the host wrote.
//! Original: `TaskHelpers.HandleNativeMessagingInput`; `$TS` `apps/desktop/src/main/index.ts` `nativeMessaging` deps.

use crate::commands::start_picture_task;
use crate::state::TasksDeps;
use serde_json::{Value, json};
use std::path::Path;
use sx_kernel::{CommandRequest, Ctx};
use sx_native_message::{
    DecodedImage, NativeMessagingDeps, NativeMessagingOutcome, handle_native_messaging_input,
};

/// What the planned message needs of the app, answered by the tasks feature's own handles and commands.
struct Host<'a> {
    ctx: &'a mut Ctx,
    d: &'a TasksDeps,
    /// The default task settings: a picture runs with them, and `ProcessImagesDuringExtensionUpload` is read from them.
    settings: &'a Value,
}

impl NativeMessagingDeps for Host<'_> {
    fn read_file(&mut self, path: &str) -> Option<Vec<u8>> {
        // A file that cannot be read is no message
        self.d.fs.read(Path::new(path)).ok()
    }

    fn delete_file(&mut self, path: &str) {
        // The message is deleted whether or not it could be used; a failed delete leaves a temp file and nothing else
        let _ = self.d.fs.delete(Path::new(path));
    }

    fn process_images(&self) -> bool {
        // The original's default is off
        crate::commands::image_upload::processes_images(self.settings, "ProcessImagesDuringExtensionUpload")
    }

    fn upload_text(&mut self, text: &str) {
        // The text job uploads it to the text destination
        self.ctx.enqueue(CommandRequest {
            id: "tasks.job_text".into(),
            params: json!({ "file": text }),
        });
    }

    fn download_file(&mut self, url: &str, upload: bool) {
        // Only the download-and-upload form exists; a download without upload has no job
        if upload {
            self.ctx.enqueue(CommandRequest {
                id: "tasks.job_url".into(),
                params: json!({ "file": url }),
            });
        }
    }

    fn shorten_url(&mut self, url: &str) {
        // The shorten job sends the link to the URL shortener
        self.ctx.enqueue(CommandRequest {
            id: "tasks.job_shorten".into(),
            params: json!({ "file": url }),
        });
    }

    fn run_image_task(&mut self, image: DecodedImage) {
        // A picture that cannot be decoded is dropped, like the original's failed `Image.FromStream`
        let Ok(pixels) = sx_codecs::decode_image(&image.bytes, true) else {
            return;
        };
        // The picture runs the after-capture tasks of the default settings, like a capture
        let _ = start_picture_task(
            self.ctx,
            self.d,
            pixels,
            ("", "image"),
            Some(self.settings),
            Value::Null,
        );
    }

    fn download_bytes(&mut self, url: &str) -> Option<Vec<u8>> {
        // The upload port downloads; a failed download is reported as nothing
        let upload = self.d.pipeline.upload_pipeline()?;
        upload.port().download(url).ok().map(|(_, bytes)| bytes)
    }

    fn play_sound(&mut self) {
        // The action-completed sound; the notifications feature decides whether it plays
        self.ctx.enqueue(CommandRequest {
            id: "notifications.play_sound".into(),
            params: json!({ "sound": "ActionCompleted", "settings": self.d.pipeline.settings().notification }),
        });
    }
}

/// Reads and deletes the message file `file` and starts what it asks for; `settings` are the default task settings.
pub(crate) fn handle(ctx: &mut Ctx, d: &TasksDeps, file: &str, settings: &Value) -> NativeMessagingOutcome {
    let mut host = Host { ctx, d, settings };
    handle_native_messaging_input(file, &mut host)
}
