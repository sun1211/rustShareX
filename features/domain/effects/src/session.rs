//! The state of the image effects window and the rules of every command (S-FX-01..03). No egui here: the screens
//! only read this state and report [`Action`]s.
//!
//! Original: `ImageEffectsForm` (presets, effect list, options, preview, packager). Ported from:
//! `$TS packages/ui-dom/src/image-effects/image-effects-window.tsx` and `packager-dialog.tsx`.

use crate::host::{BrowseKind, EffectsHost};
use crate::service::PackStatus;
use std::time::Instant;
use sx_color::Rgba;
use sx_effects::helpers::{Gradient, GradientMode, GradientStop};
use sx_effects::{
    Direction, EffectContext, EffectsState, PresetsState, add_effect, add_preset, apply_preset,
    clear_effects, create_sample_image, duplicate_effect, duplicate_preset, effect_catalog,
    gradient_from_stored, gradient_to_stored, move_effect, move_preset, new_entry_for, normalize_presets,
    remove_effect, remove_preset, rename_preset, set_entry_param, update_entry, update_selected_preset,
};
use sx_raster::RgbaImage;
use sx_sharex_json::Value;

/// A question the window asks before it acts (S-FX-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    /// Remove every effect of the selected preset.
    ClearEffects,
}

/// What the packager dialog shows below its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackMessage {
    /// The preset has no name yet.
    NeedName,
    /// The answer of the last attempt.
    Result(PackStatus),
}

/// The packager dialog (S-FX-02).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackagerForm {
    /// The folder whose pictures go into the package.
    pub assets_folder: String,
    /// The package file.
    pub output: String,
    /// Replace an existing package.
    pub overwrite: bool,
    /// The image effects folder that *Open effects folder* shows.
    pub effects_folder: String,
    /// The last message.
    pub message: Option<PackMessage>,
}

/// The preview of the selected preset on the source picture.
#[derive(Debug, Default)]
pub struct Preview {
    /// The rendered picture.
    pub image: Option<RgbaImage>,
    /// Counts renders, so the texture is uploaded only when it changed.
    pub version: u64,
    /// Time the render took in milliseconds.
    pub millis: u64,
    /// Why the render failed.
    pub error: Option<String>,
}

/// What the window asks its surroundings to do; the window turns these into intents.
#[derive(Clone, Debug, PartialEq)]
pub enum Outgoing {
    /// Save the presets and the selection to the settings.
    SavePresets(PresetsState),
    /// Run the staged file as an image task (upload).
    StartFile(String),
    /// Close the window.
    Close,
}

/// What the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A new preset.
    PresetAdd,
    /// Delete the selected preset.
    PresetRemove,
    /// Copy the selected preset.
    PresetDuplicate,
    /// Move the selected preset one up.
    PresetUp,
    /// Move the selected preset one down.
    PresetDown,
    /// Rename the selected preset.
    PresetRename(String),
    /// Select a preset.
    PresetSelect(usize),
    /// Select an effect of the selected preset.
    EffectSelect(usize),
    /// Enable or disable an effect.
    EffectEnable(usize, bool),
    /// Give the selected effect a name of its own; an empty text removes it.
    EffectRename(String),
    /// Add the catalog effect with this id after the selected one.
    EffectAdd(String),
    /// Remove the selected effect.
    EffectRemove,
    /// Copy the selected effect.
    EffectDuplicate,
    /// Move the selected effect one up.
    EffectUp,
    /// Move the selected effect one down.
    EffectDown,
    /// Ask before removing every effect.
    EffectClear,
    /// Set a parameter of the selected effect.
    Param(String, Value),
    /// Pick a path for a parameter of the selected effect.
    ParamBrowse(String, BrowseKind),
    /// Show the gradient editor of a parameter.
    GradientOpen(String),
    /// Hide the gradient editor.
    GradientClose,
    /// Set the direction of the edited gradient.
    GradientMode(String),
    /// Select a colour stop.
    GradientSelect(usize),
    /// Set the colour of a stop.
    GradientColor(usize, [u8; 4]),
    /// Set the location (percent) of a stop.
    GradientLocation(usize, f64),
    /// Add a stop.
    GradientAdd,
    /// Remove the selected stop.
    GradientRemove,
    /// Yes of the confirmation.
    ConfirmYes,
    /// No of the confirmation.
    ConfirmNo,
    /// Open the packager.
    PackOpen,
    /// Set the assets folder.
    PackAssets(String),
    /// Set the package path.
    PackOutput(String),
    /// Set overwrite.
    PackOverwrite(bool),
    /// Pick the assets folder.
    PackBrowseAssets,
    /// Pick the package path.
    PackBrowseOutput,
    /// Create the package.
    PackCreate,
    /// Show the package's folder.
    PackOpenFolder,
    /// Close the packager.
    PackClose,
    /// Import a dropped package.
    Import(String),
    /// Show the result in the viewer.
    OpenImage,
    /// Copy the result.
    Clipboard,
    /// Save the result.
    Save,
    /// Upload the result.
    Upload,
    /// Open the help page.
    Page,
    /// Close the window.
    Close,
    /// Render the preview now.
    Refresh,
}

