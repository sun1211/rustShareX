//! R-13: no entry of the main or tray menu is dead. Animated GIF maker, Video player and Actions toolbar used to be
//! dropped by `menu_intent` (it returned `None`), so a click did nothing and no test noticed.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_contracts::capabilities::{PlatformFeature as P, SupportLevel};
use sx_feature_main_window::ui::{menu_intents, menu_intents_with};
use sx_menu_model::{
    Capabilities, ExtraTool, MenuAction, MenuContext, Platform, build_main_menu, build_tray_menu,
    flatten_items,
};
use sx_shell::intents::Intent;
use sx_shell::kinds::ViewportKind;

/// The entries the app window itself runs (`apps/desktop/src/app.rs` `run_tray_picks`), so the window has no intent for them.
const WINDOW_OWNED: [&str; 1] = ["exit"];

/// A macOS menu context with every feature the menus can offer.
fn context() -> MenuContext {
    let caps = Capabilities::from_pairs(&[
        (P::CaptureDisplays, SupportLevel::Full),
        (P::CaptureRegionOverlay, SupportLevel::Full),
        (P::CaptureWindow, SupportLevel::Full),
        (P::WindowsDetect, SupportLevel::Full),
        (P::UploadHttp, SupportLevel::Full),
        (P::RecordVideo, SupportLevel::Full),
        (P::RecordGif, SupportLevel::Full),
        (P::CaptureScrolling, SupportLevel::Full),
        (P::CaptureAuto, SupportLevel::Full),
        (P::Ffmpeg, SupportLevel::Full),
    ]);
    MenuContext::new(Platform::Macos, caps)
}

/// The one command a menu action runs, as its id.
fn command_id(action: &MenuAction) -> String {
    // Exactly one command request, nothing else
    match menu_intents(action).as_slice() {
        [Intent::Run(request)] => request.id.clone(),
        other => panic!("expected one command, got {}", other.len()),
    }
}

/// Covers: [S-TOOL-18] [S-TOOL-17] each window-only Tools entry opens its own window
#[test]
fn the_gif_maker_and_the_video_player_entries_open_their_windows() {
    // 1. Animated GIF maker opens the GIF maker window, once
    let gif = menu_intents(&MenuAction::OpenTool {
        tool: ExtraTool::AnimatedGifMaker,
    });
    assert!(
        matches!(gif.as_slice(), [Intent::OpenViewport(ViewportKind::GifMaker)]),
        "gif maker: {} intents",
        gif.len()
    );
    // 2. Video player opens the player window, once
    let player = menu_intents(&MenuAction::OpenTool {
        tool: ExtraTool::VideoPlayer,
    });
    assert!(
        matches!(
            player.as_slice(),
            [Intent::OpenViewport(ViewportKind::VideoPlayer)]
        ),
        "video player: {} intents",
        player.len()
    );
}

/// Covers: [S-TOOL-21][UI-F-5-02] the Index folder entry opens the Directory indexer window; the other jobs of the menu still run as jobs
#[test]
fn the_index_folder_entry_opens_the_directory_indexer_window() {
    // 1. The menu entry opens the window (the job path, not the menu, asks for a folder: `$TS` menu-actions.ts:35)
    assert_eq!(
        command_id(&MenuAction::Job {
            job: sx_contracts::jobs::JobKind::IndexFolder,
            main_window: false,
        }),
        "tools.indexer.open"
    );
    // 2. Another job of the Tools menu keeps running as a job
    assert_eq!(
        command_id(&MenuAction::Job {
            job: sx_contracts::jobs::JobKind::HashCheck,
            main_window: false,
        }),
        "jobs.run"
    );
}

/// Covers: [F-UI-02] the tray's Actions toolbar entry toggles the strip
#[test]
fn the_actions_toolbar_entry_toggles_the_strip() {
    // One run of the toolbar's own toggle command
    assert_eq!(
        command_id(&MenuAction::ToggleActionsToolbar),
        "actions_toolbar.toggle"
    );
    // It carries no parameters the command would read
    let intents = menu_intents(&MenuAction::ToggleActionsToolbar);
    assert!(matches!(&intents[..], [Intent::Run(r)] if r.params == json!({})));
}

/// Covers: [F-UI-02] every entry of the main and tray menus does something, so the next dead entry fails here
#[test]
fn no_entry_of_the_main_or_tray_menu_is_dead() {
    let ctx = context();
    let main = build_main_menu(&ctx);
    let tray = build_tray_menu(&ctx);
    let mut dead = Vec::new();
    // Visit every actionable entry of both menus
    for item in flatten_items(&main).into_iter().chain(flatten_items(&tray)) {
        // The app window handles these itself
        if WINDOW_OWNED.contains(&item.id.as_str()) {
            continue;
        }
        // An entry is alive when it produces at least one intent (a command, a window or a settings write)
        if menu_intents_with(&item.action, &json!({}), &[]).is_empty() {
            dead.push(item.id.clone());
        }
    }
    assert!(dead.is_empty(), "entries that do nothing: {dead:?}");
}

/// Covers: [F-UI-06][S-SHELL-04] owner review 2026-12-28 #8: the lists under Destinations have names, not translation keys, in every
/// language the app ships
#[test]
fn the_destination_lists_have_names_in_every_language() {
    let i18n_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
    let mut languages = 0;
    for file in std::fs::read_dir(i18n_dir).unwrap() {
        let path = file.unwrap().path();
        let language = path.file_stem().unwrap().to_string_lossy().into_owned();
        let mut i18n = sx_kernel::i18n::I18n::new();
        // Only this language's own file: a missing name must not hide behind the English one
        i18n.add_resource("en", "main-window", &std::fs::read_to_string(&path).unwrap())
            .unwrap();
        let lists = sx_menu_model::build_destination_lists(&[], &sx_menu_model::DestinationDefaults::default());
        assert_eq!(lists.len(), 5);
        // Every list the menu shows
        for list in lists {
            let shown = sx_feature_main_window::ui::popup::label_text(&i18n, &list.label, false, None);
            assert_ne!(shown, list.label, "{language}: the key is shown");
            // English has the original's words
            if language == "en" {
                let want = match list.category.as_str() {
                    "image" => "Image uploader",
                    "text" => "Text uploader",
                    "file" => "File uploader",
                    "shortener" => "URL shortener",
                    other => {
                        assert_eq!(other, "sharing");
                        "URL sharing service"
                    }
                };
                assert_eq!(shown, want);
            }
        }
        languages += 1;
    }
    assert_eq!(languages, 29);
}
