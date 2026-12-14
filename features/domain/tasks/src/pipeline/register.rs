//! Registers the pipeline's step executors and planners on the step registry.

use crate::commands::{PLAN_FILE, PLAN_IMAGE, PLAN_UPLOAD_FILE};
use crate::model::{StepReport, StepSpec};
use crate::pipeline::plan::{plan_file, plan_image, plan_text_steps};
use crate::pipeline::store::{Pipeline, PipelineHooks};
use crate::pipeline::{file_steps as f, image_steps as i, interactive_steps as q};
use crate::policy::{AFTER_CAPTURE_STEP, MULTI_UPLOAD_STEP, QUICK_TASK_STEP};
use crate::registry::{RegistryError, StepCx, StepExecutor, StepRegistry};
use std::sync::Arc;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;

/// Planner name of text tasks.
pub const PLAN_TEXT: &str = "text-task";

/// A step function of the pipeline.
type StepFn = fn(&Pipeline, &StepSpec, &StepCx) -> StepReport;

/// An executor that calls a step function with the pipeline handle.
struct Step {
    pipe: Arc<Pipeline>,
    run: StepFn,
}

impl StepExecutor for Step {
    fn run(&self, step: &StepSpec, cx: &StepCx) -> StepReport {
        (self.run)(&self.pipe, step, cx)
    }
}

/// Registers every step kind and the three planners; a kind already taken makes it fail.
pub fn register(
    reg: &StepRegistry,
    pipe: &Arc<Pipeline>,
    hooks: Arc<dyn PipelineHooks>,
) -> Result<(), RegistryError> {
    let steps: [(&str, StepFn); 24] = [
        (QUICK_TASK_STEP, q::quick_task),
        (AFTER_CAPTURE_STEP, q::after_capture_window),
        (MULTI_UPLOAD_STEP, q::confirm_multi_upload),
        ("beautify", i::beautify),
        ("image-effects", i::image_effects),
        ("annotate", i::annotate),
        ("copy-image", i::copy_image),
        ("pin", i::pin),
        ("print", i::print),
        ("encode", i::encode),
        ("save-file", i::save_file),
        ("save-with-dialog", i::save_with_dialog),
        ("save-thumbnail", i::save_thumbnail),
        ("persist-recovery", i::persist_recovery),
        ("ocr", i::ocr),
        ("run-actions", f::run_actions),
        ("copy-file", f::copy_file),
        ("copy-file-path", f::copy_file_path),
        ("copy-folder-path", f::copy_folder_path),
        ("show-in-explorer", f::show_in_explorer),
        ("analyze-image", f::analyze_image),
        ("scan-qr-code", f::scan_qr_code),
        ("clear-clipboard", f::clear_clipboard),
        ("save-text", f::save_text),
    ];
    // One executor per kind.
    for (kind, run) in steps {
        reg.register(
            kind,
            Arc::new(Step {
                pipe: Arc::clone(pipe),
                run,
            }),
        )?;
    }
    // The planners read the settings when the task starts.
    let p = Arc::clone(pipe);
    reg.register_planner(
        PLAN_IMAGE,
        Arc::new(move |input| {
            let s = p.settings();
            // The flags of this run win over the global ones.
            let flags = input
                .get("afterCapture")
                .and_then(serde_json::Value::as_u64)
                .map_or_else(
                    || s.flags(),
                    |bits| AfterCaptureTasks::from_bits_truncate(bits as u32),
                );
            // The questions the flags ask come first; the work follows once they are answered
            plan_image(&p, flags)
        }),
    )?;
    let p = Arc::clone(pipe);
    reg.register_planner(
        PLAN_FILE,
        Arc::new(move |input| {
            // A finished recording whose run asked for the after-capture window starts with it: the answer plans the work
            if input
                .get("review")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
            {
                // The window is the only step until it is answered
                return vec![StepSpec::new(AFTER_CAPTURE_STEP)];
            }
            // The flags the task's own run named (a recording's workflow) win over the global ones
            let flags = input
                .get("task")
                .and_then(serde_json::Value::as_u64)
                .map_or_else(|| p.settings().flags(), |task| p.flags_for(TaskId(task)));
            plan_file(&p, flags)
        }),
    )?;
    let p = Arc::clone(pipe);
    reg.register_planner(
        PLAN_UPLOAD_FILE,
        Arc::new(move |input| {
            let s = p.settings();
            let mut steps = Vec::new();
            // The file that leads a batch of more than ten uploads asks about the whole batch first (S-PIPE-06)
            if input
                .get("batch")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
            {
                steps.push(StepSpec::new(MULTI_UPLOAD_STEP));
            }
            // A stale clipboard value must not look like the new result
            if s.auto_clear_clipboard {
                steps.push(StepSpec::new("clear-clipboard"));
            }
            // The user asked for the upload; nothing else runs
            steps.push(StepSpec::new("upload"));
            steps
        }),
    )?;
    let p = Arc::clone(pipe);
    reg.register_planner(
        PLAN_TEXT,
        Arc::new(move |_| {
            let s = p.settings();
            let mut steps = plan_text_steps(s.text_task_save_as_file, s.auto_clear_clipboard);
            // A text task exists to upload its text.
            if p.upload_enabled() {
                steps.push(StepSpec::new("upload"));
            }
            steps
        }),
    )?;
    // Only now does the pipeline count as on: a failed registration leaves it off.
    pipe.enable(hooks);
    Ok(())
}
