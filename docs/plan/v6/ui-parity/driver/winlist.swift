import Foundation
import CoreGraphics

// Prints one JSON line per on-screen or off-screen window owned by the given pid:
// id, name, layer, onscreen, x, y, w, h
let pid = Int32(CommandLine.arguments[1])!
let opts: CGWindowListOption = [.optionAll]
let list = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) as! [[String: Any]]
for w in list {
    guard let owner = w[kCGWindowOwnerPID as String] as? Int32, owner == pid else { continue }
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let d: [String: Any] = [
        "id": w[kCGWindowNumber as String] ?? 0,
        "name": w[kCGWindowName as String] ?? "",
        "layer": w[kCGWindowLayer as String] ?? 0,
        "onscreen": w[kCGWindowIsOnscreen as String] ?? false,
        "x": b["X"] ?? 0, "y": b["Y"] ?? 0, "w": b["Width"] ?? 0, "h": b["Height"] ?? 0,
    ]
    let data = try! JSONSerialization.data(withJSONObject: d)
    print(String(data: data, encoding: .utf8)!)
}
