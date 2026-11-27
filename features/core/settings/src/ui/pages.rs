//! The pages of the application settings window, one control per key of `ApplicationConfig` the original shows.
//!
//! Original: `ApplicationSettingsWindow`. Ported from: `$TS packages/core/src/features/settings-ui/application-pages.ts`.
//! Labels are translation keys (`set-page-<id>`, `set-card-<id>`, `set-c-<id>`), never literals.

use super::model::{Card, Choice, Condition, Control, ControlKind, Lit, Page};
use sx_contracts::contrib::settings_page::SettingsPage;

/// Builds a control with no rules.
fn control(id: &'static str, path: Option<&'static str>, kind: ControlKind) -> Control {
    Control {
        id,
        kind,
        path,
        visible_when: None,
        enabled_when: None,
        feature: None,
        platforms: &[],
        restart: false,
        hint: false,
    }
}

fn check(id: &'static str, path: &'static str) -> Control {
    control(id, Some(path), ControlKind::Check { invert: false })
}

fn number(id: &'static str, path: &'static str, min: f64, max: f64) -> Control {
    control(id, Some(path), ControlKind::Number { min, max })
}

fn text(id: &'static str, path: &'static str) -> Control {
    control(id, Some(path), ControlKind::Text { secret: false })
}

fn job(id: &'static str, path: &'static str) -> Control {
    control(id, Some(path), ControlKind::Job)
}

fn action(id: &'static str, command: &'static str) -> Control {
    control(id, None, ControlKind::Action { command })
}

fn note(id: &'static str) -> Control {
    control(id, None, ControlKind::Note)
}

fn custom(id: &'static str, editor: &'static str, path: Option<&'static str>) -> Control {
    control(id, path, ControlKind::Custom { editor })
}

/// `UnaccentedName` → `Unaccented name`, for choices that come straight from an enum member.
fn words(member: &str) -> String {
    let mut out = String::new();
    let mut previous: Option<char> = None;
    // A lower-case letter or digit followed by a capital starts a new word
    for ch in member.chars() {
        // Break the word here
        if ch.is_uppercase() && previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit()) {
            out.push(' ');
        }
        // An underscore reads as a space
        out.push(if ch == '_' { ' ' } else { ch });
        previous = Some(ch);
    }
    out
}

/// A combo over the members of a settings enum.
fn select(id: &'static str, path: &'static str, enum_name: &str) -> Control {
    let members = sx_config::generated::ENUMS
        .iter()
        .find(|e| e.name == enum_name)
        .map(|e| e.members)
        .unwrap_or_default();
    let options = members
        .iter()
        .map(|m| Choice {
            value: (*m).to_owned(),
            label: words(m),
        })
        .collect();
    control(
        id,
        Some(path),
        ControlKind::Select {
            options,
            numeric: false,
        },
    )
}

/// A combo over fixed members.
fn select_of(id: &'static str, path: &'static str, members: &[&str]) -> Control {
    let options = members
        .iter()
        .map(|m| Choice {
            value: (*m).to_owned(),
            label: words(m),
        })
        .collect();
    control(
        id,
        Some(path),
        ControlKind::Select {
            options,
            numeric: false,
        },
    )
}

impl Control {
    fn visible(mut self, rule: Condition) -> Self {
        self.visible_when = Some(rule);
        self
    }

    fn enabled(mut self, rule: Condition) -> Self {
        self.enabled_when = Some(rule);
        self
    }

    fn needs(mut self, feature: &'static str) -> Self {
        self.feature = Some(feature);
        self
    }

    fn restarts(mut self) -> Self {
        self.restart = true;
        self
    }

    fn hinted(mut self) -> Self {
        self.hint = true;
        self
    }
}

fn card(id: &'static str, controls: Vec<Control>) -> Card {
    Card { id, controls }
}

fn page(id: &'static str, cards: Vec<Card>) -> Page {
    Page { id, cards }
}

/// The stored value is the power of two: 1 KiB … 1024 KiB.
fn buffer_sizes() -> Control {
    let options = (0..=10)
        .map(|power| Choice {
            value: power.to_string(),
            label: format!("{} KiB", 1u32 << power),
        })
        .collect();
    control(
        "bufferSizePower",
        Some("bufferSizePower"),
        ControlKind::Select {
            options,
            numeric: true,
        },
    )
}

