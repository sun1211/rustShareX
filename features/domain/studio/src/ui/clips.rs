//! The clips panel (S-STU-20): the recordings, to put into the timeline or to remove.
//!
//! Original: none (deviation X19, plan v8 U-44).

use super::home::CardPictures;
use super::{Look, StudioCmd};
use crate::library::{LibraryShared, LibraryState};
use crate::library_model::{Entry, Shelf, Sort, Wanted, select_entries};
use egui::{Align, Layout, Rect, RichText, Sense, Ui, vec2};
use serde_json::json;
use std::collections::BTreeSet;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, RADIUS_SM, SPACE_4, SPACE_8};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, TextFieldSpec, TextKind, ToggleKind, button_ex, icon_button,
    text_field_icon, toggle_unlabelled,
};

/// Size of a still in the list.
const STILL: (f32, f32) = (64.0, 36.0);

/// The recording that is dragged.
pub struct ClipPath(pub String);

/// What the panel keeps between frames.
#[derive(Default)]
pub struct ClipsState {
    query: String,
    /// The videos that are ticked.
    ticked: BTreeSet<String>,
}

/// Everything the panel is drawn from.
pub struct ClipsData<'a> {
    /// The library.
    pub library: &'a LibraryState,
    /// Its pictures.
    pub shared: &'a LibraryShared,
    /// The position on the timeline.
    pub at: i64,
}

/// Puts a recording at the playhead.
fn insert(entry: &Entry, at: i64) -> StudioCmd {
    StudioCmd::new("studio.insert", json!({ "path": entry.path, "at": at }))
}

/// The title and the button that closes the panel.
fn render_head(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<StudioCmd>) {
    ui.horizontal(|ui| {
        let title = ui.label(RichText::new(look.i18n.tr("studio-clips")).strong());
        sx_ui_kit::a11y::annotate(ui.ctx(), &title, "s-stu-20");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let spec = IconButtonSpec {
                id: "s-stu-20-close",
                icon: Icon::X,
                label: &look.i18n.tr("studio-keys-close"),
                shortcut: None,
                variant: ButtonVariant::Ghost,
                active: false,
                enabled: true,
            };
            // The inspector comes back
            if icon_button(ui, look.theme, &spec).clicked() {
                out.push(StudioCmd::new("studio.clips", json!({ "open": false })));
            }
        });
    });
}

/// The search field over a list.
pub fn render_search(ui: &mut Ui, look: &Look<'_>, id: &str, width: f32, query: &mut String) {
    let label = look.i18n.tr("studio-search");
    let spec = TextFieldSpec {
        id,
        label: &label,
        hint: &label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width,
    };
    text_field_icon(ui, look.theme, &spec, Icon::Search, query);
}

/// One recording: tick, still, name and the button that inserts it.
fn render_row(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &ClipsData<'_>,
    (index, entry): (usize, &Entry),
    (ticked, pictures): (&mut BTreeSet<String>, &mut CardPictures),
    out: &mut Vec<StudioCmd>,
) {
    ui.horizontal(|ui| {
        let mut on = ticked.contains(&entry.video);
        let id = format!("s-stu-20-tick-{index}");
        let label = look.i18n.tr("studio-clips-tick");
        // Several can be removed at once
        if toggle_unlabelled(
            ui,
            look.theme,
            (&id, &label),
            (&mut on, ToggleKind::Checkbox),
            true,
        )
        .changed()
        {
            set_ticked(ticked, &entry.video, on);
        }
        let add = format!("s-stu-20-add-{index}");
        let width = ui.available_width() - H_SM - SPACE_8;
        let (place, response) = ui.allocate_exact_size(vec2(width, STILL.1), Sense::click_and_drag());
        render_name(ui, look, data, entry, (place, pictures));
        let row = format!("s-stu-20-clip-{index}");
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::ListItem, true, &entry.name));
        sx_ui_kit::a11y::annotate(ui.ctx(), &response, &row);
        // The timeline takes it where it is let go
        response.dnd_set_drag_payload(ClipPath(entry.path.clone()));
        // The whole name, however narrow the panel is
        if response.on_hover_text(&entry.name).double_clicked() {
            out.push(insert(entry, data.at));
        }
        let spec = IconButtonSpec {
            id: &add,
            icon: Icon::Plus,
            label: &look.i18n.tr("studio-clips-insert"),
            shortcut: None,
            variant: ButtonVariant::Ghost,
            active: false,
            enabled: true,
        };
        // The same without a double click
        if icon_button(ui, look.theme, &spec).clicked() {
            out.push(insert(entry, data.at));
        }
    });
}