/// The window's state.
pub struct EffectsSession {
    /// The presets and the selection.
    pub presets: PresetsState,
    /// The selected effect of the selected preset.
    pub selected_effect: Option<usize>,
    /// Opened with a picture (a tool) rather than to manage presets.
    pub tool_mode: bool,
    /// The open question.
    pub confirm: Option<Confirm>,
    /// The open packager.
    pub packager: Option<PackagerForm>,
    /// The parameter whose gradient is edited, and the selected stop.
    pub gradient: Option<(String, usize)>,
    /// The preview.
    pub preview: Preview,
    /// A change waits for a render.
    pub dirty: bool,
    source: Option<RgbaImage>,
    last_saved: Option<String>,
    /// The code of why the last dropped package was refused.
    pub import_error: Option<String>,
    outbox: Vec<Outgoing>,
}

/// The last location of a gradient stop, in percent.
const MAX_LOCATION: f64 = 100.0;

impl EffectsSession {
    /// A window on `presets`, previewing `source` (the sample picture when `None`).
    #[must_use]
    pub fn new(presets: &PresetsState, source: Option<RgbaImage>, tool_mode: bool) -> Self {
        let presets = normalize_presets(presets);
        // Without a tool picture the preview shows the sample
        let source = source.or_else(|| create_sample_image().ok());
        let selected_effect = Self::first_effect(&presets);
        Self {
            presets,
            selected_effect,
            tool_mode,
            confirm: None,
            packager: None,
            gradient: None,
            preview: Preview::default(),
            dirty: true,
            source,
            last_saved: None,
            import_error: None,
            outbox: Vec::new(),
        }
    }

    /// The first effect of the selected preset, when it has one.
    fn first_effect(presets: &PresetsState) -> Option<usize> {
        let count = presets
            .presets
            .get(presets.selected)
            .map_or(0, |p| p.effects.len());
        (count > 0).then_some(0)
    }

    /// Replaces the source picture (a tool opened with another file).
    pub fn set_source(&mut self, source: RgbaImage, tool_mode: bool) {
        self.source = Some(source);
        self.tool_mode = tool_mode;
        self.dirty = true;
    }

    /// Replaces the presets (a settings reload); the selection of an effect restarts.
    pub fn set_presets(&mut self, presets: &PresetsState) {
        self.presets = normalize_presets(presets);
        self.selected_effect = Self::first_effect(&self.presets);
        self.dirty = true;
    }

    /// What the window asked for since the last call.
    pub fn take_outgoing(&mut self) -> Vec<Outgoing> {
        std::mem::take(&mut self.outbox)
    }

