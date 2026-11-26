// An if arm with two statements inside a drawing function, and a match arm with two statements.
fn show(ui: &mut egui::Ui, busy: bool, mode: Mode) {
    if busy {
        ui.spinner();
        ui.label("Working");
    }
    match mode {
        Mode::A => {
            ui.label("a");
            ui.label("b");
        }
        Mode::B => render_b(ui),
    }
}
