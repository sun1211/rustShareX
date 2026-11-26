//! The effect contract: categories, execution modes, the context, and `define_effect`.
//!
//! Original: `ImageEffect` and the `ImageEffectsLib` base classes. Ported from: `$TS .../image-effects/{types,define}.ts`.
//! Deviation: the Rust API is synchronous and cancellation is a shared flag instead of an `AbortSignal`; the row-band runner
//! of the `$TS` context is a performance feature of the batch cards.

use crate::error::EffectError;
use crate::params::{EffectParam, resolve_values};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// The editor's effect groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectCategory {
    /// Crop, resize, rotate and the like.
    Manipulations,
    /// Colour changes.
    Adjustments,
    /// Blur, shadow and the like.
    Filters,
    /// Text, borders, images drawn onto the picture.
    Drawings,
}

/// Whether an effect opens a parameter panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionMode {
    /// Has parameters; a preview is shown while they change.
    Previewable,
    /// Runs at once.
    Immediate,
}

/// Where a package's pictures are read from (effects such as DrawImage and DrawParticles use it).
pub trait EffectAssetReader: Send + Sync {
    /// The decoded picture of a stored path, if it is available.
    fn read_image(&self, path: &str) -> Option<RgbaImage>;
    /// The picture file names directly inside a folder.
    fn list_image_files(&self, folder: &str) -> Vec<String>;
}

/// What an effect may use besides the picture.
#[derive(Clone)]
pub struct EffectContext {
    /// True while the user is still changing parameters (cheaper work is allowed).
    pub is_preview: bool,
    cancelled: Arc<AtomicBool>,
    /// Package assets, when the preset came with any.
    pub assets: Option<Arc<dyn EffectAssetReader>>,
    /// A source of numbers in 0..1 for the random effects; the process default when absent.
    pub random: Option<Arc<dyn Fn() -> f64 + Send + Sync>>,
}

impl EffectContext {
    /// A context without assets and with the default random source.
    pub fn new(is_preview: bool) -> Self {
        Self {
            is_preview,
            cancelled: Arc::new(AtomicBool::new(false)),
            assets: None,
            random: None,
        }
    }

    /// Asks every clone of this context to stop.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Whether `cancel` was called.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// The same context with a package asset reader.
    #[must_use]
    pub fn with_assets(mut self, assets: Arc<dyn EffectAssetReader>) -> Self {
        self.assets = Some(assets);
        self
    }
}

/// The apply function of an effect: the source is never changed, the result is a new picture.
pub type ApplyFn =
    Arc<dyn Fn(&RgbaImage, &Object, &EffectContext) -> Result<RgbaImage, EffectError> + Send + Sync>;

/// A registered effect.
pub trait ImageEffect: Send + Sync {
    /// Unique id (compared ignoring case).
    fn id(&self) -> &str;
    /// The shown name.
    fn name(&self) -> &str;
    /// The group.
    fn category(&self) -> EffectCategory;
    /// Icon name of the UI.
    fn icon_key(&self) -> &str;
    /// Tooltip.
    fn description(&self) -> &str;
    /// Panel or immediate.
    fn execution_mode(&self) -> ExecutionMode;
    /// The parameter schema.
    fn parameters(&self) -> &[EffectParam];
    /// Applies the effect with already resolved values.
    fn apply(
        &self,
        image: &RgbaImage,
        values: &Object,
        context: &EffectContext,
    ) -> Result<RgbaImage, EffectError>;
}

/// The parts of an effect a feature module writes.
pub struct EffectSpec {
    /// Unique id.
    pub id: String,
    /// The shown name.
    pub name: String,
    /// Icon name.
    pub icon_key: String,
    /// Tooltip.
    pub description: String,
    /// The parameter schema.
    pub parameters: Vec<EffectParam>,
    /// Explicit mode; Previewable when there are parameters, otherwise Immediate.
    pub execution_mode: Option<ExecutionMode>,
    /// The body.
    pub apply: ApplyFn,
}

/// An effect built from a spec.
struct DefinedEffect {
    category: EffectCategory,
    mode: ExecutionMode,
    spec: EffectSpec,
}

impl ImageEffect for DefinedEffect {
    fn id(&self) -> &str {
        &self.spec.id
    }
    fn name(&self) -> &str {
        &self.spec.name
    }
    fn category(&self) -> EffectCategory {
        self.category
    }
    fn icon_key(&self) -> &str {
        &self.spec.icon_key
    }
    fn description(&self) -> &str {
        &self.spec.description
    }
    fn execution_mode(&self) -> ExecutionMode {
        self.mode
    }
    fn parameters(&self) -> &[EffectParam] {
        &self.spec.parameters
    }
    fn apply(
        &self,
        image: &RgbaImage,
        values: &Object,
        context: &EffectContext,
    ) -> Result<RgbaImage, EffectError> {
        (self.spec.apply)(image, values, context)
    }
}

/// Whether an effect has anything to edit.
pub fn has_parameters(params: &[EffectParam]) -> bool {
    !params.is_empty()
}

/// Builds an effect of a category from its spec.
pub fn define_effect(category: EffectCategory, spec: EffectSpec) -> Arc<dyn ImageEffect> {
    // An explicit mode wins; otherwise the parameters decide
    let mode = spec
        .execution_mode
        // With parameters the effect opens a panel (previewable), without it runs at once
        .unwrap_or(if has_parameters(&spec.parameters) {
            ExecutionMode::Previewable
        } else {
            ExecutionMode::Immediate
        });
    Arc::new(DefinedEffect { category, mode, spec })
}

/// Original: menu text — an effect that opens a panel ends with an ellipsis.
pub fn browser_label(name: &str, mode: ExecutionMode) -> String {
    match mode {
        ExecutionMode::Previewable => format!("{name}..."),
        ExecutionMode::Immediate => name.to_owned(),
    }
}

/// Resolves the raw values against an effect's schema and applies it.
pub(crate) fn run_effect(
    effect: &dyn ImageEffect,
    image: &RgbaImage,
    raw: Option<&Object>,
    context: &EffectContext,
) -> Result<RgbaImage, EffectError> {
    let values = resolve_values(effect.parameters(), raw);
    effect.apply(image, &values, context)
}
