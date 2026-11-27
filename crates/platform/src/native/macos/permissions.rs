//! `PermissionInspector` on macOS: Screen Recording, Accessibility, Input Monitoring (TCC), camera and microphone.
//!
//! Original: none (Windows has no such prompts). Ported from `$TS adapters/permission-inspector.ts` and
//! `sharex-helper.swift` (`accessibility`), plus the TCC reset hint of issue 004 (`tccutil reset <service>`).

use super::MacPlatform;
use crate::error::{PlatformError, PlatformResult};
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use objc2::msg_send;
use objc2::runtime::AnyClass;
use objc2_core_graphics::{CGPreflightListenEventAccess, CGRequestListenEventAccess};
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C-unwind" {
    /// True when this process may capture other apps' windows and the screen; never prompts.
    fn CGPreflightScreenCaptureAccess() -> bool;
    /// Prompts once (system dialog) when undecided; returns whether access is granted right now.
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C-unwind" {
    /// True when the process is a trusted accessibility client; never prompts.
    fn AXIsProcessTrusted() -> bool;
    /// Like `AXIsProcessTrusted`, but a dictionary with `AXTrustedCheckOptionPrompt = true` shows the system prompt.
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
}

// AVFoundation is only reached through the runtime; linking it makes `AVCaptureDevice` resolvable.
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

/// Bit per kind that this run already asked for, so a refusal after a request reads `Denied` and not `NotDetermined`.
static REQUESTED: AtomicU8 = AtomicU8::new(0);

/// The bit of a kind in [`REQUESTED`].
fn bit(kind: PermissionKind) -> u8 {
    match kind {
        PermissionKind::ScreenRecording => 1,
        PermissionKind::Accessibility => 2,
        PermissionKind::InputMonitoring => 4,
        PermissionKind::Microphone => 8,
        PermissionKind::Camera => 16,
    }
}

/// Once Screen Recording was seen granted it stays granted for this process (revoking it makes macOS end the app).
static SCREEN_GRANTED: AtomicBool = AtomicBool::new(false);
/// Serialises the TCC preflight: concurrent calls were seen answering "no" to a granted process.
static PREFLIGHT: Mutex<()> = Mutex::new(());

/// True when Screen Recording is granted to this process.
pub(super) fn screen_recording_granted() -> bool {
    // A past "yes" is final
    if SCREEN_GRANTED.load(Ordering::Acquire) {
        return true;
    }
    // A poisoned lock only means another thread panicked while asking; the query itself is still valid
    let _guard = PREFLIGHT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The query was seen answering "no" once for a granted process, so a "no" is confirmed twice more
    let mut granted = false;
    // Up to three asks, 40 ms apart
    for attempt in 0..3 {
        // Pause before every repeat
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        // SAFETY: a parameterless query of the TCC database with no side effects.
        granted = unsafe { CGPreflightScreenCaptureAccess() };
        // A "yes" ends the asking
        if granted {
            break;
        }
    }
    // Remember the "yes"; a "no" is asked again next time (the user may grant it meanwhile)
    if granted {
        SCREEN_GRANTED.store(true, Ordering::Release);
    }
    granted
}

/// True when Accessibility (event posting, window details) is granted to this process.
pub(super) fn accessibility_granted() -> bool {
    // SAFETY: a parameterless query with no side effects.
    unsafe { AXIsProcessTrusted() }
}

/// AVFoundation's authorization status of a media type (`soun` / `vide`).
fn av_status(media_type: &str) -> PlatformResult<PermissionStatus> {
    // The class is looked up at run time
    let Some(class) = AnyClass::get(c"AVCaptureDevice") else {
        // AVFoundation is part of every supported macOS; a missing class means a broken install
        return Err(PlatformError::Unsupported("permission.av-foundation"));
    };
    let media = NSString::from_str(media_type);
    // SAFETY: `authorizationStatusForMediaType:` is a class method taking an NSString and returning an NSInteger.
    let raw: isize = unsafe { msg_send![class, authorizationStatusForMediaType: &*media] };
    // 0 not determined, 1 restricted (by policy: nothing the user can change), 2 denied, 3 authorized
    Ok(match raw {
        0 => PermissionStatus::NotDetermined,
        3 => PermissionStatus::Granted,
        _ => PermissionStatus::Denied,
    })
}

impl PermissionInspector for MacPlatform {
    fn status(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        // The three TCC services that can only be probed as yes/no
        let granted = match kind {
            PermissionKind::ScreenRecording => screen_recording_granted(),
            PermissionKind::Accessibility => accessibility_granted(),
            PermissionKind::InputMonitoring => CGPreflightListenEventAccess(),
            // Camera and microphone have a real tri-state from AVFoundation
            PermissionKind::Microphone => return av_status("soun"),
            PermissionKind::Camera => return av_status("vide"),
        };
        // A yes is a yes; a no is "not asked yet" until this run asked, then it is a refusal
        Ok(if granted {
            PermissionStatus::Granted
        } else if REQUESTED.load(Ordering::Acquire) & bit(kind) != 0 {
            PermissionStatus::Denied
        } else {
            PermissionStatus::NotDetermined
        })
    }

    fn request(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        // A granted permission is never prompted for again
        if self.status(kind)? == PermissionStatus::Granted {
            return Ok(PermissionStatus::Granted);
        }
        // Each kind has its own prompt
        match kind {
            PermissionKind::ScreenRecording => {
                // SAFETY: parameterless; shows the system prompt, which is the documented purpose.
                unsafe { CGRequestScreenCaptureAccess() };
            }
            PermissionKind::Accessibility => {
                // The prompt key is a literal: kAXTrustedCheckOptionPrompt's value is its own name
                let key = NSString::from_str("AXTrustedCheckOptionPrompt");
                let yes = NSNumber::new_bool(true);
                let options = NSDictionary::from_slices(&[&*key], &[&*yes]);
                // SAFETY: `options` is a live NSDictionary (toll-free bridged to the CFDictionary the call takes).
                unsafe {
                    AXIsProcessTrustedWithOptions(
                        std::ptr::from_ref::<NSDictionary<NSString, NSNumber>>(&options).cast(),
                    )
                };
            }
            PermissionKind::InputMonitoring => {
                CGRequestListenEventAccess();
            }
            // A bare binary without an Info.plist usage string is killed by TCC when it asks for the camera or the
            // microphone, so the prompt belongs to the bundled app (R5-08/R8): undecided is `Unsupported` here
            PermissionKind::Microphone | PermissionKind::Camera => {
                // Only an undecided one needs the prompt; a refusal is the answer
                return match self.status(kind)? {
                    PermissionStatus::NotDetermined => {
                        Err(PlatformError::Unsupported("permission.request-av"))
                    }
                    done @ (PermissionStatus::Granted
                    | PermissionStatus::Denied
                    | PermissionStatus::NotApplicable) => Ok(done),
                };
            }
        }
        REQUESTED.fetch_or(bit(kind), Ordering::AcqRel);
        self.status(kind)
    }
}
