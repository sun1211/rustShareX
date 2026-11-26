//! Pure rules of the notification feature.
//! Ported from: `$TS packages/core/test/services/history-notification-clipboard.test.ts` (NotificationService) and
//! `hotkey-workflow-services.test.ts` (hotkey notices).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::flags::ToastClickAction;
use sx_feature_notifications::rules::{
    NotificationSound, SoundPlan, ToastContext, action_command, available_buttons, can_execute,
    failed_hotkeys_message, hotkeys_toggled_text, sound_plan,
};
use sx_feature_notifications::settings::NotificationSettings;

/// A file context.
fn file(path: &str, image: bool) -> ToastContext {
    ToastContext {
        file_path: Some(path.to_owned()),
        is_image_file: image,
        ..ToastContext::default()
    }
}

/// Covers: [FS-16-03][FS-16-01]
#[test]
fn availability_rules_hide_unavailable_buttons() {
    let buttons = NotificationSettings::default().toast_window_buttons;
    let actions = |c: &ToastContext| {
        available_buttons(&buttons, c)
            .iter()
            .map(|b| b.action)
            .collect::<Vec<_>>()
    };
    // A text-only tip has no file: no button survives.
    assert_eq!(actions(&ToastContext::default()), []);
    // A non-image file keeps only Upload.
    assert_eq!(actions(&file("/a.txt", false)), [ToastClickAction::Upload]);
    // An image file keeps all four.
    assert_eq!(
        actions(&file("/a.png", true)),
        [
            ToastClickAction::CopyImageToClipboard,
            ToastClickAction::AnnotateImage,
            ToastClickAction::PinToScreen,
            ToastClickAction::Upload
        ]
    );
}

/// Covers: [FS-16-01][FS-16-03]
#[test]
fn url_actions_fall_back_to_the_file_and_empty_strings_count_as_absent() {
    let url = ToastContext {
        url: Some("https://u".into()),
        ..ToastContext::default()
    };
    assert!(can_execute(ToastClickAction::CopyUrl, &url));
    assert!(can_execute(ToastClickAction::CopyUrl, &file("/a", false)));
    assert!(!can_execute(ToastClickAction::CopyUrl, &ToastContext::default()));
    // An empty URL and an empty path are absent.
    let empty = ToastContext {
        url: Some(String::new()),
        file_path: Some(String::new()),
        is_image_file: true,
        ..ToastContext::default()
    };
    assert!(!can_execute(ToastClickAction::OpenUrl, &empty));
    assert!(!can_execute(ToastClickAction::AnnotateImage, &empty));
    // Annotate on a non-image file does nothing; closing always works.
    assert!(!can_execute(
        ToastClickAction::AnnotateImage,
        &file("/a.txt", false)
    ));
    assert!(can_execute(
        ToastClickAction::CloseNotification,
        &ToastContext::default()
    ));
}

/// Covers: [FS-16-01]
#[test]
fn every_action_but_close_maps_to_exactly_one_command() {
    let all = [
        ToastClickAction::CloseNotification,
        ToastClickAction::AnnotateImage,
        ToastClickAction::CopyImageToClipboard,
        ToastClickAction::CopyFile,
        ToastClickAction::CopyFilePath,
        ToastClickAction::CopyUrl,
        ToastClickAction::OpenFile,
        ToastClickAction::OpenFolder,
        ToastClickAction::OpenUrl,
        ToastClickAction::Upload,
        ToastClickAction::PinToScreen,
        ToastClickAction::DeleteFile,
    ];
    let commands: Vec<_> = all.iter().filter_map(|a| action_command(*a)).collect();
    // Close is the feature's own; the other eleven are distinct commands.
    assert_eq!(commands.len(), 11);
    let mut unique = commands.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 11);
    assert_eq!(action_command(ToastClickAction::CloseNotification), None);
}

