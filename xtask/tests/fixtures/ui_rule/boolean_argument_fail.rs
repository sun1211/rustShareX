// A boolean decision in a widget argument (`&&`) and an `if` inside a method-call argument.
fn show(ui: &mut Ui, task: &TaskRow, busy: bool) {
    ui.add_enabled(task.is_failed() && !busy, Button::new("Retry"));
    ui.label(format!("{}", if busy { 1 } else { 2 }));
    ui.set_width(match busy { true => 1.0, false => 2.0 });
}
