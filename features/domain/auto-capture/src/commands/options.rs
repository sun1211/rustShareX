//! The window's settings. Original: `AutoCaptureForm` fields and region button. Ported from: `$TS auto-capture-service.ts`
//! (`configure`, `setRegion`).

use super::{NoParams, meta};
use crate::model::Region;
use crate::rules::{accept_region, clamp_repeat};
use crate::state::{AutoCaptureState, OptionsSlice};
use serde::{Deserialize, Serialize};
use sx_kernel::{Command, CommandError, CommandMeta, Ctx};

/// Parameters of `auto_capture.configure`; absent fields keep their value.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// Seconds between shots.
    #[serde(default)]
    pub repeat_time: Option<f64>,
    /// Hide the main window while running.
    #[serde(default)]
    pub minimize_to_tray: Option<bool>,
    /// Postpone shots while tasks are busy.
    #[serde(default)]
    pub wait_upload: Option<bool>,
    /// True captures the full screen: the stored region is dropped.
    #[serde(default)]
    pub fullscreen: Option<bool>,
}

/// Changes the options.
pub struct Configure;

impl Command for Configure {
    const ID: &'static str = "auto_capture.configure";
    type Params = ConfigureParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.auto_capture.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<(), CommandError> {
        // A repeat time that is not a number is refused before anything changes.
        let repeat = match p.repeat_time {
            Some(v) => {
                Some(clamp_repeat(v).ok_or_else(|| CommandError::InvalidParams("repeatTime".to_owned()))?)
            }
            None => None,
        };
        ctx.write::<OptionsSlice, _>(|o| {
            // Each given field replaces the stored one; the repeat time first.
            if let Some(v) = repeat {
                o.0.repeat_time = v;
            }
            // Window hiding while running.
            if let Some(v) = p.minimize_to_tray {
                o.0.minimize_to_tray = v;
            }
            // Postponing shots while uploads are pending.
            if let Some(v) = p.wait_upload {
                o.0.wait_upload = v;
            }
            // Full screen means no region.
            if p.fullscreen == Some(true) {
                o.0.region = None;
            }
        })
    }
}

/// Parameters of `auto_capture.set_region`.
#[derive(Deserialize, Serialize)]
pub struct SetRegionParams {
    /// What the overlay returned; `None` when the user cancelled it.
    pub region: Option<Region>,
}

/// The answer of `auto_capture.set_region`.
#[derive(Serialize)]
pub struct RegionStored {
    /// The region was kept.
    pub stored: bool,
}

/// Stores the region the user drew.
pub struct SetRegion;

impl Command for SetRegion {
    const ID: &'static str = "auto_capture.set_region";
    type Params = SetRegionParams;
    type Output = RegionStored;

    fn metadata() -> CommandMeta {
        meta("cmd.auto_capture.set_region")
    }

    fn run(ctx: &mut Ctx, p: SetRegionParams) -> Result<RegionStored, CommandError> {
        // A cancelled overlay leaves the stored region alone.
        let Some(region) = p.region else {
            return Ok(RegionStored { stored: false });
        };
        // An empty or inverted rectangle cannot be cropped.
        let region = accept_region(region).ok_or_else(|| CommandError::InvalidParams("region".to_owned()))?;
        ctx.write::<OptionsSlice, _>(|o| o.0.region = Some(region))?;
        Ok(RegionStored { stored: true })
    }
}

/// Counts a request to open the window (`AutoCapture` job); the UI shell shows it.
pub struct OpenWindow;

impl Command for OpenWindow {
    const ID: &'static str = "auto_capture.open_window";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.auto_capture.open_window")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<AutoCaptureState, _>(|s| s.window_opens = s.window_opens.saturating_add(1))
    }
}
