//! Home (S-STU-19): the projects as cards, in folders with colours, and the recordings.
//!
//! Original: none (deviation X19, plan v8 U-43).

use super::clips::render_search;
use super::{Look, StudioCmd};
use crate::library::{LibraryShared, LibraryState};
use crate::library_model::{COLORS, Entry, Folder, FolderOp, Sort, Wanted, select_entries};
use egui::{
    Align, Align2, Color32, ColorImage, Layout, Rect, Response, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, WidgetInfo, accesskit, pos2, vec2,
};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use sx_raster::RgbaImage;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, RADIUS_MD, SPACE_4, SPACE_8, SPACE_12, SPACE_16};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, MenuEntry, MenuItem, MenuKind, SelectOption, SelectSpec,
    TextFieldSpec, TextKind, button_wide, context_menu, icon_button, select, small_menu, text_field,
};

/// Width of the list of folders.
const SIDE: f32 = 220.0;
/// Size of a card.
const CARD: (f32, f32) = (220.0, 176.0);
/// Height of the picture on it.
const PICTURE: f32 = 124.0;
/// How long the pointer rests before more pictures are read, and how long each of them is shown.
const STEP: f64 = 0.6;
/// Milliseconds of a day.
const DAY: u64 = 86_400_000;
/// The orders with their names.
const SORTS: [(Sort, &str); 5] = [
    (Sort::Recent, "studio-sort-recent"),
    (Sort::Created, "studio-sort-created"),
    (Sort::Name, "studio-sort-name"),
    (Sort::Duration, "studio-sort-duration"),
    (Sort::Audio, "studio-sort-audio"),
];
/// The periods in days with their names; 0 is any time.
const PERIODS: [(u64, &str); 3] = [
    (0, "studio-period-all"),
    (7, "studio-period-week"),
    (30, "studio-period-month"),
];

/// What the list on the left has picked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Section {
    /// Every project.
    #[default]
    Projects,
    /// The recordings.
    Recordings,
    /// The projects of a folder.
    Folder(String),
}

/// The pictures on the graphics card, by the path of their file and their place among its pictures.
#[derive(Default)]
pub struct CardPictures(HashMap<(String, usize), (Arc<RgbaImage>, TextureHandle)>);

impl CardPictures {
    /// The texture of a picture; a picture that changed replaces the old one.
    fn get(&mut self, ui: &Ui, key: (String, usize), picture: &Arc<RgbaImage>) -> egui::TextureId {
        let known = self.0.get(&key).filter(|(shown, _)| Arc::ptr_eq(shown, picture));
        // It is on the card already
        if let Some((_, texture)) = known {
            return texture.id();
        }
        let size = [picture.width(), picture.height()].map(|side| side as usize);
        let image = ColorImage::from_rgba_unmultiplied(size, picture.data());
        let texture = ui
            .ctx()
            .load_texture("studio-card", image, TextureOptions::LINEAR);
        let id = texture.id();
        self.0.insert(key, (Arc::clone(picture), texture));
        id
    }

    /// Paints the first picture of a file into `place`, or a glyph.
    pub fn paint(
        &mut self,
        ui: &Ui,
        look: &Look<'_>,
        (path, picture): (&str, Option<&Arc<RgbaImage>>),
        place: Rect,
    ) {
        self.paint_one(ui, look, (path, 0, picture), place);
    }

    /// Paints picture `index` of a file into `place`, whole and in its own shape.
    fn paint_one(
        &mut self,
        ui: &Ui,
        look: &Look<'_>,
        (path, index, picture): (&str, usize, Option<&Arc<RgbaImage>>),
        place: Rect,
    ) {
        // One that has none, or is still being read
        let Some(picture) = picture else {
            let glyph = Rect::from_center_size(place.center(), vec2(18.0, 18.0));
            let tint = look.theme.palette().text_tertiary;
            Icon::Film.image(18.0).tint(tint).paint_at(ui, glyph);
            // There is nothing else to paint
            return;
        };
        let full = vec2(picture.width() as f32, picture.height() as f32);
        let share = (place.width() / full.x).min(place.height() / full.y);
        let shown = Rect::from_center_size(place.center(), full * share);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let texture = self.get(ui, (path.to_owned(), index), picture);
        ui.painter().image(texture, shown, whole, Color32::WHITE);
    }
}

/// What Home keeps between frames.
#[derive(Default)]
pub struct HomeState {
    section: Section,
    query: String,
    /// The place in [`PERIODS`].
    period: usize,
    /// The name of the next folder.
    folder: String,
    /// The card under the pointer and since when.
    hovered: Option<(String, f64)>,
}

