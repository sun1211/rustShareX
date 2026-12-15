// Test helper of the e2e window-picture suite (`layout_parity.rs`, UI-P-2-02): a solid magenta window above every other
// window, standing for "another app's window in front of the one being photographed". It runs until the test kills it.
// usage: swift occluder.swift <x> <y> <width> <height>   (screen points, origin at the top-left of the main display)
import AppKit

// The four numbers of the command line
let numbers = CommandLine.arguments.compactMap { Double($0) }
guard numbers.count == 4 else {
    print("usage: occluder.swift x y width height")
    exit(2)
}
let app = NSApplication.shared
// No Dock icon and no menu bar: the helper must not take the focus from anything
app.setActivationPolicy(.accessory)
// Cocoa counts y from the bottom of the main display, the test from the top
let mainHeight = NSScreen.screens[0].frame.height
let frame = NSRect(x: numbers[0], y: mainHeight - numbers[1] - numbers[3], width: numbers[2], height: numbers[3])
let window = NSWindow(contentRect: frame, styleMask: .borderless, backing: .buffered, defer: false)
// Pure magenta (255, 0, 255): no theme of the app uses it
window.backgroundColor = NSColor(red: 1, green: 0, blue: 1, alpha: 1)
window.isOpaque = true
// Above floating windows and the menu bar, so no level the app can give its own windows is higher
window.level = .screenSaver
window.orderFrontRegardless()
// The test waits for this line before it takes the picture
print("ready")
fflush(stdout)
app.run()
