// Not a drawing function: no Ui or Context parameter, so decisions are fine here.
fn get_total(a: u32, b: u32) -> u32 {
    if a > b {
        let diff = a - b;
        return diff + b;
    }
    a + b
}

// allow_ui_decision = "ADR-0099"
fn show_exempt(ui: &mut Ui, busy: bool) {
    if busy {
        ui.spinner();
        ui.label("Working");
    }
}

// A Painter function draws overlays, not a widget tree.
fn paint_ruler(ui: &mut Ui, painter: &egui::Painter, vertical: bool) {
    if vertical {
        painter.line_segment([a, b], stroke);
        painter.line_segment([c, d], stroke);
    }
}

fn render_guard(ui: &mut Ui, ready: bool) {
    // A single early return is allowed
    if !ready {
        return;
    }
    ui.label("ready");
}