/// Covers: [FS-07-08]
#[test]
fn sound_table_follows_the_settings() {
    let g = |f: &dyn Fn(&mut NotificationSettings)| {
        let mut s = NotificationSettings::default();
        f(&mut s);
        s
    };
    // (sound, settings, expected enabled, expected custom)
    let off = g(&|s| s.play_sound_after_capture = false);
    assert!(!sound_plan(NotificationSound::Capture, &off).enabled);
    assert_eq!(
        sound_plan(NotificationSound::Capture, &NotificationSettings::default()),
        SoundPlan {
            enabled: true,
            custom: None,
            builtin: "capture"
        }
    );
    // The error sound is gated by PlaySoundAfterUpload, not by its own switch.
    let no_upload = g(&|s| s.play_sound_after_upload = false);
    assert!(!sound_plan(NotificationSound::Error, &no_upload).enabled);
    assert!(!sound_plan(NotificationSound::TaskCompleted, &no_upload).enabled);
    // Custom files replace the built-in sound, each on its own switch.
    let custom = g(&|s| {
        s.use_custom_capture_sound = true;
        s.custom_capture_sound_path = "/s/c.wav".into();
        s.use_custom_task_completed_sound = true;
        s.custom_task_completed_sound_path = "/s/t.wav".into();
        s.use_custom_action_completed_sound = true;
        s.custom_action_completed_sound_path = "/s/a.wav".into();
        s.use_custom_error_sound = true;
        s.custom_error_sound_path = "/s/e.wav".into();
    });
    let paths: Vec<_> = [
        NotificationSound::Capture,
        NotificationSound::TaskCompleted,
        NotificationSound::ActionCompleted,
        NotificationSound::Error,
    ]
    .map(|s| sound_plan(s, &custom).custom)
    .into_iter()
    .collect();
    assert_eq!(
        paths,
        [
            Some("/s/c.wav".to_owned()),
            Some("/s/t.wav".to_owned()),
            Some("/s/a.wav".to_owned()),
            Some("/s/e.wav".to_owned())
        ]
    );
    // A switch on with an empty path falls back to the built-in sound.
    let empty = g(&|s| s.use_custom_error_sound = true);
    let plan = sound_plan(NotificationSound::Error, &empty);
    assert_eq!((plan.custom, plan.builtin), (None, "error"));
}

/// Covers: [FS-03-07]
#[test]
fn toggle_text_has_one_line_per_state() {
    assert_eq!(hotkeys_toggled_text(true), "Hotkeys disabled.");
    assert_eq!(hotkeys_toggled_text(false), "Hotkeys enabled.");
}

/// Covers: [FS-03-04]
#[test]
fn failed_warning_lists_only_failed_hotkeys_singular_or_plural() {
    let one = failed_hotkeys_message(&["[Ctrl + PrtSc] Region capture".to_owned()], false, false);
    assert_eq!(one.title, "ShareX - Hotkey registration failed");
    assert!(
        one.text
            .starts_with("Unable to register hotkey:\n\n[Ctrl + PrtSc] Region capture\n\n")
    );
    assert!(!one.text.contains("Snipping Tool"));
    // Two failures are plural and the Snipping Tool cause is appended on request.
    let two = failed_hotkeys_message(&["[A] One".to_owned(), "[B] Two".to_owned()], true, false);
    assert!(
        two.text
            .contains("Unable to register hotkeys:\n\n[A] One\n[B] Two")
    );
    assert!(two.text.contains("Snipping Tool"));
}

/// Covers: [FS-03-04]
#[test]
fn macos_warning_names_system_shortcuts_and_accessibility() {
    let mac = failed_hotkeys_message(&["[Ctrl + Option + 1] Region capture".to_owned()], false, true);
    assert!(mac.text.contains("Keyboard Shortcuts"));
    assert!(mac.text.contains("Privacy & Security > Accessibility"));
    assert!(!mac.text.contains("Snipping Tool"));
    // Without the flag the text has no macOS part.
    let plain = failed_hotkeys_message(&["[A] One".to_owned()], false, false);
    assert!(!plain.text.contains("Accessibility"));
}
