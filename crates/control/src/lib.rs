//! The control channel of the e2e build (plan R5-07a, App. D §2): a loopback TCP server that drives the running app.
//!
//! Original: none. Ported from: `spikes/rs5-control` and `$TS` `apps/desktop/e2e/support/session.ts`. The channel is
//! compiled into the app only with its cargo feature `e2e` (invariant I14), and it listens only when both
//! `SHAREX_CONTROL_PORT` and `SHAREX_CONTROL_TOKEN` are set. The protocol is in `docs/control-protocol.md`.

pub mod bridge;
pub mod config;
pub mod counters;
pub mod engine;
pub mod router;
pub mod ui_state;
pub mod wire;

pub use bridge::UiBridge;
pub use config::ControlConfig;
pub use engine::{EngineHost, EngineQueue};
pub use router::{Extension, Router};
pub use wire::{Handler, Limits, Server};

use std::sync::Arc;

/// Starts the server for `config` with the standard limits.
pub fn start(config: &ControlConfig, router: Router) -> std::io::Result<Server> {
    Server::start(
        config.port,
        config.token.clone(),
        Limits::default(),
        Arc::new(router),
    )
}

/// Encodes RGBA pixels as a PNG.
pub fn png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    // 8-bit RGBA, no interlacing
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Standard base64 with padding.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    // Three bytes become four characters
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(char::from(ALPHABET[(n >> 18) as usize & 63]));
        out.push(char::from(ALPHABET[(n >> 12) as usize & 63]));
        // Missing input bytes become padding
        out.push(if chunk.len() > 1 {
            char::from(ALPHABET[(n >> 6) as usize & 63])
        } else {
            '='
        });
        // Missing input bytes become padding
        out.push(if chunk.len() > 2 {
            char::from(ALPHABET[n as usize & 63])
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_rfc_4648_vectors() {
        // The RFC's own examples, covering all three padding cases
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn png_has_the_signature() {
        // A 1×1 pixel image encodes to a PNG
        let bytes = png_rgba(1, 1, &[1, 2, 3, 255]).unwrap_or_default();
        assert_eq!(&bytes[..4], &[0x89, b'P', b'N', b'G']);
    }
}
