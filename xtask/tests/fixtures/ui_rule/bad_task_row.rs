// Convention 8.2, the "not allowed" example: a decision inside a widget argument.
fn show_task_row(ui: &mut Ui, task: &TaskRow, intents: &mut Intents) {
    ui.horizontal(|ui| {
        if let Some(thumb) = &task.thumbnail { ui.image(thumb); }
        ui.label(if task.status == TaskStatus::Failed { "Failed" } else { &task.file_name });
        if task.status == TaskStatus::Failed && task.can_retry { if ui.button("Retry").clicked() { intents.push(retry(task.id)); } }
    });
}
