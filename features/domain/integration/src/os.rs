//! The per-OS adapter sets: which files, registry keys, login items and shortcuts each integration is made of.
//!
//! Original: `IntegrationHelpers`, `StartupManager`, `FileTypeRegistration`. Ported from:
//! `$TS apps/desktop/src/main/os-integration.ts`.

use crate::adapters::{
    Adapter, FilesAdapter, LoginItem, LoginItemAdapter, RegistryAdapter, RegistryRunner, ShortcutAdapter,
    ShortcutWriter, combine,
};
use crate::linux_files::{autostart_desktop, import_handler_desktop, mime_xml};
use crate::model::{CHROME_EXTENSION_IDS, FIREFOX_EXTENSION_IDS, IntegrationId, Os};
use crate::registry::windows_keys;
use std::collections::BTreeMap;
use std::sync::Arc;
use sx_native_message::{NativeMessagingBrowser, native_host_manifest};
use sx_platform::fs::FileSystem;

/// Everything the OS owns, handed in so the choices are testable without it.
pub struct OsEnv {
    /// The system.
    pub os: Os,
    /// The app executable that shell entries and login items start.
    pub exe: String,
    /// The native messaging host executable next to it.
    pub host_exe: String,
    /// The user's home folder.
    pub home: String,
    /// Where the Windows manifests live (the registry points to them).
    pub data_folder: String,
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// `reg.exe`.
    pub registry: Arc<dyn RegistryRunner>,
    /// The OS login item.
    pub login: Arc<dyn LoginItem>,
    /// Windows: the SendTo folder.
    pub send_to_folder: Option<String>,
    /// Windows: the shortcut writer.
    pub shortcut: Option<Arc<dyn ShortcutWriter>>,
}

/// A path joined with the separator of `os`.
fn join(os: Os, parts: &[&str]) -> String {
    // Windows paths use a backslash, the others a slash.
    let sep = if os == Os::Windows { "\\" } else { "/" };
    parts.join(sep)
}

/// The manifest text of a browser: pretty JSON and a trailing newline.
fn manifest_text(browser: NativeMessagingBrowser, host_exe: &str) -> String {
    // The extension ids differ per browser family.
    let ids: &[&str] = match browser {
        NativeMessagingBrowser::Chrome => &CHROME_EXTENSION_IDS,
        NativeMessagingBrowser::Firefox => &FIREFOX_EXTENSION_IDS,
    };
    let value = native_host_manifest(browser, host_exe, ids);
    // Serializing a JSON value cannot fail; an empty text would only make the integration read as off.
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap_or_default())
}

/// A boxed adapter over files.
fn files(env: &OsEnv, items: Vec<(String, String)>) -> Box<dyn Adapter> {
    Box::new(FilesAdapter::new(Arc::clone(&env.fs), items))
}

/// A boxed adapter over registry keys.
fn registry(env: &OsEnv, keys: Vec<crate::registry::RegKey>) -> Box<dyn Adapter> {
    Box::new(RegistryAdapter::new(keys, Arc::clone(&env.registry)))
}