    /// The effects of the selected preset with the selected one.
    fn effects_state(&self) -> EffectsState {
        let effects = self
            .presets
            .presets
            .get(self.presets.selected)
            .map(|p| p.effects.clone())
            .unwrap_or_default();
        EffectsState {
            effects,
            selected: self.selected_effect,
        }
    }

    /// Stores new presets, saves them and asks for a new preview.
    fn commit(&mut self, next: PresetsState) {
        self.presets = next;
        self.outbox.push(Outgoing::SavePresets(self.presets.clone()));
        self.dirty = true;
    }

    /// Stores a new effect list in the selected preset.
    fn commit_effects(&mut self, next: EffectsState) {
        let effects = next.effects;
        let state = update_selected_preset(&self.presets, |preset| sx_effects::ImagePreset {
            name: preset.name.clone(),
            effects: effects.clone(),
        });
        self.selected_effect = next.selected;
        self.commit(state);
    }

    /// Changes a preset list operation and resets the effect selection.
    fn commit_presets(&mut self, next: PresetsState) {
        self.commit(next);
        self.selected_effect = Self::first_effect(&self.presets);
        self.gradient = None;
    }

    /// Renders the selected preset on the source picture.
    pub fn refresh(&mut self) {
        self.dirty = false;
        let started = Instant::now();
        // Without a picture or a preset there is nothing to render
        let (Some(preset), Some(source)) = (self.presets.presets.get(self.presets.selected), &self.source)
        else {
            return;
        };
        let context = EffectContext::new(true);
        // A failing effect shows its message instead of a picture
        match apply_preset(effect_catalog(), preset, source, &context) {
            Ok(applied) => {
                self.preview.image = Some(applied.image);
                self.preview.error = None;
                self.preview.version = self.preview.version.saturating_add(1);
            }
            Err(error) => self.preview.error = Some(error.to_string()),
        }
        self.preview.millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    }

    /// The final picture of the selected preset (not a preview run).
    fn final_image(&self) -> Option<RgbaImage> {
        let preset = self.presets.presets.get(self.presets.selected)?;
        let source = self.source.as_ref()?;
        let applied = apply_preset(effect_catalog(), preset, source, &EffectContext::new(false)).ok()?;
        Some(applied.image)
    }

    /// The name of the selected preset.
    #[must_use]
    pub fn preset_name(&self) -> &str {
        self.presets
            .presets
            .get(self.presets.selected)
            .map_or("", |p| p.name.as_str())
    }

    /// Carries out one action.
    pub fn apply(&mut self, action: Action, host: &dyn EffectsHost) {
        // One branch per case
        match action {
            Action::PresetAdd => self.commit_presets(add_preset(&self.presets)),
            Action::PresetRemove => self.commit_presets(remove_preset(&self.presets)),
            Action::PresetDuplicate => self.commit_presets(duplicate_preset(&self.presets)),
            Action::PresetUp => self.commit_presets(move_preset(&self.presets, Direction::Up)),
            Action::PresetDown => self.commit_presets(move_preset(&self.presets, Direction::Down)),
            Action::PresetRename(name) => self.commit(rename_preset(&self.presets, &name)),
            Action::PresetSelect(index) => self.select_preset(index),
            Action::EffectSelect(index) => self.select_effect(index),
            Action::EffectEnable(index, on) => self.enable_effect(index, on),
            Action::EffectRename(name) => self.rename_effect(name),
            Action::EffectAdd(id) => {
                self.commit_effects(add_effect(&self.effects_state(), new_entry_for(&id)))
            }
            Action::EffectRemove => self.commit_effects(remove_effect(&self.effects_state())),
            Action::EffectDuplicate => self.commit_effects(duplicate_effect(&self.effects_state())),
            Action::EffectUp => self.commit_effects(move_effect(&self.effects_state(), Direction::Up)),
            Action::EffectDown => self.commit_effects(move_effect(&self.effects_state(), Direction::Down)),
            Action::EffectClear => self.confirm = Some(Confirm::ClearEffects),
            Action::Param(key, value) => self.set_param(&key, value),
            Action::ParamBrowse(key, kind) => self.browse_param(&key, kind, host),
            Action::ConfirmYes => self.answer(true),
            Action::ConfirmNo => self.answer(false),
            Action::Import(path) => self.import(&path, host),
            Action::Refresh => self.refresh(),
            Action::Close => self.outbox.push(Outgoing::Close),
            Action::Page => host.open_page(),
            Action::OpenImage | Action::Clipboard | Action::Save | Action::Upload => {
                self.run_result(&action, host)
            }
            Action::GradientOpen(_)
            | Action::GradientClose
            | Action::GradientMode(_)
            | Action::GradientSelect(_)
            | Action::GradientColor(..)
            | Action::GradientLocation(..)
            | Action::GradientAdd
            | Action::GradientRemove => self.edit_gradient(action),
            Action::PackOpen
            | Action::PackAssets(_)
            | Action::PackOutput(_)
            | Action::PackOverwrite(_)
            | Action::PackBrowseAssets
            | Action::PackBrowseOutput
            | Action::PackCreate
            | Action::PackOpenFolder
            | Action::PackClose => self.edit_packager(action, host),
        }
    }

