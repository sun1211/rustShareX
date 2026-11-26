// Convention 8.2, the "required" example: every decision lives in a named helper.
fn show_task_row(ui: &mut Ui, task: &TaskRow, intents: &mut Intents) {
    ui.horizontal(|ui| {
        render_thumbnail(ui, task.thumbnail.as_ref());
        ui.label(get_row_title(task));
        render_retry(ui, task, intents);
    });
}

fn render_thumbnail(ui: &mut Ui, thumb: Option<&TextureHandle>) {
    // Tasks without a picture show no thumbnail column
    let Some(thumb) = thumb else { return };
    ui.image(thumb);
}

fn get_row_title(task: &TaskRow) -> String {
    // Failed tasks show their state instead of the file name
    match task.status {
        TaskStatus::Failed => tr("tasks-status-failed"),
        TaskStatus::Queued => task.file_name.clone(),
    }
}

fn render_retry(ui: &mut Ui, task: &TaskRow, intents: &mut Intents) {
    // The retry decision comes from the pipeline library
    if !task.can_retry {
        return;
    }
    if ui.button(tr("tasks-retry")).clicked() {
        intents.push(TasksCmd::Retry { task: task.id });
    }
}