/// Ticks or unticks a video.
fn set_ticked(ticked: &mut BTreeSet<String>, video: &str, on: bool) {
    // Once each
    if on {
        ticked.insert(video.to_owned());
    } else {
        ticked.remove(video);
    }
}

/// The still and the name, cut with three dots.
fn render_name(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &ClipsData<'_>,
    entry: &Entry,
    (place, pictures): (Rect, &mut CardPictures),
) {
    let palette = look.theme.palette();
    let still = Rect::from_min_size(place.min, vec2(STILL.0, STILL.1));
    ui.painter().rect_filled(still, RADIUS_SM, palette.bg_app);
    // The still, or a glyph until it was made
    let found = data.shared.pictures(entry);
    pictures.paint(ui, look, (&entry.path, found.first()), still);
    let text = Rect::from_min_max(place.min + vec2(STILL.0 + SPACE_8, 0.0), place.max);
    let layout = Layout::left_to_right(Align::Center);
    let builder = egui::UiBuilder::new().max_rect(text).layout(layout);
    ui.scope_builder(builder, |ui| {
        let name = RichText::new(&entry.name).color(palette.text);
        ui.add(egui::Label::new(name).truncate().selectable(false));
    });
}

/// Move to Trash and the way back.
fn render_foot(
    ui: &mut Ui,
    look: &Look<'_>,
    library: &LibraryState,
    ticked: &mut BTreeSet<String>,
    out: &mut Vec<StudioCmd>,
) {
    let (remove, undo) = (
        look.i18n.tr("studio-clips-remove"),
        look.i18n.tr("studio-clips-undo"),
    );
    ui.horizontal(|ui| {
        let spec = ButtonSpec {
            id: "s-stu-20-remove",
            label: &remove,
            icon: Some(Icon::Trash2),
            hint: None,
            variant: ButtonVariant::Default,
            active: false,
            enabled: !ticked.is_empty() && !library.busy,
            height: H_SM,
        };
        // They can be taken back, so nobody is asked
        if button_ex(ui, look.theme, &spec).clicked() {
            out.push(get_removal(std::mem::take(ticked)));
        }
        let spec = ButtonSpec {
            id: "s-stu-20-undo",
            label: &undo,
            icon: Some(Icon::Undo2),
            enabled: library.can_restore && !library.busy,
            ..spec
        };
        // Only the last removal
        if button_ex(ui, look.theme, &spec).clicked() {
            out.push(StudioCmd::new("studio.library_restore", json!({})));
        }
    });
}

/// The command that sets the ticked recordings aside.
fn get_removal(videos: BTreeSet<String>) -> StudioCmd {
    StudioCmd::new("studio.library_remove", json!({ "videos": videos }))
}

/// Draws the panel in the place of the inspector.
pub fn render_clips(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &ClipsData<'_>,
    state: &mut ClipsState,
    pictures: &mut CardPictures,
) -> Vec<StudioCmd> {
    let mut out = Vec::new();
    render_head(ui, look, &mut out);
    ui.add_space(SPACE_8);
    let width = ui.available_width();
    render_search(ui, look, "s-stu-20-search", width, &mut state.query);
    ui.add_space(SPACE_8);
    // The newest recording first, whatever the order of Home is
    let order = Shelf {
        sort: Sort::Recent,
        descending: true,
        ..Shelf::default()
    };
    let wanted = Wanted {
        raw: true,
        query: &state.query,
        ..Wanted::default()
    };
    let shown = select_entries(data.library.entries.iter().cloned(), &order, &wanted);
    // One that is gone must not be removed again
    state
        .ticked
        .retain(|video| data.library.entries.iter().any(|entry| entry.video == *video));
    let height = ui.available_height() - H_SM - SPACE_8;
    egui::ScrollArea::vertical()
        .id_salt("s-stu-20-list")
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            // Every recording that has the text in its name
            for row in shown.iter().enumerate() {
                render_row(ui, look, data, row, (&mut state.ticked, pictures), &mut out);
            }
        });
    ui.add_space(SPACE_8);
    render_foot(ui, look, data.library, &mut state.ticked, &mut out);
    out
}