/// Everything Home is drawn from.
pub struct HomeData<'a> {
    /// The library.
    pub library: &'a LibraryState,
    /// Its pictures.
    pub shared: &'a LibraryShared,
    /// Milliseconds since 1970.
    pub now_ms: u64,
}

/// `#rrggbb` as a colour.
fn get_color(hex: &str) -> Color32 {
    let part = |from: usize| {
        let digits = hex.get(from..from + 2).unwrap_or("92");
        u8::from_str_radix(digits, 16).unwrap_or(0x92)
    };
    Color32::from_rgb(part(1), part(3), part(5))
}

/// A line of the list on the left.
fn render_line(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, label): (&str, &str),
    dot: Option<Color32>,
    on: bool,
) -> Response {
    let palette = look.theme.palette();
    let (place, response) = ui.allocate_exact_size(vec2(ui.available_width(), H_MD), Sense::click());
    // The picked one and the one under the pointer have a ground
    if on || response.hovered() {
        ui.painter().rect_filled(place, RADIUS_MD, palette.control_hover);
    }
    // Only folders have a colour
    if let Some(dot) = dot {
        ui.painter()
            .circle_filled(place.left_center() + vec2(SPACE_12, 0.0), 5.0, dot);
    }
    // The colour stands before the name
    let left = place.left() + if dot.is_some() { SPACE_12 * 2.0 } else { SPACE_8 };
    let text = Rect::from_min_max(pos2(left, place.top()), place.max - vec2(SPACE_8, 0.0));
    let galley = egui::WidgetText::from(RichText::new(label).color(palette.text)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        text.width(),
        egui::TextStyle::Body,
    );
    let at = Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), text)
        .min;
    ui.painter().galley(at, galley, palette.text);
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::Tab, true, on, label));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, id);
    response
}

/// An entry of a menu.
fn get_item<'a>(id: &'a str, label: &'a str, kind: MenuKind) -> MenuEntry<'a> {
    MenuEntry::Item(MenuItem {
        id,
        label,
        icon: None,
        shortcut: None,
        kind,
        enabled: true,
    })
}

/// A folder and its menu: the colours and Delete.
fn render_folder(ui: &mut Ui, look: &Look<'_>, folder: &Folder, on: bool, out: &mut Vec<StudioCmd>) -> bool {
    let id = format!("s-stu-19-folder-{}", folder.id);
    let line = render_line(ui, look, (&id, &folder.name), Some(get_color(&folder.color)), on);
    let names = ["grey", "pink", "yellow", "green", "blue", "violet"]
        .map(|one| look.i18n.tr(&format!("studio-color-{one}")));
    let ids: Vec<String> = (0..COLORS.len())
        .map(|index| format!("{id}-color-{index}"))
        .collect();
    let (delete, gone) = (format!("{id}-delete"), look.i18n.tr("studio-folder-delete"));
    let mut entries: Vec<MenuEntry<'_>> = ids
        .iter()
        .zip(&names)
        .zip(COLORS)
        .map(|((id, name), color)| get_item(id, name, MenuKind::Radio(folder.color == color)))
        .collect();
    entries.push(get_item(&delete, &gone, MenuKind::Normal));
    // The colours come first
    if let Some(index) = context_menu(&line, look.theme, &format!("{id}-menu"), &entries) {
        out.push(get_folder_command(&folder.id, index));
    }
    line.clicked()
}

/// The command of entry `index` of a folder's menu: a colour, or Delete behind the colours.
fn get_folder_command(id: &str, index: usize) -> StudioCmd {
    let id = id.to_owned();
    let color = COLORS.get(index).map(|color| (*color).to_owned());
    // The entry behind the last colour is Delete
    let op = match color {
        Some(color) => FolderOp::Color { id, color },
        None => FolderOp::Delete { id },
    };
    StudioCmd::new("studio.folder", json!(op))
}

/// The field for a new folder.
fn render_new_folder(ui: &mut Ui, look: &Look<'_>, name: &mut String, out: &mut Vec<StudioCmd>) {
    let label = look.i18n.tr("studio-folder-new");
    ui.horizontal(|ui| {
        let spec = TextFieldSpec {
            id: "s-stu-19-folder-name",
            label: &label,
            hint: &label,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width() - H_MD - SPACE_8,
        };
        text_field(ui, look.theme, &spec, name);
        let spec = IconButtonSpec {
            id: "s-stu-19-folder-add",
            icon: Icon::FolderPlus,
            label: &label,
            shortcut: None,
            variant: ButtonVariant::Ghost,
            active: false,
            enabled: !name.trim().is_empty(),
        };
        // The next colour is chosen by itself
        if icon_button(ui, look.theme, &spec).clicked() {
            out.push(get_add_folder(std::mem::take(name)));
        }
    });
}

