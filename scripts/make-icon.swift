// Draws the app icon (a dark rounded square with a white disc and a cut-out, like the menu-bar icon)
// at every size macOS wants, into the iconset folder given as the first argument.
import AppKit

let dir = CommandLine.arguments[1]
try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)

func draw(_ px: Int) -> Data {
    let s = CGFloat(px)
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let inset = s * 0.06
    let tile = NSBezierPath(roundedRect: NSRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset), xRadius: s * 0.22, yRadius: s * 0.22)
    NSGradient(starting: NSColor(red: 0.20, green: 0.16, blue: 0.36, alpha: 1), ending: NSColor(red: 0.07, green: 0.07, blue: 0.14, alpha: 1))!.draw(in: tile, angle: -90)
    let disc = NSBezierPath(ovalIn: NSRect(x: s * 0.24, y: s * 0.24, width: s * 0.52, height: s * 0.52))
    NSColor.white.setFill()
    disc.fill()
    let cut = NSBezierPath(ovalIn: NSRect(x: s * 0.42, y: s * 0.42, width: s * 0.16, height: s * 0.16))
    NSColor(red: 0.12, green: 0.10, blue: 0.24, alpha: 1).setFill()
    cut.fill()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let sizes: [(String, Int)] = [
    ("icon_16x16", 16), ("icon_16x16@2x", 32), ("icon_32x32", 32), ("icon_32x32@2x", 64),
    ("icon_128x128", 128), ("icon_128x128@2x", 256), ("icon_256x256", 256), ("icon_256x256@2x", 512),
    ("icon_512x512", 512), ("icon_512x512@2x", 1024),
]
for (name, px) in sizes {
    try! draw(px).write(to: URL(fileURLWithPath: "\(dir)/\(name).png"))
}
