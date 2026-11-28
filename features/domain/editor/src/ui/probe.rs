//! The e2e probe of the editor window: the state a test reads instead of the `$TS` `window.__sharexEditor` hook.
//!
//! Original: none. Ported from: `$TS apps/desktop/e2e/support/editor.ts` (`core`, `pictureSize`, `toScreen`). Only an
//! e2e build reads it (`editor.probe` of the app's control channel); a normal run never builds a snapshot.

use super::window::EditorWindow;
use crate::hub::ProbeData;
use crate::session::Screen;
use serde_json::{Value, json};

impl EditorWindow {
    /// Applies the core commands an e2e case queued (`editor.core`): the stand-in of `$TS` `core(page, "(c) => …")`.
    pub(super) fn apply_probe_commands(&mut self) {
        // A window without a hub, or without a reader, takes no commands
        let Some(link) = self.link.as_ref().filter(|l| l.hub.probe_enabled()) else {
            return;
        };
        // One command at a time, in the order they were queued
        for command in link.hub.take_commands() {
            let number = |key: &str| command.get(key).and_then(Value::as_f64);
            let text = |key: &str| command.get(key).and_then(Value::as_str).map(str::to_owned);
            let flag = |key: &str| command.get(key).and_then(Value::as_bool);
            // Each op names one core call
            match command.get("op").and_then(Value::as_str) {
                // `core.changeStyle({...})`: only the keys present apply
                Some("style") => self.state.core.change_style(&sx_editor_core::StylePatch {
                    selected_color: text("selectedColor"),
                    stroke_width: number("strokeWidth"),
                    corner_radius: number("cornerRadius"),
                    fill_color: text("fillColor"),
                    text_color: text("textColor"),
                    font_size: number("fontSize"),
                    shadow_enabled: flag("shadowEnabled"),
                    effect_strength: number("effectStrength"),
                    ..sx_editor_core::StylePatch::default()
                }),
                // `core.select(core.annotations[index].id)`
                Some("select") => {
                    let index = number("index").map_or(0, |n| n as usize);
                    let id = self.state.core.annotations().get(index).map(|a| a.id.clone());
                    self.state.core.select(id.as_deref());
                }
                // `core.deselect()`
                Some("deselect") => self.state.core.deselect(),
                // The toolbar customisation dialog (the task settings entry point is not built; see the handoff of R6-07)
                Some("customize") => super::bars::open_customize(&self.state, &mut self.chrome),
                // Anything else is ignored: the probe never fails a frame
                _ => {}
            }
        }
    }

    /// Publishes this frame's state to the hub when a probe reader asked for it.
    pub(super) fn publish_probe(&self, canvas: Option<egui::Rect>) {
        // A window without a hub, or without a reader, builds nothing
        let Some(link) = self.link.as_ref().filter(|l| l.hub.probe_enabled()) else {
            return;
        };
        link.hub.publish_probe(ProbeData {
            json: self.probe_json(canvas),
            image: self.state.core.source_image_shared(),
        });
    }

