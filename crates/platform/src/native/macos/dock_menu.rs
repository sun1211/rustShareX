//! The Dock menu hook (R-19, ADR 0022).
//!
//! Original: none. Ported from: `$TS` `app.dock.setMenu`. AppKit has no setter for the Dock menu: when the user opens it,
//! AppKit asks the application delegate for `-applicationDockMenu:`. `winit` owns the delegate (`WinitApplicationDelegate`)
//! and does not implement that method, so this file adds it to the delegate's class at run time and answers with the `NSMenu`
//! `muda` built. Everything here runs on the main thread, where AppKit asks.

use objc2::MainThreadMarker;
use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;
use objc2_app_kit::{NSApplication, NSMenu};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    // The Dock menu AppKit gets, kept on the main thread (the only one AppKit asks from)
    static DOCK_MENU: RefCell<Option<Retained<NSMenu>>> = const { RefCell::new(None) };
}

// Whether the method was added to the delegate's class: it is added once per process, whatever the menu does later
static HOOKED: AtomicBool = AtomicBool::new(false);

/// `-[delegate applicationDockMenu:]`: the menu set last, or nil when none was set.
extern "C-unwind" fn application_dock_menu(
    _this: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
) -> *mut AnyObject {
    DOCK_MENU.with(|slot| {
        // Nil makes AppKit show only its own rows
        slot.borrow().as_ref().map_or(std::ptr::null_mut(), |menu| {
            Retained::as_ptr(menu).cast::<AnyObject>().cast_mut()
        })
    })
}

/// Adds `applicationDockMenu:` to the class of the application delegate, once.
fn hook_delegate(mtm: MainThreadMarker) -> Result<(), String> {
    // Added already: only the stored menu changes
    if HOOKED.load(Ordering::Acquire) {
        return Ok(());
    }
    let delegate = NSApplication::sharedApplication(mtm)
        .delegate()
        .ok_or_else(|| "the application has no delegate yet".to_owned())?;
    // The protocol object is the object itself; `AsRef` names the target because `Retained` has its own `AsRef`
    let object: &AnyObject = AsRef::<AnyObject>::as_ref(&*delegate);
    let class: &AnyClass = object.class();
    let selector = sel!(applicationDockMenu:);
    // A delegate that answers it already (a later `winit`) keeps its own answer; the Dock menu cannot be set then
    if class.instance_method(selector).is_some() {
        return Err("the application delegate already provides a Dock menu".to_owned());
    }
    let method: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> *mut AnyObject =
        application_dock_menu;
    // SAFETY: both types are function pointers of one machine word with the C-unwind ABI; `Imp` is the type-erased form
    // the runtime expects, and the runtime calls it with the arguments of the type encoding given below.
    let imp = unsafe {
        std::mem::transmute::<extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> *mut AnyObject, Imp>(
            method,
        )
    };
    // SAFETY: `class` is a live class (the delegate's), `selector` is a valid selector, `imp` takes (self, _cmd, sender) and
    // returns an object pointer, which is exactly what the encoding "@@:@" says (returns id, takes id, SEL, id).
    let added = unsafe {
        class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            selector,
            imp,
            c"@@:@".as_ptr(),
        )
    };
    // The runtime refused to add it
    if !added.as_bool() {
        // Nothing was hooked, so the next call tries again
        return Err("the Dock menu method could not be added to the application delegate".to_owned());
    }
    HOOKED.store(true, Ordering::Release);
    Ok(())
}

/// Makes the `NSMenu` at `menu` the Dock menu. `menu` is the pointer `muda` gives for its menu (`ContextMenu::ns_menu`); it
/// is retained here, so the muda menu may be dropped afterwards. Main thread only.
pub fn set_dock_menu(menu: *mut c_void) -> Result<(), String> {
    let mtm =
        MainThreadMarker::new().ok_or_else(|| "the Dock menu is set from the main thread".to_owned())?;
    // SAFETY: `muda` documents the pointer as a valid `NSMenu` for as long as its menu lives, which the caller guarantees
    // for this call; `retain` takes its own reference, and returns `None` for a null pointer.
    let menu = unsafe { Retained::retain(menu.cast::<NSMenu>()) }
        .ok_or_else(|| "the Dock menu is null".to_owned())?;
    hook_delegate(mtm)?;
    // The old menu is released here
    DOCK_MENU.with(|slot| *slot.borrow_mut() = Some(menu));
    Ok(())
}
