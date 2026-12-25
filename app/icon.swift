// Cuts the phone's icon to a Mac's shape, in every size a Mac asks for. swift icon.swift PICTURE FOLDER.iconset
import AppKit

let (from, to) = (CommandLine.arguments[1], CommandLine.arguments[2])
guard let art = NSImage(contentsOfFile: from) else { fatalError("No picture at \(from)") }
for size in [16, 32, 128, 256, 512] {
  for scale in [1, 2] {
    let wide = size * scale, k = CGFloat(wide) / 1024
    guard let map = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: wide, pixelsHigh: wide, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { fatalError("No room to draw") }
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: map)
    NSGraphicsContext.current?.imageInterpolation = .high
    // Apple's grid: 824 of 1024, with corners of 185.
    let tile = NSRect(x: 100 * k, y: 100 * k, width: 824 * k, height: 824 * k)
    NSBezierPath(roundedRect: tile, xRadius: 185 * k, yRadius: 185 * k).addClip()
    art.draw(in: tile)
    NSGraphicsContext.current?.flushGraphics()
    try map.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(to)/icon_\(size)x\(size)\(scale == 2 ? "@2x" : "").png"))
  }
}
