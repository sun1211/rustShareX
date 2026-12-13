//! The toast buttons (flow 16 §1): the `toast.*` commands the notifications feature enqueues when a toast button or
//! click runs one of the twelve `ToastClickAction`s. Closing is the notifications feature's own job.
//!
//! Original: `NotificationWindow` click handlers, `TaskHelpers`. Ported from: `$TS` `runToastAction`
//! (`services/notification-service.ts`) and the handlers of `apps/desktop/src/main/index.ts`. `toast.delete_file` runs
//! after the toast window has asked "Do you really want to delete this file?": the question is the window's, as the
//! history window's delete question is its own, so the command itself acts at once: the file goes to the Trash
//! (Original: `FileHelpers.DeleteFile(path, true)`, the Recycle Bin; `$TS` deleted it for good, a deviation not followed).

use crate::commands::{Launch, copy_text, deps, launch, meta_any, trash_file};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use sx_kernel::effects::Effect;
use sx_kernel::{Command, CommandError, CommandRequest, Ctx, InstallError, Installer};

/// What the notifications feature hands every toast action: the file and the link of the toast's task.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastActionParams {
    /// The task's file, when it has one.
    #[serde(default)]
    pub file_path: Option<String>,
    /// The task's link, when it has one.
    #[serde(default)]
    pub url: Option<String>,
}

impl ToastActionParams {
    /// The file, or an error naming the action when the toast has none (the toast hides such buttons, so this is a
    /// call that skipped the button).
    fn file(&self) -> Result<String, CommandError> {
        self.file_path
            .clone()
            .filter(|f| !f.is_empty())
            .ok_or_else(|| CommandError::InvalidParams("the toast has no file".to_owned()))
    }

    /// The link when there is one, else the file (`CopyUrl` and `OpenUrl` fall back to the file).
    fn url_or_file(&self) -> Result<Launch, CommandError> {
        // A link wins; without one the file is what the button acts on
        match self.url.clone().filter(|u| !u.is_empty()) {
            Some(url) => Ok(Launch::Url(url)),
            None => self.file().map(Launch::Path),
        }
    }
}

/// Defines one toast action command: `|ctx, d, p|` gives the context, the task deps and the toast's file and link.
macro_rules! toast_command {
    ($ty:ident, $id:literal, $label:literal, |$ctx:ident, $d:ident, $p:ident| $body:expr) => {
        #[doc = concat!("The `", $id, "` command.")]
        pub struct $ty;

        impl Command for $ty {
            const ID: &'static str = $id;
            type Params = ToastActionParams;
            type Output = ();

            fn metadata() -> sx_kernel::CommandMeta {
                meta_any($label)
            }

            fn run($ctx: &mut Ctx, $p: ToastActionParams) -> Result<(), CommandError> {
                let $d = deps($ctx)?;
                $body
            }
        }
    };
}

toast_command!(
    AnnotateImage,
    "toast.annotate_image",
    "cmd.toast.annotate_image",
    |ctx, _d, p| {
        // The editor opens the file as a standalone picture
        ctx.enqueue(CommandRequest {
            id: "editor.open".into(),
            params: json!({ "file": p.file()? }),
        });
        Ok(())
    }
);

toast_command!(
    CopyImage,
    "toast.copy_image",
    "cmd.toast.copy_image",
    |ctx, _d, p| {
        // The picture of the file goes to the clipboard as a picture
        ctx.enqueue(CommandRequest {
            id: "clipboard.copy_image".into(),
            params: json!({ "filePath": p.file()? }),
        });
        Ok(())
    }
);

toast_command!(CopyFile, "toast.copy_file", "cmd.toast.copy_file", |ctx, d, p| {
    let path = PathBuf::from(p.file()?);
    ctx.effect(Effect {
        name: "tasks.copy_file",
        run: Box::new(move |_env| {
            // A clipboard that refuses is a quiet no-op, as for the text copies
            let _ = d.clipboard.write_files(&[path]);
            None
        }),
        failure: None,
    });
    Ok(())
});

toast_command!(
    CopyFilePath,
    "toast.copy_file_path",
    "cmd.toast.copy_file_path",
    |ctx, d, p| {
        copy_text(ctx, &d, p.file()?);
        Ok(())
    }
);

toast_command!(CopyUrl, "toast.copy_url", "cmd.toast.copy_url", |ctx, d, p| {
    // The link as text; a toast without one copies the file path
    let text = match p.url_or_file()? {
        Launch::Url(url) => url,
        Launch::Path(path) | Launch::Reveal(path) => path,
    };
    copy_text(ctx, &d, text);
    Ok(())
});

toast_command!(OpenFile, "toast.open_file", "cmd.toast.open_file", |ctx, d, p| {
    launch(ctx, &d, Launch::Path(p.file()?));
    Ok(())
});

toast_command!(
    OpenFolder,
    "toast.open_folder",
    "cmd.toast.open_folder",
    |ctx, d, p| {
        launch(ctx, &d, Launch::Reveal(p.file()?));
        Ok(())
    }
);

toast_command!(OpenUrl, "toast.open_url", "cmd.toast.open_url", |ctx, d, p| {
    // The link in the browser; a toast without one opens the file
    launch(ctx, &d, p.url_or_file()?);
    Ok(())
});

toast_command!(Upload, "toast.upload", "cmd.toast.upload", |ctx, _d, p| {
    // The file is uploaded again as a new task, as the `FileUpload` job does
    ctx.enqueue(CommandRequest {
        id: "tasks.start_file".into(),
        params: json!({ "path": p.file()?, "upload": true }),
    });
    Ok(())
});

toast_command!(Pin, "toast.pin", "cmd.toast.pin", |ctx, _d, p| {
    // The picture of the file gets a pin window
    ctx.enqueue(CommandRequest {
        id: "pin.from_file".into(),
        params: json!({ "file": p.file()? }),
    });
    Ok(())
});

toast_command!(
    DeleteFile,
    "toast.delete_file",
    "cmd.toast.delete_file",
    |ctx, d, p| {
        // The file goes to the Trash (Original: `NotificationWindow` DeleteFile: `FileHelpers.DeleteFile(path, true)`);
        // a file that is gone already is what the user asked for
        trash_file(ctx, &d, "tasks.delete_toast_file", PathBuf::from(p.file()?));
        Ok(())
    }
);

/// Registers the toast action commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // One command per toast action the notifications feature enqueues, in the order of the enum
    ins.command::<AnnotateImage>()?;
    ins.command::<CopyImage>()?;
    ins.command::<CopyFile>()?;
    ins.command::<CopyFilePath>()?;
    ins.command::<CopyUrl>()?;
    ins.command::<OpenFile>()?;
    ins.command::<OpenFolder>()?;
    ins.command::<OpenUrl>()?;
    ins.command::<Upload>()?;
    ins.command::<Pin>()?;
    ins.command::<DeleteFile>()?;
    Ok(())
}
