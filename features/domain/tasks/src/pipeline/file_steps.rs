//! The file and text steps (R4-08): run the programs, copy the file, its path or its folder, reveal it, analyse it,
//! scan it, clear the clipboard and save a text as a file.
//!
//! Ported from: `$TS image-task-service.ts` file jobs and `task-completion` text jobs.

use crate::model::{Outcome, StepReport, StepSpec};
use crate::pipeline::image_steps::{dir_name, from_hook, skipped};
use crate::pipeline::store::Pipeline;
use crate::registry::StepCx;
use std::path::{Path, PathBuf};

/// The file of the task when it still exists; a file job on a vanished file is skipped.
fn existing<'a>(p: &Pipeline, cx: &StepCx<'a>) -> Option<&'a str> {
    // The file may have been moved or deleted by an earlier program.
    cx.file_path.filter(|path| p.fs.stat(Path::new(path)).is_ok())
}

/// Runs the active programs; a vanished result file ends the task quietly.
pub(crate) fn run_actions(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A vanished file ends the step quietly.
    let Some(path) = existing(p, cx) else {
        return skipped("Actions");
    };
    from_hook("Actions", p.hooks().run_actions(path), |new| {
        // No file after the programs: nothing left to do.
        let Some(new) = new else {
            return StepReport::new(Outcome::Stop);
        };
        let mut report = StepReport::done();
        report.patch.file_path = Some(new);
        report
    })
}

/// Puts the file on the clipboard.
pub(crate) fn copy_file(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A vanished file ends the step quietly.
    let Some(path) = existing(p, cx) else {
        return skipped("Copy file");
    };
    // A busy clipboard fails this step only.
    match p.clipboard.write_files(&[PathBuf::from(path)]) {
        Ok(()) => StepReport::done(),
        Err(_) => StepReport::fail("The file could not be copied"),
    }
}

/// Puts the path of the file on the clipboard.
pub(crate) fn copy_file_path(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A vanished file ends the step quietly.
    let Some(path) = existing(p, cx) else {
        return skipped("Copy path");
    };
    copy_text(p, path)
}

/// Puts the folder of the file on the clipboard.
pub(crate) fn copy_folder_path(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A vanished file ends the step quietly.
    let Some(path) = existing(p, cx) else {
        return skipped("Copy folder");
    };
    copy_text(p, &dir_name(path))
}

/// Text to the clipboard as a step result.
fn copy_text(p: &Pipeline, text: &str) -> StepReport {
    // A busy clipboard fails this step only.
    match p.clipboard.write_text(text) {
        Ok(()) => StepReport::done(),
        Err(_) => StepReport::fail("The text could not be copied"),
    }
}

/// Reveals the file in the file manager.
pub(crate) fn show_in_explorer(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A vanished file ends the step quietly.
    let Some(path) = existing(p, cx) else {
        return skipped("Show in folder");
    };
    // The file manager failing is not a failure of the capture.
    match p.launcher.reveal(Path::new(path)) {
        Ok(()) => StepReport::done(),
        Err(_) => skipped("Show in folder"),
    }
}

/// Opens Analyze image on the picture (the PNG image of the capture, not the saved file: flow 06 §7.4).
pub(crate) fn analyze_image(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // Nothing to analyse without a picture.
    let Some(image) = super::image_steps::task_picture(p, cx) else {
        return skipped("Analyze");
    };
    from_hook("Analyze", p.hooks().analyze(&image, cx.file_path), |()| {
        StepReport::done()
    })
}

/// Scans the image file for a QR code.
pub(crate) fn scan_qr_code(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // A vanished file ends the step quietly.
    let Some(path) = existing(p, cx) else {
        return skipped("QR scan");
    };
    from_hook("QR scan", p.hooks().scan_qr(path), |()| StepReport::done())
}

/// Clears the clipboard before an upload.
pub(crate) fn clear_clipboard(p: &Pipeline, _s: &StepSpec, _cx: &StepCx) -> StepReport {
    // A busy clipboard is not worth failing the task for.
    match p.clipboard.clear() {
        Ok(()) => StepReport::done(),
        Err(_) => skipped("Clear clipboard"),
    }
}

/// Saves the text of the task as a file in the save folder.
pub(crate) fn save_text(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // The text travels in the payload.
    let Some(text) = cx.payload.get("text").and_then(|t| t.as_str()) else {
        return StepReport::fail("The task has no text");
    };
    // The extension is the Advanced page's `TextFileExtension`; a leading dot a user typed is dropped
    let extension = p.settings_for(cx.task).text_file_extension;
    // A name that cannot be built fails the task.
    let name = match p.file_name(cx.task, extension.trim_start_matches('.'), None) {
        Ok(name) => name,
        // The pattern error is the task's error.
        Err(error) => return StepReport::fail(&error),
    };
    let wanted = Path::new(&p.save_folder(cx.task)).join(&name);
    // A taken name gets a counter; a failed write leaves the task failed with the text still in its payload.
    match p.write_new(&wanted, text.as_bytes()) {
        Ok(path) => {
            let mut report = StepReport::done();
            report.patch.file_name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            report.patch.file_path = Some(path.to_string_lossy().into_owned());
            report.patch.persisted = Some(true);
            report
        }
        Err(error) => StepReport::fail(&error),
    }
}