/// The tray icon is shown.
fn tray() -> Condition {
    Condition::Key("showTray")
}

/// The proxy is configured by hand.
fn manual_proxy() -> Condition {
    Condition::Is("proxySettings.proxyMethod", Lit::Str("Manual"))
}

/// A proxy is configured at all.
fn some_proxy() -> Condition {
    Condition::Not(Box::new(Condition::Is(
        "proxySettings.proxyMethod",
        Lit::Str("None"),
    )))
}

/// The thirteen pages of S-SET-01, in order.
pub fn application_pages() -> Vec<Page> {
    let mut hidden_print = check("dontShowWindowsPrintDialog", "printSettings.showPrintDialog");
    hidden_print.kind = ControlKind::Check { invert: true };
    hidden_print.platforms = &["windows"];
    vec![
        page(
            "general",
            vec![
                card(
                    "application",
                    vec![
                        select("language", "language", "SupportedLanguage").restarts(),
                        check("showTray", "showTray").needs("tray"),
                        check("silentRun", "silentRun").needs("tray").enabled(tray()),
                        check("trayIconProgressEnabled", "trayIconProgressEnabled").needs("tray"),
                        check("taskbarProgressEnabled", "taskbarProgressEnabled").needs("taskbar.progress"),
                        check("useWhiteShareXIcon", "useWhiteShareXIcon").needs("tray"),
                        check("rememberMainFormPosition", "rememberMainFormPosition"),
                        check("rememberMainFormSize", "rememberMainFormSize"),
                    ],
                ),
                card(
                    "tray-actions",
                    vec![
                        job("trayLeftDoubleClickAction", "trayLeftDoubleClickAction"),
                        job("trayLeftClickAction", "trayLeftClickAction"),
                        job("trayMiddleClickAction", "trayMiddleClickAction"),
                        action("editQuickTaskMenu", "edit-quick-task-menu"),
                    ],
                ),
                card(
                    "updates",
                    vec![
                        check("autoCheckUpdate", "autoCheckUpdate"),
                        select("updateChannel", "updateChannel", "UpdateChannel"),
                        action("installDevBuild", "install-dev-build"),
                    ],
                ),
            ],
        ),
        page(
            "theme",
            vec![
                card(
                    "theme",
                    vec![
                        check("useSystemTheme", "themeOptions.useSystemTheme"),
                        select_of("theme", "themeOptions.theme", &["Dark", "Light"]).visible(Condition::Not(
                            Box::new(Condition::Key("themeOptions.useSystemTheme")),
                        )),
                    ],
                ),
                card(
                    "accent",
                    vec![
                        check("useSystemAccentColor", "themeOptions.useSystemAccentColor"),
                        control(
                            "accentColorHex",
                            Some("themeOptions.accentColorHex"),
                            ControlKind::Color,
                        )
                        .visible(Condition::Not(Box::new(Condition::Key(
                            "themeOptions.useSystemAccentColor",
                        )))),
                    ],
                ),
            ],
        ),
        page(
            "integration",
            vec![card(
                "integrations",
                vec![custom("integrations", "integrations", None)],
            )],
        ),
        page(
            "paths",
            vec![
                card(
                    "personal",
                    vec![custom("personalFolder", "personal-folder", None).hinted()],
                ),
                card(
                    "screenshots",
                    vec![
                        check("useCustomScreenshotsPath", "useCustomScreenshotsPath"),
                        control(
                            "customScreenshotsPath",
                            Some("customScreenshotsPath"),
                            ControlKind::Folder,
                        )
                        .enabled(Condition::Key("useCustomScreenshotsPath")),
                        text("saveImageSubFolderPattern", "saveImageSubFolderPattern"),
                        text(
                            "saveImageSubFolderPatternWindow",
                            "saveImageSubFolderPatternWindow",
                        ),
                        custom("screenshotsFolder", "screenshots-folder", None),
                    ],
                ),
            ],
        ),
        page(
            "settings",
            vec![
                card(
                    "export-import",
                    vec![
                        note("backupWarning"),
                        action("export", "export-backup"),
                        action("import", "import-backup"),
                        action("importExisting", "import-existing"),
                        action("reset", "reset-settings"),
                    ],
                ),
                card(
                    "cleanup",
                    vec![
                        check("autoCleanupBackupFiles", "autoCleanupBackupFiles"),
                        check("autoCleanupLogFiles", "autoCleanupLogFiles"),
                        number("cleanupKeepFileCount", "cleanupKeepFileCount", 1.0, 10000.0),
                    ],
                ),
            ],
        ),
        page(
            "main-window",
            vec![card(
                "thumbnails",
                vec![
                    check("showThumbnailTitle", "showThumbnailTitle"),
                    select(
                        "thumbnailTitleLocation",
                        "thumbnailTitleLocation",
                        "ThumbnailTitleLocation",
                    ),
                    control("thumbnailSize", Some("thumbnailSize"), ControlKind::Size),
                    select(
                        "thumbnailClickAction",
                        "thumbnailClickAction",
                        "ThumbnailViewClickAction",
                    ),
                ],
            )],
        ),
        page(
            "clipboard-formats",
            vec![card(
                "formats",
                vec![
                    note("clipboardHint"),
                    custom(
                        "clipboardContentFormats",
                        "clipboard-formats",
                        Some("clipboardContentFormats"),
                    ),
                ],
            )],
        ),
        page(
            "upload",
            vec![card(
                "upload",
                vec![
                    number("uploadLimit", "uploadLimit", 0.0, 25.0).hinted(),
                    buffer_sizes(),
                    number("maxUploadFailRetry", "maxUploadFailRetry", 0.0, 5.0),
                ],
            )],
        ),
        page(
            "history",
            vec![
                card(
                    "history",
                    vec![
                        check("historySaveTasks", "historySaveTasks"),
                        check("historyCheckURL", "historyCheckURL")
                            .enabled(Condition::Key("historySaveTasks")),
                    ],
                ),
                card(
                    "recent",
                    vec![
                        check("recentTasksSave", "recentTasksSave"),
                        number("recentTasksMaxCount", "recentTasksMaxCount", 1.0, 10000.0)
                            .enabled(Condition::Key("recentTasksSave")),
                        check("recentTasksShowInMainWindow", "recentTasksShowInMainWindow"),
                        check("recentTasksShowInTrayMenu", "recentTasksShowInTrayMenu").needs("tray"),
                        check(
                            "recentTasksTrayMenuMostRecentFirst",
                            "recentTasksTrayMenuMostRecentFirst",
                        )
                        .needs("tray"),
                    ],
                ),
            ],
        ),
        page(
            "print",
            vec![card(
                "print",
                vec![
                    check("dontShowPrintSettingsDialog", "dontShowPrintSettingsDialog"),
                    action("printSettings", "print-settings"),
                    hidden_print,
                    text("defaultPrinterOverride", "printSettings.defaultPrinterOverride")
                        .visible(Condition::Is("printSettings.showPrintDialog", Lit::Bool(false))),
                ],
            )],
        ),
        page(
            "proxy",
            vec![card(
                "proxy",
                vec![
                    select("proxyMethod", "proxySettings.proxyMethod", "ProxyMethod"),
                    text("proxyUsername", "proxySettings.username").enabled(some_proxy()),
                    {
                        let mut secret =
                            text("proxyPassword", "proxySettings.password").enabled(some_proxy());
                        secret.kind = ControlKind::Text { secret: true };
                        secret
                    },
                    text("proxyHost", "proxySettings.host").enabled(manual_proxy()),
                    number("proxyPort", "proxySettings.port", 0.0, 65535.0).enabled(manual_proxy()),
                ],
            )],
        ),
        page(
            "advanced",
            vec![
                card(
                    "advanced-app",
                    vec![
                        check("binaryUnits", "binaryUnits"),
                        check("showMostRecentTaskFirst", "showMostRecentTaskFirst"),
                        check("workflowsOnlyShowEdited", "workflowsOnlyShowEdited"),
                        check("trayAutoExpandCaptureMenu", "trayAutoExpandCaptureMenu"),
                        text("browserPath", "browserPath"),
                        check("saveSettingsAfterTaskCompleted", "saveSettingsAfterTaskCompleted"),
                        check("devMode", "devMode"),
                    ],
                ),
                card(
                    "advanced-hotkeys",
                    vec![
                        check("disableHotkeys", "disableHotkeys").needs("hotkeys.global"),
                        check("disableHotkeysOnFullscreen", "disableHotkeysOnFullscreen")
                            .needs("hotkeys.global"),
                        number("hotkeyRepeatLimit", "hotkeyRepeatLimit", 200.0, 100_000.0)
                            .needs("hotkeys.global"),
                    ],
                ),
                card(
                    "advanced-clipboard",
                    vec![
                        check("showClipboardContentViewer", "showClipboardContentViewer"),
                        check(
                            "defaultClipboardCopyImageFillBackground",
                            "defaultClipboardCopyImageFillBackground",
                        ),
                        check(
                            "useAlternativeClipboardCopyImage",
                            "useAlternativeClipboardCopyImage",
                        ),
                        check(
                            "useAlternativeClipboardGetImage",
                            "useAlternativeClipboardGetImage",
                        ),
                    ],
                ),
                card(
                    "advanced-image",
                    vec![
                        check(
                            "rotateImageByExifOrientationData",
                            "rotateImageByExifOrientationData",
                        ),
                        check("pngStripColorSpaceInformation", "pngStripColorSpaceInformation"),
                    ],
                ),
                card(
                    "advanced-upload",
                    vec![
                        check("disableUpload", "disableUpload"),
                        check("urlEncodeIgnoreEmoji", "urlEncodeIgnoreEmoji"),
                        check("showMultiUploadWarning", "showMultiUploadWarning"),
                        number(
                            "showLargeFileSizeWarning",
                            "showLargeFileSizeWarning",
                            0.0,
                            1_000_000.0,
                        ),
                    ],
                ),
                card(
                    "advanced-paths",
                    vec![
                        check(
                            "useMachineSpecificUploadersConfig",
                            "useMachineSpecificUploadersConfig",
                        )
                        .restarts(),
                        text("customUploadersConfigPath", "customUploadersConfigPath").restarts(),
                        text("customHotkeysConfigPath", "customHotkeysConfigPath").restarts(),
                        text("customScreenshotsPath2", "customScreenshotsPath2"),
                    ],
                ),
                card(
                    "advanced-drop",
                    vec![
                        number("dropSize", "dropSize", 1.0, 10000.0),
                        number("dropOffset", "dropOffset", 0.0, 10000.0),
                        select("dropAlignment", "dropAlignment", "ImageContentAlignment"),
                        number("dropOpacity", "dropOpacity", 0.0, 255.0),
                        number("dropHoverOpacity", "dropHoverOpacity", 0.0, 255.0),
                    ],
                ),
            ],
        ),
        page(
            "checklist",
            vec![card("checklist", vec![custom("checklist", "checklist", None)])],
        ),
    ]
}

/// The pages the settings feature contributes (`SettingsPage` contributions), in window order.
pub fn settings_pages() -> Vec<SettingsPage> {
    let ids = [
        ("general", "set-page-general"),
        ("theme", "set-page-theme"),
        ("integration", "set-page-integration"),
        ("paths", "set-page-paths"),
        ("settings", "set-page-settings"),
        ("main-window", "set-page-main-window"),
        ("clipboard-formats", "set-page-clipboard-formats"),
        ("upload", "set-page-upload"),
        ("history", "set-page-history"),
        ("print", "set-page-print"),
        ("proxy", "set-page-proxy"),
        ("advanced", "set-page-advanced"),
        ("checklist", "set-page-checklist"),
    ];
    // The order is the position in the list, in steps of ten so another feature's page can slot in between
    ids.iter()
        .enumerate()
        .map(|(i, (id, label_key))| SettingsPage {
            id,
            label_key,
            order: (i as u32 + 1) * 10,
        })
        .collect()
}