/// The adapters of one OS; an integration the OS lacks has none.
pub fn create_os_adapters(env: &OsEnv) -> BTreeMap<IntegrationId, Box<dyn Adapter>> {
    let mut map: BTreeMap<IntegrationId, Box<dyn Adapter>> = BTreeMap::new();
    let os = env.os;
    let chrome = manifest_text(NativeMessagingBrowser::Chrome, &env.host_exe);
    let firefox = manifest_text(NativeMessagingBrowser::Firefox, &env.host_exe);
    // One branch per OS.
    match os {
        Os::Windows => {
            let chrome_path = join(
                os,
                &[&env.data_folder, "NativeMessaging", "host-manifest-chrome.json"],
            );
            let firefox_path = join(
                os,
                &[&env.data_folder, "NativeMessaging", "host-manifest-firefox.json"],
            );
            let mut keys = windows_keys(&env.exe, &chrome_path, &firefox_path);
            map.insert(
                IntegrationId::Startup,
                Box::new(LoginItemAdapter(Arc::clone(&env.login))),
            );
            // The shell entries and file types are plain registry integrations.
            for (id, name) in [
                (IntegrationId::ShellUpload, "shellUpload"),
                (IntegrationId::ShellEdit, "shellEdit"),
                (IntegrationId::FileTypeSxcu, "fileTypeSxcu"),
                (IntegrationId::FileTypeSxie, "fileTypeSxie"),
            ] {
                map.insert(id, registry(env, keys.remove(name).unwrap_or_default()));
            }
            // A browser is a manifest file plus the registry key that points at it.
            map.insert(
                IntegrationId::Chrome,
                combine(vec![
                    files(env, vec![(chrome_path, chrome)]),
                    registry(env, keys.remove("chrome").unwrap_or_default()),
                ]),
            );
            map.insert(
                IntegrationId::Firefox,
                combine(vec![
                    files(env, vec![(firefox_path, firefox)]),
                    registry(env, keys.remove("firefox").unwrap_or_default()),
                ]),
            );
            // The SendTo shortcut exists only when the OS can write shortcuts.
            if let (Some(folder), Some(writer)) = (&env.send_to_folder, &env.shortcut) {
                map.insert(
                    IntegrationId::SendTo,
                    Box::new(ShortcutAdapter {
                        path: join(os, &[folder, "ShareX.lnk"]),
                        target: env.exe.clone(),
                        writer: Arc::clone(writer),
                        fs: Arc::clone(&env.fs),
                    }),
                );
            }
        }
        // macOS: the login item and the browser manifests under Application Support.
        Os::Macos => {
            let support = join(os, &[&env.home, "Library", "Application Support"]);
            map.insert(
                IntegrationId::Startup,
                Box::new(LoginItemAdapter(Arc::clone(&env.login))),
            );
            map.insert(
                IntegrationId::Chrome,
                files(
                    env,
                    vec![(
                        join(
                            os,
                            &[
                                &support,
                                "Google",
                                "Chrome",
                                "NativeMessagingHosts",
                                "com.getsharex.sharex.json",
                            ],
                        ),
                        chrome,
                    )],
                ),
            );
            map.insert(
                IntegrationId::Firefox,
                files(
                    env,
                    vec![(
                        join(os, &[&support, "Mozilla", "NativeMessagingHosts", "ShareX.json"]),
                        firefox,
                    )],
                ),
            );
        }
        Os::Linux => {
            let config = join(os, &[&env.home, ".config"]);
            let share = join(os, &[&env.home, ".local", "share"]);
            map.insert(
                IntegrationId::Startup,
                files(
                    env,
                    vec![(
                        join(os, &[&config, "autostart", "sharex.desktop"]),
                        autostart_desktop(&env.exe),
                    )],
                ),
            );
            // Each file type is a handler entry and a MIME definition.
            for (id, kind) in [
                (IntegrationId::FileTypeSxcu, "sxcu"),
                (IntegrationId::FileTypeSxie, "sxie"),
            ] {
                map.insert(
                    id,
                    files(
                        env,
                        vec![
                            (
                                join(os, &[&share, "applications", &format!("sharex-{kind}.desktop")]),
                                import_handler_desktop(&env.exe, kind),
                            ),
                            (
                                join(os, &[&share, "mime", "packages", &format!("sharex-{kind}.xml")]),
                                mime_xml(kind),
                            ),
                        ],
                    ),
                );
            }
            map.insert(
                IntegrationId::Chrome,
                files(
                    env,
                    vec![(
                        join(
                            os,
                            &[
                                &config,
                                "google-chrome",
                                "NativeMessagingHosts",
                                "com.getsharex.sharex.json",
                            ],
                        ),
                        chrome,
                    )],
                ),
            );
            map.insert(
                IntegrationId::Firefox,
                files(
                    env,
                    vec![(
                        join(
                            os,
                            &[&env.home, ".mozilla", "native-messaging-hosts", "ShareX.json"],
                        ),
                        firefox,
                    )],
                ),
            );
        }
    }
    map
}
