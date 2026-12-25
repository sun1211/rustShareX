//! Whether the desktop itself holds a key combination.
//!
//! Original: none (`RegisterHotKey` refuses a taken combination). GNOME and its relatives hold their keys through the X input
//! extension. The plain grab of a hotkey does not collide with that: it "succeeds", and the key never arrives.

use super::input::{key_code, key_symbol};
use super::x11::{X11, lost, refused};
use crate::error::PlatformResult;
use global_hotkey::hotkey::{HotKey, Modifiers};
use x11rb::protocol::xinput::{ConnectionExt as _, GrabMode22, GrabOwner, GrabType};
use x11rb::protocol::xproto::{GrabMode, ModMask};

/// The number of the X device that stands for every keyboard ("virtual core keyboard").
const CORE_KEYBOARD: u16 = 3;
/// The key press in the event mask of the extension (`XI_KeyPress` is event 2).
const KEY_PRESS_MASK: u32 = 1 << 2;

/// The key symbol of the hotkey's key, `None` for a key this layer does not name.
fn symbol(hotkey: &HotKey) -> Option<u32> {
    let code = hotkey.key.to_string();
    // The one key of the defaults the input backend does not press
    if code == "PrintScreen" {
        return Some(0xff61);
    }
    // `KeyA`, `Digit1` and `ArrowUp` are `A`, `1` and `Up` there
    let name = ["Key", "Digit", "Arrow"]
        .iter()
        .find_map(|prefix| code.strip_prefix(prefix))
        .unwrap_or(&code);
    key_symbol(name)
}

/// The modifiers as bits of the X modifier mask.
fn modifier_bits(hotkey: &HotKey) -> u32 {
    let pairs = [
        (Modifiers::SHIFT, ModMask::SHIFT),
        (Modifiers::CONTROL, ModMask::CONTROL),
        (Modifiers::ALT, ModMask::M1),
        (Modifiers::META, ModMask::M4),
    ];
    pairs
        .into_iter()
        .filter(|(held, _)| hotkey.mods.contains(*held))
        .map(|(_, bit)| u32::from(u16::from(bit)))
        .sum()
}

/// Asks for the combination the way a desktop does and gives it back at once; `true` when somebody has it already.
fn ask(hotkey: &HotKey) -> PlatformResult<bool> {
    // A key without a name here is left to the plain grab
    let Some(symbol) = symbol(hotkey) else {
        return Ok(false);
    };
    let x = X11::shared()?;
    let key = u32::from(key_code(&x, symbol)?);
    let modifiers = [modifier_bits(hotkey)];
    // The server wants to know that this connection speaks version 2
    let version = x.conn.xinput_xi_query_version(2, 2).map_err(lost)?;
    version.reply().map_err(refused)?;
    let grab = x
        .conn
        .xinput_xi_passive_grab_device(
            x11rb::CURRENT_TIME,
            x.root,
            x11rb::NONE,
            key,
            CORE_KEYBOARD,
            GrabType::KEYCODE,
            GrabMode22::ASYNC,
            GrabMode::ASYNC,
            GrabOwner::NO_OWNER,
            &[KEY_PRESS_MASK],
            &modifiers,
        )
        .map_err(lost)?
        .reply()
        .map_err(refused)?;
    // The answer lists the modifiers that could not be had
    if !grab.modifiers.is_empty() {
        return Ok(true);
    }
    x.conn
        .xinput_xi_passive_ungrab_device(x.root, key, CORE_KEYBOARD, GrabType::KEYCODE, &modifiers)
        .map_err(lost)?;
    x.sync()?;
    Ok(false)
}

/// Whether the desktop holds the combination. A server that cannot answer leaves the decision to the plain grab.
pub fn is_held(hotkey: &HotKey) -> bool {
    ask(hotkey).unwrap_or(false)
}