/// The command that makes the folder `name`.
fn get_add_folder(name: String) -> StudioCmd {
    StudioCmd::new("studio.folder", json!(FolderOp::Add { name }))
}

/// Record New, the sections and the folders.
fn render_side(
    ui: &mut Ui,
    look: &Look<'_>,
    library: &LibraryState,
    state: &mut HomeState,
    out: &mut Vec<StudioCmd>,
) {
    ui.spacing_mut().item_spacing.y = SPACE_4;
    let record = look.i18n.tr("studio-record-new");
    let spec = ButtonSpec {
        id: "s-stu-19-record",
        label: &record,
        icon: Some(Icon::Video),
        hint: None,
        variant: ButtonVariant::Primary,
        active: false,
        enabled: true,
        height: H_MD,
    };
    let width = ui.available_width();
    // The pill asks for the rest
    if button_wide(ui, look.theme, &spec, width).clicked() {
        out.push(StudioCmd::new("studio.hud_open", json!({})));
    }
    ui.add_space(SPACE_8);
    // Both kinds of files
    for (section, id, key) in [
        (Section::Projects, "s-stu-19-projects", "studio-projects"),
        (Section::Recordings, "s-stu-19-recordings", "studio-recordings"),
    ] {
        let on = state.section == section;
        // A click shows the other list
        if render_line(ui, look, (id, &look.i18n.tr(key)), None, on).clicked() {
            state.section = section;
        }
    }
    ui.add_space(SPACE_8);
    // The folders below them
    for folder in &library.shelf.folders {
        let section = Section::Folder(folder.id.clone());
        // A click shows only what is in it
        if render_folder(ui, look, folder, state.section == section, out) {
            state.section = section;
        }
    }
    render_new_folder(ui, look, &mut state.folder, out);
}

/// A select over names of the catalog; the place of a newly picked one.
fn render_select(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key): (&str, &str),
    names: &[&str],
    now: usize,
) -> Option<usize> {
    // The labels live as long as the options that show them
    let names: Vec<String> = names.iter().map(|key| look.i18n.tr(key)).collect();
    let options: Vec<SelectOption<'_>> = names
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let spec = SelectSpec {
        id,
        label: &look.i18n.tr(key),
        options: &options,
        placeholder: "",
        enabled: true,
        width: 160.0,
    };
    let mut chosen = Some(now);
    let changed = select(ui, look.theme, &spec, &mut chosen).changed();
    chosen.filter(|_| changed)
}

/// Search, period and order.
fn render_tools(
    ui: &mut Ui,
    look: &Look<'_>,
    library: &LibraryState,
    state: &mut HomeState,
    out: &mut Vec<StudioCmd>,
) {
    ui.horizontal(|ui| {
        render_search(ui, look, "s-stu-19-search", 240.0, &mut state.query);
        let periods = PERIODS.map(|(_, key)| key);
        let picked = render_select(
            ui,
            look,
            ("s-stu-19-period", "studio-period"),
            &periods,
            state.period,
        );
        state.period = picked.unwrap_or(state.period);
        let (sort, descending) = (library.shelf.sort, library.shelf.descending);
        let now = SORTS.iter().position(|(one, _)| *one == sort).unwrap_or_default();
        let names = SORTS.map(|(_, key)| key);
        let picked = render_select(ui, look, ("s-stu-19-sort", "studio-sort"), &names, now);
        // Every order begins with its usual direction
        if let Some((sort, _)) = picked.and_then(|index| SORTS.get(index)) {
            out.push(StudioCmd::new("studio.library_sort", json!({ "sort": sort })));
        }
        // The arrow shows the direction, the name says what a click does
        let (icon, key) = if descending {
            (Icon::ArrowDown, "studio-sort-descending")
        } else {
            (Icon::ArrowUp, "studio-sort-ascending")
        };
        let spec = IconButtonSpec {
            id: "s-stu-19-direction",
            icon,
            label: &look.i18n.tr(key),
            shortcut: None,
            variant: ButtonVariant::Ghost,
            active: false,
            enabled: true,
        };
        // The other way round
        if icon_button(ui, look.theme, &spec).clicked() {
            out.push(StudioCmd::new(
                "studio.library_sort",
                json!({ "sort": sort, "descending": !descending }),
            ));
        }
    });
}

