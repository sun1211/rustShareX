//! Registers the window of the Studio (S-STU-10) and its strings (X19, plan v8 K-08).

use crate::logging::Logger;
use std::sync::Arc;
use sx_feature_studio::STUDIO_EN;
use sx_feature_studio::hub::{StudioHub, Waker};
use sx_feature_studio::ui::shell::StudioWindow;
use sx_shell::{Shell, ViewportKind};

/// The window over the hub of the feature; `waker` asks the UI for a frame when a picture is ready.
pub fn install_studio_window(shell: &mut Shell, log: &Logger, hub: Arc<StudioHub>, waker: Waker) {
    // Kept as text until a key is missing from the parsed catalogs (row K7-03)
    shell.i18n_mut().add_lazy_resource("en", "studio", STUDIO_EN);
    hub.set_waker(waker);
    let window = Box::new(StudioWindow::new(hub));
    // A window that cannot register is logged and the rest still install
    if let Err(error) = shell.windows_mut().register(ViewportKind::Studio, window) {
        log.info(&format!("studio window content: {error}"));
    }
}
