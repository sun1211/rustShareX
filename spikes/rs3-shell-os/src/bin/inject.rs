//! RS3 helper: posts synthetic keyboard and mouse events through CoreGraphics (needs the Accessibility permission).
//! Usage: rs3_inject key <keycode> [ctrl] [alt] [shift] [cmd] | click <x> <y> [left|right] | move <x> <y>

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[cfg(target_os = "macos")]
fn main() {
    // SAFETY: plain C call without arguments.
    eprintln!("accessibility trusted: {}", unsafe { AXIsProcessTrusted() });
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use core_graphics::geometry::CGPoint;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let src = || CGEventSource::new(CGEventSourceStateID::CombinedSessionState).expect("event source");
    match args.first().map(String::as_str) {
        Some("key") => {
            let code: u16 = args[1].parse().expect("keycode");
            // Translate the modifier words into CoreGraphics flags.
            let mut flags = CGEventFlags::empty();
            for m in &args[2..] {
                flags |= match m.as_str() {
                    "ctrl" => CGEventFlags::CGEventFlagControl,
                    "alt" => CGEventFlags::CGEventFlagAlternate,
                    "shift" => CGEventFlags::CGEventFlagShift,
                    "cmd" => CGEventFlags::CGEventFlagCommand,
                    // Function keys carry the "fn" flag on a real keyboard; Carbon hotkeys need it to match.
                    "fn" => CGEventFlags::CGEventFlagSecondaryFn,
                    other => panic!("unknown modifier {other}"),
                };
            }
            for down in [true, false] {
                let ev = CGEvent::new_keyboard_event(src(), code, down).expect("key event");
                // Posting without explicit flags keeps the natural flags of the event for plain keys.
                if !flags.is_empty() {
                    ev.set_flags(flags);
                }
                let tap = match std::env::var("INJECT_TAP").as_deref() {
                    Ok("hid") => CGEventTapLocation::HID,
                    Ok("annotated") => CGEventTapLocation::AnnotatedSession,
                    _ => CGEventTapLocation::Session,
                };
                ev.post(tap);
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        }
        Some("click") => {
            let p = CGPoint::new(args[1].parse().expect("x"), args[2].parse().expect("y"));
            let right = args.get(3).map(String::as_str) == Some("right");
            let (down, up, button) = if right {
                (CGEventType::RightMouseDown, CGEventType::RightMouseUp, CGMouseButton::Right)
            } else {
                (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp, CGMouseButton::Left)
            };
            // Move first so the target sees the pointer over it, then press and release.
            CGEvent::new_mouse_event(src(), CGEventType::MouseMoved, p, CGMouseButton::Left).expect("move").post(CGEventTapLocation::HID);
            std::thread::sleep(std::time::Duration::from_millis(100));
            for t in [down, up] {
                CGEvent::new_mouse_event(src(), t, p, button).expect("click").post(CGEventTapLocation::HID);
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        }
        Some("move") => {
            let p = CGPoint::new(args[1].parse().expect("x"), args[2].parse().expect("y"));
            CGEvent::new_mouse_event(src(), CGEventType::MouseMoved, p, CGMouseButton::Left).expect("move").post(CGEventTapLocation::HID);
        }
        _ => eprintln!("usage: rs3_inject key <code> [mods] | click <x> <y> [left|right] | move <x> <y>"),
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("rs3_inject is macOS only");
}