    /// Selects a preset (no save: the selection is part of the saved state, so it is saved too).
    fn select_preset(&mut self, index: usize) {
        // An index past the list keeps the selection
        if index >= self.presets.presets.len() {
            return;
        }
        let next = PresetsState {
            presets: self.presets.presets.clone(),
            selected: index,
        };
        self.commit_presets(next);
    }

    /// Selects an effect of the selected preset.
    fn select_effect(&mut self, index: usize) {
        // An index past the list keeps the selection
        if index < self.effects_state().effects.len() {
            self.selected_effect = Some(index);
            self.gradient = None;
        }
    }

    /// Turns one effect on or off.
    fn enable_effect(&mut self, index: usize, on: bool) {
        // Steps of `enable_effect`, in order:
        let next = update_entry(&self.effects_state(), index, |entry| {
            let mut changed = entry.clone();
            changed.enabled = on;
            changed
        });
        self.commit_effects(next);
    }

    /// Names the selected effect; an empty name goes back to the effect's own.
    fn rename_effect(&mut self, name: String) {
        // Without a selected effect there is nothing to name
        let Some(index) = self.selected_effect else {
            return;
        };
        let next = update_entry(&self.effects_state(), index, |entry| {
            let mut changed = entry.clone();
            changed.name = (!name.is_empty()).then(|| name.clone());
            changed
        });
        self.commit_effects(next);
    }

    /// Sets one parameter of the selected effect.
    fn set_param(&mut self, key: &str, value: Value) {
        // Without a selected effect there is nothing to edit
        let Some(index) = self.selected_effect else {
            return;
        };
        let next = update_entry(&self.effects_state(), index, |entry| {
            set_entry_param(entry, key, value.clone())
        });
        self.commit_effects(next);
    }

    /// Browses a path for a parameter and stores it.
    fn browse_param(&mut self, key: &str, kind: BrowseKind, host: &dyn EffectsHost) {
        let current = self.param_text(key);
        // A cancelled dialog changes nothing
        if let Some(path) = host.browse(kind, &current) {
            self.set_param(key, Value::String(path));
        }
    }