    /// How many pixels of the shown picture (annotations drawn in) are clearly red: a default stroke is `#EF4444`.
    fn red_pixels(&self) -> usize {
        // No picture, no pixels
        let Some(pixels) = self.state.composite.pixels() else {
            return 0;
        };
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] > 200 && px[1] < 110 && px[2] < 110)
            .count()
    }

    /// The counters, ids and geometry the e2e cases assert on; never a pixel.
    fn probe_json(&self, canvas: Option<egui::Rect>) -> Value {
        let core = &self.state.core;
        let (width, height) = core.canvas_size();
        let view = self.state.viewport();
        let annotations: Vec<Value> = core
            .annotations()
            .iter()
            .map(|a| {
                // The whole annotation as the engine serialises it, plus the fields the cases read most
                let full = serde_json::to_value(a).unwrap_or(Value::Null);
                json!({
                    "id": a.id,
                    "type": format!("{:?}", a.annotation_type()),
                    "text": full.get("Text").cloned().unwrap_or(Value::Null),
                    "x": a.start_point.x,
                    "y": a.start_point.y,
                    "endX": a.end_point.x,
                    "endY": a.end_point.y,
                    "strokeWidth": a.stroke_width,
                    "full": full,
                })
            })
            .collect();
        let options = core.tool_options();
        let toolbar: Vec<Value> = core
            .toolbar_items()
            .iter()
            .map(|i| json!({ "tool": i.tool.map(|t| t.name()), "hotkey": i.hotkey, "visible": i.is_visible }))
            .collect();
        let selected = core.selected_annotation();
        json!({
            "screen": match self.state.session.screen() {
                Screen::Start => "start",
                Screen::Editor => "editor",
            },
            "session": self.link.as_ref().and_then(|l| l.id),
            "hasPicture": self.state.has_picture(),
            "width": width,
            "height": height,
            "dirty": self.state.is_dirty(),
            "file": self.path,
            "tool": core.active_tool().name(),
            "zoom": view.zoom,
            "offsetX": view.offset_x,
            "offsetY": view.offset_y,
            "canvas": canvas.map(|r| json!({
                "x": r.min.x, "y": r.min.y, "width": r.width(), "height": r.height(),
            })),
            "annotations": annotations,
            "selectedId": selected.map(|a| a.id.clone()),
            "selectedStart": selected.map(|a| json!({ "x": a.start_point.x, "y": a.start_point.y })),
            "undoCount": core.undo_count(),
            "redoCount": core.redo_count(),
            "cropOverlay": core.crop_overlay().map(|r| json!({
                "x": r.x, "y": r.y, "width": r.width, "height": r.height,
            })),
            "cropActive": core.is_crop_active(),
            "numberCounter": core.number_counter(),
            "favoriteEffects": options.favorite_effects,
            "recentEffects": options.recent_effects,
            "recentFiles": options.recent_image_files,
            "redPixels": self.red_pixels(),
            "toolbar": toolbar,
            "style": self.style_json(),
            "shadow": {
                "blurRadius": options.shadow_blur_radius,
                "offsetX": options.shadow_offset_x,
                "offsetY": options.shadow_offset_y,
                "opacity": options.shadow_opacity,
                "color": options.shadow_color_hex,
            },
            "background": {
                "type": options.background_type,
                "margin": options.background_margin,
                "padding": options.background_padding,
                "smartPadding": options.background_smart_padding,
                "roundedCorner": options.background_rounded_corner,
                "shadowRadius": options.background_shadow_radius,
                "gradient1": options.background_gradient_color1_hex,
                "gradient2": options.background_gradient_color2_hex,
                "color": options.background_color_hex,
                "imagePath": options.background_image_path,
                "ratio": core.background_ratio(),
            },
            "toolbarsHidden": self.state.toolbars_hidden,
            "exitDialog": self.exit_dialog,
            "backgroundOpen": self.chrome.background_open,
            "notice": self.chrome.notice,
        })
    }
    /// The drawing style of the options bar as the cases read it.
    fn style_json(&self) -> Value {
        let style = self.state.core.style();
        json!({

                "strokeWidth": style.stroke_width,
                "selectedColor": style.selected_color,
                "fillColor": style.fill_color,
                "cornerRadius": style.corner_radius,
                "shadowEnabled": style.shadow_enabled,
                "effectStrength": style.effect_strength,
                "fontSize": style.font_size,
                "textColor": style.text_color,
                "fontFamily": style.font_family,
                "textBold": style.text_bold,
                "textItalic": style.text_italic,
                "textUnderline": style.text_underline,
                "textHorizontalAlignment": format!("{:?}", style.text_horizontal_alignment),
                "borderStyle": format!("{:?}", style.border_style),
                "arrowStyle": format!("{:?}", style.arrow_style),
                "cursorType": format!("{:?}", style.cursor_type),
                "stepType": format!("{:?}", style.step_type),
                "tail": style.tail,
                "freehandArrow": style.freehand_arrow,
                "effectEllipse": style.effect_ellipse,
                "spotlightBlur": style.spotlight_blur,
        })
    }
}
