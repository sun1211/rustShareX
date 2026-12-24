//! The Add menu with everything that can be put on the timeline, and the Help menu.
//!
//! Original: none (deviation X19, plan v8 U-34).

use super::{Look, StudioCmd};
use crate::edit::EditOp;
use crate::timeline_model::caption_op;
use egui::Ui;
use serde_json::{Value, json};
use sx_studio_model::{AnnotationKind, Editor};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_SM;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, MenuEntry, MenuItem, MenuKind, click_menu, icon_button,
    menu_button,
};

/// The entries of the Add menu: id, name, glyph.
pub const ADDED: [(&str, &str, Icon); 9] = [
    ("s-stu-24-zoom", "studio-block-zoom", Icon::ZoomIn),
    ("s-stu-24-suggest", "studio-add-suggested", Icon::Sparkles),
    ("s-stu-24-speed", "studio-block-speed", Icon::Timer),
    ("s-stu-24-text", "studio-block-text", Icon::Type),
    ("s-stu-24-image", "studio-block-image", Icon::Image),
    ("s-stu-24-arrow", "studio-block-arrow", Icon::ArrowRight),
    ("s-stu-24-blur", "studio-block-blur", Icon::Droplet),
    ("s-stu-24-caption", "studio-block-caption", Icon::MessageSquare),
    ("s-stu-24-audio", "studio-block-audio", Icon::Volume2),
];

/// Where the new block goes.
#[derive(Clone, Copy)]
pub struct AddTarget<'a> {
    /// The project.
    pub editor: &'a Editor,
    /// The position on the timeline.
    pub at: i64,
    /// The length of the timeline.
    pub total_ms: i64,
}

/// The command of the entry `index` of [`ADDED`].
pub fn get_add(index: usize, target: &AddTarget<'_>) -> Option<StudioCmd> {
    let at = target.at;
    let annotation = |kind| EditOp::AddAnnotation {
        kind,
        content: String::new(),
        at,
    };
    // The files are chosen first
    let choose = |purpose: &str| StudioCmd::new("studio.choose_file", json!({ "for": purpose, "at": at }));
    // In the order of the list
    let op = match index {
        0 => EditOp::AddZoom { at },
        1 => EditOp::SuggestZooms,
        2 => EditOp::AddSpeed { at },
        3 => annotation(AnnotationKind::Text),
        // A file is chosen first
        4 => return Some(choose("image")),
        5 => annotation(AnnotationKind::Figure),
        6 => annotation(AnnotationKind::Blur),
        7 => caption_op(target.editor, at, target.total_ms),
        // The same for a sound
        8 => return Some(choose("audio")),
        // There are no more entries
        _ => return None,
    };
    Some(StudioCmd::new(
        "studio.edit",
        serde_json::to_value(op).unwrap_or(Value::Null),
    ))
}

/// An entry that runs something.
fn get_item<'a>((id, icon): (&'a str, Icon), label: &'a str) -> MenuEntry<'a> {
    MenuEntry::Item(MenuItem {
        id,
        label,
        icon: Some(icon),
        shortcut: None,
        kind: MenuKind::Normal,
        enabled: true,
    })
}

/// The one Add menu.
pub fn render_add(ui: &mut Ui, look: &Look<'_>, target: &AddTarget<'_>) -> Option<StudioCmd> {
    let label = look.i18n.tr("studio-add");
    let spec = ButtonSpec {
        id: "s-stu-24",
        label: &label,
        icon: Some(Icon::Plus),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    };
    let button = menu_button(ui, look.theme, &spec);
    // The names have to live as long as the menu
    let names = ADDED.map(|(_, key, _)| look.i18n.tr(key));
    let entries: Vec<MenuEntry<'_>> = ADDED
        .iter()
        .zip(&names)
        .map(|((id, _, icon), name)| get_item((id, *icon), name))
        .collect();
    click_menu(&button, look.theme, "s-stu-24-menu", &entries).and_then(|index| get_add(index, target))
}

/// The one Help menu: the keys and the documentation.
pub fn render_help(ui: &mut Ui, look: &Look<'_>) -> Option<StudioCmd> {
    let spec = IconButtonSpec {
        id: "s-stu-25",
        icon: Icon::CircleHelp,
        label: &look.i18n.tr("studio-help"),
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled: true,
    };
    let button = icon_button(ui, look.theme, &spec);
    let (keys, docs) = (look.i18n.tr("studio-shortcuts"), look.i18n.tr("studio-docs"));
    let entries = [
        get_item(("s-stu-25-keys", Icon::Keyboard), &keys),
        get_item(("s-stu-25-docs", Icon::ExternalLink), &docs),
    ];
    // The first one is a window of the Studio, the second one a page
    match click_menu(&button, look.theme, "s-stu-25-menu", &entries)? {
        0 => Some(StudioCmd::new("studio.keys_dialog", json!({ "open": true }))),
        _ => Some(StudioCmd::new("studio.docs", json!({}))),
    }
}
