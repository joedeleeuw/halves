import AppKit

let outDir = URL(fileURLWithPath: "Assets.xcassets/AppIcon.appiconset", isDirectory: true)
try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

func drawIcon(_ s: CGFloat) {
    let inset = s * 100 / 1024
    let plate = CGRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset)
    let platePath = NSBezierPath(roundedRect: plate, xRadius: plate.width * 0.225, yRadius: plate.width * 0.225)

    NSGraphicsContext.saveGraphicsState()
    let shadow = NSShadow()
    shadow.shadowColor = NSColor.black.withAlphaComponent(0.22)
    shadow.shadowBlurRadius = s * 0.025
    shadow.shadowOffset = NSSize(width: 0, height: -s * 0.010)
    shadow.set()
    NSColor.white.setFill()
    platePath.fill()
    NSGraphicsContext.restoreGraphicsState()

    NSGradient(colors: [NSColor(white: 1.0, alpha: 1), NSColor(white: 0.985, alpha: 1), NSColor(white: 0.925, alpha: 1)],
               atLocations: [0, 0.45, 1], colorSpace: .deviceGray)!
        .draw(in: platePath, angle: -90)

    NSGraphicsContext.saveGraphicsState()
    platePath.addClip()
    let rim = NSBezierPath(roundedRect: plate.insetBy(dx: s * 0.004, dy: s * 0.004),
                           xRadius: plate.width * 0.22, yRadius: plate.width * 0.22)
    rim.lineWidth = s * 0.006
    NSColor.white.withAlphaComponent(0.9).setStroke()
    rim.stroke()
    NSGraphicsContext.restoreGraphicsState()
    platePath.lineWidth = max(1, s / 512)
    NSColor(white: 0, alpha: 0.08).setStroke()
    platePath.stroke()

    let frame = CGRect(x: s * 0.23, y: s * 0.30, width: s * 0.54, height: s * 0.40)
    let radius = s * 0.067
    let window = NSBezierPath(roundedRect: frame, xRadius: radius, yRadius: radius)
    NSColor(white: 0.09, alpha: 1).setFill()
    window.fill()

    let insetWidth = s * 0.042
    var opening = frame.insetBy(dx: insetWidth, dy: insetWidth)
    opening.origin.x = s * 0.52
    opening.size.width = frame.maxX - insetWidth - opening.minX
    NSColor(white: 0.98, alpha: 1).setFill()
    NSBezierPath(roundedRect: opening, xRadius: radius - insetWidth, yRadius: radius - insetWidth).fill()
}

func png(pixels: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
                               bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = NSSize(width: pixels, height: pixels)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSGraphicsContext.current?.imageInterpolation = .high
    drawIcon(CGFloat(pixels))
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

var images: [[String: String]] = []
for points in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let name = "icon_\(points)x\(points)\(scale == 2 ? "@2x" : "").png"
        try png(pixels: points * scale).write(to: outDir.appendingPathComponent(name))
        images.append(["idiom": "mac", "size": "\(points)x\(points)", "scale": "\(scale)x", "filename": name])
    }
}
let contents: [String: Any] = ["images": images, "info": ["author": "xcode", "version": 1]]
try JSONSerialization.data(withJSONObject: contents, options: [.prettyPrinted, .sortedKeys])
    .write(to: outDir.appendingPathComponent("Contents.json"))
try #"{"info":{"author":"xcode","version":1}}"#.data(using: .utf8)!
    .write(to: outDir.deletingLastPathComponent().appendingPathComponent("Contents.json"))
print("Wrote \(images.count) icon sizes to \(outDir.path)")