    /// The text of a parameter of the selected effect.
    fn param_text(&self, key: &str) -> String {
        let state = self.effects_state();
        state
            .selected
            .and_then(|i| state.effects.get(i))
            .and_then(|entry| entry.params.get(key))
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    /// The answer of the open confirmation.
    fn answer(&mut self, yes: bool) {
        let asked = self.confirm.take();
        // Only Yes does what was asked
        if yes && asked == Some(Confirm::ClearEffects) {
            self.commit_effects(clear_effects());
        }
    }

    /// Adds a dropped package as a new, selected preset.
    fn import(&mut self, path: &str, host: &dyn EffectsHost) {
        // A refused package changes nothing but says why
        let preset = match host.import_package(path) {
            Ok(preset) => preset,
            Err(code) => {
                self.import_error = Some(code.to_owned());
                // A refused package adds no preset
                return;
            }
        };
        self.import_error = None;
        let mut presets = self.presets.presets.clone();
        presets.push(preset);
        let selected = presets.len().saturating_sub(1);
        self.commit_presets(PresetsState { presets, selected });
    }

    /// The footer commands that work on the final picture.
    #[allow(
        clippy::wildcard_enum_match_arm,
        reason = "only some variants matter here; the rest are intentionally ignored"
    )]
    fn run_result(&mut self, action: &Action, host: &dyn EffectsHost) {
        // A failed render has nothing to hand over
        let Some(image) = self.final_image() else {
            return;
        };
        // One branch per case
        match action {
            Action::OpenImage => host.open_image(&image),
            Action::Clipboard => host.copy_image(&image),
            Action::Save => {
                // The next save starts at the file of this one
                if let Some(path) = host.save_image(&image, self.last_saved.as_deref()) {
                    self.last_saved = Some(path);
                }
            }
            // The upload is an image task on a staged file
            _ => {
                // Only act when the condition holds
                if let Some(path) = host.stage_image(&image) {
                    self.outbox.push(Outgoing::StartFile(path));
                }
            }
        }
    }

    /// The edited gradient of the selected effect.
    fn current_gradient(&self, key: &str) -> Gradient {
        let state = self.effects_state();
        let stored = state
            .selected
            .and_then(|i| state.effects.get(i))
            .and_then(|entry| entry.params.get(key));
        gradient_from_stored(stored)
    }

    /// Applies one gradient command.
    #[allow(
        clippy::wildcard_enum_match_arm,
        reason = "only some variants matter here; the rest are intentionally ignored"
    )]
    fn edit_gradient(&mut self, action: Action) {
        // Open and close only move the editor
        match &action {
            Action::GradientOpen(key) => {
                self.gradient = Some((key.clone(), 0));
                // Leave early: nothing more to do here
                return;
            }
            Action::GradientClose => {
                self.gradient = None;
                // Leave early: nothing more to do here
                return;
            }
            _ => {}
        }
        // Without a value there is nothing to do
        let Some((key, stop)) = self.gradient.clone() else {
            // Leave early: nothing more to do here
            return;
        };
        let mut gradient = self.current_gradient(&key);
        let mut selected = stop;
        // One branch per case
        match action {
            Action::GradientSelect(index) => selected = index,
            Action::GradientMode(name) => {
                // An unknown direction keeps the current one
                if let Some(mode) = GradientMode::from_name(&name) {
                    gradient.mode = mode;
                }
            }
            Action::GradientColor(index, [r, g, b, a]) => {
                // Only act when the condition holds
                if let Some(item) = gradient.colors.get_mut(index) {
                    item.color = Rgba { r, g, b, a };
                }
            }
            Action::GradientLocation(index, location) => {
                // Only act when the condition holds
                if let Some(item) = gradient.colors.get_mut(index) {
                    item.location = location.clamp(0.0, MAX_LOCATION);
                }
            }
            Action::GradientAdd => {
                // The new stop copies the last one, at the end
                let color = gradient.colors.last().map_or(
                    Rgba {
                        r: 255,
                        g: 255,
                        b: 255,
                        a: 255,
                    },
                    |s| s.color,
                );
                gradient.colors.push(GradientStop {
                    color,
                    location: MAX_LOCATION,
                });
                selected = gradient.colors.len().saturating_sub(1);
            }
            Action::GradientRemove => {
                // A gradient keeps at least two stops
                if gradient.colors.len() > 2 && selected < gradient.colors.len() {
                    gradient.colors.remove(selected);
                    selected = selected.min(gradient.colors.len().saturating_sub(1));
                }
            }
            _ => {}
        }
        self.gradient = Some((key.clone(), selected));
        self.set_param(&key, gradient_to_stored(&gradient));
    }

    /// Applies one packager command.
    #[allow(
        clippy::wildcard_enum_match_arm,
        reason = "only some variants matter here; the rest are intentionally ignored"
    )]
    fn edit_packager(&mut self, action: Action, host: &dyn EffectsHost) {
        // Opening builds the form from the preset's name
        if action == Action::PackOpen {
            self.open_packager(host);
            return;
        }
        // Without a value there is nothing to do
        let Some(form) = self.packager.as_mut() else {
            // Leave early: nothing more to do here
            return;
        };
        // One branch per case
        match action {
            Action::PackAssets(text) => form.assets_folder = text,
            Action::PackOutput(text) => form.output = text,
            Action::PackOverwrite(on) => form.overwrite = on,
            Action::PackBrowseAssets => {
                // Only act when the condition holds
                if let Some(path) = host.browse(BrowseKind::Folder, &form.assets_folder) {
                    form.assets_folder = path;
                }
            }
            Action::PackBrowseOutput => {
                // Only act when the condition holds
                if let Some(path) = host.browse(BrowseKind::Package, &form.output) {
                    form.output = path;
                }
            }
            Action::PackClose => self.packager = None,
            Action::PackOpenFolder => host.open_folder(&form.effects_folder),
            Action::PackCreate => self.create_package(host),
            _ => {}
        }
    }

    /// Opens the packager with the defaults of the preset's name.
    fn open_packager(&mut self, host: &dyn EffectsHost) {
        let name = self.preset_name().trim().to_owned();
        // A preset without a name cannot be packed: the dialog says so
        if name.is_empty() {
            self.packager = Some(PackagerForm {
                assets_folder: String::new(),
                output: String::new(),
                overwrite: false,
                // The folder does not depend on the name
                effects_folder: host.packager_defaults("").effects_folder,
                message: Some(PackMessage::NeedName),
            });
            // Leave early: nothing more to do here
            return;
        }
        let defaults = host.packager_defaults(&name);
        self.packager = Some(PackagerForm {
            assets_folder: defaults.assets_folder,
            output: defaults.output,
            overwrite: false,
            effects_folder: defaults.effects_folder,
            message: None,
        });
    }

    /// Writes the package the form describes.
    fn create_package(&mut self, host: &dyn EffectsHost) {
        // Without a value there is nothing to do
        let Some(preset) = self.presets.presets.get(self.presets.selected).cloned() else {
            // Leave early: nothing more to do here
            return;
        };
        // Without a value there is nothing to do
        let Some(form) = self.packager.as_mut() else {
            // Leave early: nothing more to do here
            return;
        };
        // The name is the package's identity
        if preset.name.trim().is_empty() {
            form.message = Some(PackMessage::NeedName);
            return;
        }
        let status = host.package(&preset, &form.assets_folder, &form.output, form.overwrite);
        form.message = Some(PackMessage::Result(status));
    }
}

/// The catalog key of the text a packager message shows.
#[must_use]
pub fn get_pack_message_key(message: PackMessage) -> &'static str {
    match message {
        PackMessage::NeedName => "fx-pack-need-name",
        PackMessage::Result(PackStatus::Created) => "fx-pack-created",
        PackMessage::Result(PackStatus::AssetsOutside) => "fx-pack-outside",
        PackMessage::Result(PackStatus::NoOutput) => "fx-pack-no-output",
        PackMessage::Result(PackStatus::Exists) => "fx-pack-exists",
        PackMessage::Result(PackStatus::Failed) => "fx-pack-failed",
    }
}
