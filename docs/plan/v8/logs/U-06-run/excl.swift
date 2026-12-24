import AppKit
// Two own windows on one spot: green below (normal), red above (sharingType none). Prints "ready", quits after argv[1] seconds.
let app = NSApplication.shared; app.setActivationPolicy(.accessory)
let secs = Double(CommandLine.arguments[1])!; let none = CommandLine.arguments[2] == "none"
func win(_ c: NSColor,_ l: Int,_ hide: Bool = false)->NSWindow{ let w=NSWindow(contentRect:NSRect(x:200,y:200,width:240,height:160),styleMask:.borderless,backing:.buffered,defer:false); w.level=NSWindow.Level(rawValue:l); w.backgroundColor=c; w.isOpaque=true; w.ignoresMouseEvents=true; if hide { w.sharingType = .none }; w.orderFrontRegardless(); return w }
let g=win(.green,1000), r=win(.red,1001,none)
print("sharing \(r.sharingType.rawValue) ready \(r.windowNumber) screen \(NSScreen.screens[0].frame) scale \(NSScreen.screens[0].backingScaleFactor)"); fflush(stdout)
DispatchQueue.main.asyncAfter(deadline:.now()+secs){ exit(0) }
app.run()
