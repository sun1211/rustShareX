//! Linux desktop integration files: the autostart entry, the import handlers and the MIME definitions.
//!
//! Original: none (rebuild X13). Ported from: `$TS packages/core/src/features/integration/linux-files.ts`. Written
//! under the user's home so no root is needed.

use crate::model::STARTUP_ARGUMENTS;

/// The `Exec=` form of a path: quoted and escaped only when it has whitespace, quotes or backslashes.
fn quote_exec(exe: &str) -> String {
    // A plain path stays as it is.
    if !exe.chars().any(|c| c.is_whitespace() || c == '"' || c == '\\') {
        return exe.to_owned();
    }
    let mut out = String::from("\"");
    // Escape character by character.
    for c in exe.chars() {
        // These four are special inside a quoted Exec value.
        if matches!(c, '"' | '\\' | '`' | '$') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// `~/.config/autostart/sharex.desktop`: starts hidden to the tray.
pub fn autostart_desktop(exe: &str) -> String {
    [
        "[Desktop Entry]",
        "Type=Application",
        "Name=ShareX",
        "Comment=ShareX",
        &format!("Exec={} {}", quote_exec(exe), STARTUP_ARGUMENTS.join(" ")),
        "Terminal=false",
        "X-GNOME-Autostart-enabled=true",
        "",
    ]
    .join("\n")
}

/// The human name of a file type.
fn type_label(kind: &str) -> &'static str {
    // `sxcu` is a custom uploader, everything else an image effect.
    if kind == "sxcu" {
        "custom uploader"
    } else {
        "image effect"
    }
}

/// The handler entry for `.sxcu` / `.sxie` files (opened with the matching command-line flag).
pub fn import_handler_desktop(exe: &str, kind: &str) -> String {
    // The flag that makes the app import this kind of file.
    let flag = if kind == "sxcu" {
        "-CustomUploader"
    } else {
        "-ImageEffect"
    };
    [
        "[Desktop Entry]".to_owned(),
        "Type=Application".to_owned(),
        format!("Name=ShareX {} import", type_label(kind)),
        format!("Exec={} {flag} %f", quote_exec(exe)),
        format!("MimeType=application/x-{kind};"),
        "NoDisplay=true".to_owned(),
        "Terminal=false".to_owned(),
        String::new(),
    ]
    .join("\n")
}

/// The shared-mime-info definition of a ShareX file type.
pub fn mime_xml(kind: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n  <mime-type type=\"application/x-{kind}\">\n    <comment>ShareX {}</comment>\n    <glob pattern=\"*.{kind}\"/>\n  </mime-type>\n</mime-info>\n",
        type_label(kind)
    )
}