/// Minutes and seconds of a length.
fn get_length(entry: &Entry) -> String {
    entry.info.duration_ms.map_or_else(String::new, |length| {
        let seconds = length / 1000;
        format!("{}:{:02}", seconds / 60, seconds % 60)
    })
}

/// The picture of a card. While the pointer rests on it, one after the other of its pictures.
fn render_picture(
    ui: &Ui,
    look: &Look<'_>,
    data: &HomeData<'_>,
    (entry, response, place): (&Entry, &Response, Rect),
    (state, pictures): (&mut HomeState, &mut CardPictures),
    out: &mut Vec<StudioCmd>,
) {
    let found = data.shared.pictures(entry);
    let now = ui.input(|input| input.time);
    let mut index = 0;
    // The first picture stays while the pointer only passes
    if response.hovered() {
        index = follow_pointer(ui, state, (entry, now, found.len()), out);
    }
    pictures.paint_one(ui, look, (&entry.path, index, found.get(index)), place);
}

/// The pointer is on the card of `entry` at `now`: asks once for its pictures and answers which of `count` is shown.
fn follow_pointer(
    ui: &Ui,
    state: &mut HomeState,
    (entry, now, count): (&Entry, f64, usize),
    out: &mut Vec<StudioCmd>,
) -> usize {
    ui.ctx().request_repaint_after(Duration::from_secs_f64(STEP));
    let hovered = state.hovered.as_ref().filter(|(path, _)| *path == entry.path);
    // The time counts from the first frame on this card
    if let Some((_, since)) = hovered {
        return get_shown(now - since, count);
    }
    state.hovered = Some((entry.path.clone(), now));
    let params = json!({ "path": entry.path });
    out.push(StudioCmd::new("studio.library_hover", params));
    0
}

/// Which of `count` pictures is shown after the pointer has rested for `seconds`: the still first, then the others in turn.
pub fn get_shown(seconds: f64, count: usize) -> usize {
    let step = (seconds / STEP).floor().max(0.0) as usize;
    // Nothing to change to
    if step == 0 || count < 2 {
        return 0;
    }
    1 + (step - 1) % (count - 1)
}

/// The menu of a card: the folder it is in.
fn render_card_menu(
    ui: &mut Ui,
    look: &Look<'_>,
    (index, entry): (usize, &Entry),
    folders: &[Folder],
    out: &mut Vec<StudioCmd>,
) {
    let id = format!("s-stu-19-card-{index}-menu");
    let spec = IconButtonSpec {
        id: &id,
        icon: Icon::Folder,
        label: &look.i18n.tr("studio-folder-move"),
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled: !folders.is_empty(),
    };
    let button = icon_button(ui, look.theme, &spec);
    // "No folder", then every folder; the one it is in is marked
    let none = look.i18n.tr("studio-folder-none");
    let ids: Vec<String> = (0..=folders.len()).map(|one| format!("{id}-{one}")).collect();
    let is_in = |folder: &Folder| folder.paths.contains(&entry.path);
    let names = std::iter::once((&none, !folders.iter().any(is_in)))
        .chain(folders.iter().map(|folder| (&folder.name, is_in(folder))));
    let entries: Vec<MenuEntry<'_>> = ids
        .iter()
        .zip(names)
        .map(|(id, (name, on))| get_item(id, name, MenuKind::Radio(on)))
        .collect();
    let picked = small_menu(&button, look.theme, &format!("{id}-list"), &entries);
    // The first entry takes it out of every folder
    if let Some(picked) = picked {
        out.push(get_assign(
            &entry.path,
            picked.checked_sub(1).and_then(|at| folders.get(at)),
        ));
    }
}

/// The command that puts a project into `folder`.
fn get_assign(path: &str, folder: Option<&Folder>) -> StudioCmd {
    let op = FolderOp::Assign {
        path: path.to_owned(),
        id: folder.map(|folder| folder.id.clone()),
    };
    StudioCmd::new("studio.folder", json!(op))
}

/// One project or recording.
fn render_card(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &HomeData<'_>,
    (index, entry): (usize, &Entry),
    (state, pictures): (&mut HomeState, &mut CardPictures),
    out: &mut Vec<StudioCmd>,
) {
    let palette = look.theme.palette();
    let (place, response) = ui.allocate_exact_size(vec2(CARD.0, CARD.1), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, &entry.name));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, &format!("s-stu-19-card-{index}"));
    // What is scrolled away costs nothing
    if !ui.is_rect_visible(place) {
        return;
    }
    // The card under the pointer stands out
    let border = if response.hovered() {
        palette.text_tertiary
    } else {
        palette.border
    };
    let stroke = Stroke::new(1.0, border);
    ui.painter()
        .rect(place, RADIUS_MD, palette.bg_card, stroke, StrokeKind::Inside);
    let picture = Rect::from_min_size(place.min, vec2(CARD.0, PICTURE)).shrink(SPACE_4);
    ui.painter().rect_filled(picture, RADIUS_MD, palette.bg_app);
    render_picture(
        ui,
        look,
        data,
        (entry, &response, picture),
        (state, pictures),
        out,
    );
    let foot =
        Rect::from_min_max(pos2(place.left(), picture.bottom()), place.max).shrink2(vec2(SPACE_8, 0.0));
    let builder = egui::UiBuilder::new()
        .max_rect(foot)
        .layout(Layout::right_to_left(Align::Center));
    // The card has its place already: a scope would move the next card down to this line
    render_foot(&mut ui.new_child(builder), look, data, (index, entry), out);
    // The editor opens
    if response.clicked() {
        out.push(StudioCmd::new("studio.open", json!({ "path": entry.path })));
    }
}

/// The name of a card, its length and its menu.
fn render_foot(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &HomeData<'_>,
    (index, entry): (usize, &Entry),
    out: &mut Vec<StudioCmd>,
) {
    let palette = look.theme.palette();
    // Only projects are in folders
    if !entry.raw {
        render_card_menu(ui, look, (index, entry), &data.library.shelf.folders, out);
    }
    ui.label(RichText::new(get_length(entry)).color(palette.text_secondary));
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let name = RichText::new(&entry.name).color(palette.text);
        ui.add(egui::Label::new(name).truncate().selectable(false));
    });
}

/// The cards that are wanted now.
fn get_entries(data: &HomeData<'_>, state: &HomeState) -> Vec<Entry> {
    let days = PERIODS.get(state.period).map_or(0, |(days, _)| *days);
    // Only a folder narrows the projects
    let folder = match &state.section {
        Section::Folder(id) => Some(id.as_str()),
        Section::Projects | Section::Recordings => None,
    };
    let wanted = Wanted {
        raw: state.section == Section::Recordings,
        folder,
        query: &state.query,
        // Any time begins in 1970
        since_ms: if days == 0 {
            0
        } else {
            data.now_ms.saturating_sub(days * DAY)
        },
    };
    let known = data.library.entries.iter().cloned();
    let known = known.map(|entry| data.shared.with_info(entry));
    select_entries(known, &data.library.shelf, &wanted)
}

/// Nothing to show here.
fn render_nothing(ui: &mut Ui, look: &Look<'_>) {
    ui.add_space(SPACE_16);
    let text = RichText::new(look.i18n.tr("studio-home-text")).color(look.theme.palette().text_secondary);
    let label = ui.label(text);
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "s-stu-message");
}

/// Draws Home into `place`.
pub fn render_home(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &HomeData<'_>,
    (state, pictures): (&mut HomeState, &mut CardPictures),
    place: Rect,
) -> Vec<StudioCmd> {
    let mut out = Vec::new();
    let palette = look.theme.palette();
    let (side, main) = place.split_left_right_at_x(place.left() + SIDE);
    ui.painter().rect_filled(side, 0.0, palette.bg_panel);
    ui.painter()
        .vline(side.right(), side.y_range(), Stroke::new(1.0, palette.separator));
    let column = Layout::top_down(Align::Min);
    let builder = egui::UiBuilder::new()
        .max_rect(side.shrink(SPACE_12))
        .layout(column);
    ui.scope_builder(builder, |ui| render_side(ui, look, data.library, state, &mut out));
    let builder = egui::UiBuilder::new()
        .max_rect(main.shrink(SPACE_16))
        .layout(column);
    ui.scope_builder(builder, |ui| {
        render_tools(ui, look, data.library, state, &mut out);
        ui.add_space(SPACE_12);
        let entries = get_entries(data, state);
        // The text says how to get the first one
        if entries.is_empty() {
            render_nothing(ui, look);
        }
        egui::ScrollArea::vertical()
            .id_salt("s-stu-19-cards")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(SPACE_12, SPACE_12);
                    // As many in a row as there is room for
                    for card in entries.iter().enumerate() {
                        render_card(ui, look, data, card, (state, pictures), &mut out);
                    }
                });
            });
    });
    out
}
