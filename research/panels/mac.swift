// What a Mac is needed for when measuring the panel finder: asking Apple’s Vision about the same pages,
// and drawing what was found over them.
//
//   swift mac.swift vision FOLDER > vision.txt     every FOLDER/*.pgm
//   swift mac.swift draw OUT.png COLUMNS TALL PAGE...   each PAGE beside its .txt
//   swift mac.swift gray PICTURE OUT.pgm           any picture, as the finder would be given it
import AppKit
import Vision

struct Plain { let wide: Int, tall: Int, gray: Data }
func read(_ url: URL) -> Plain {
    let all = try! Data(contentsOf: url)
    let parts = all.split(separator: 10, maxSplits: 3, omittingEmptySubsequences: false)
    let size = String(decoding: parts[1], as: UTF8.self).split(separator: " ").map { Int($0)! }
    return Plain(wide: size[0], tall: size[1], gray: Data(parts[3]))
}
func image(_ p: Plain) -> CGImage {
    CGImage(width: p.wide, height: p.tall, bitsPerComponent: 8, bitsPerPixel: 8, bytesPerRow: p.wide,
            space: CGColorSpaceCreateDeviceGray(), bitmapInfo: [], provider: CGDataProvider(data: p.gray as CFData)!,
            decode: nil, shouldInterpolate: true, intent: .defaultIntent)!
}

func vision(_ folder: String) {
    let files = try! FileManager.default.contentsOfDirectory(at: URL(fileURLWithPath: folder), includingPropertiesForKeys: nil)
        .filter { $0.pathExtension == "pgm" }.sorted { $0.path < $1.path }
    var times: [Double] = []
    for file in files {
        let picture = image(read(file)), name = file.deletingPathExtension().lastPathComponent
        // As open as it goes: any number, any shape, and small ones too. What it’s unsure of is left out below.
        let ask = VNDetectRectanglesRequest()
        ask.maximumObservations = 0
        ask.minimumAspectRatio = 0.05
        ask.maximumAspectRatio = 1
        ask.minimumSize = 0.07
        ask.quadratureTolerance = 20
        ask.minimumConfidence = 0.5
        let from = DispatchTime.now().uptimeNanoseconds
        try! VNImageRequestHandler(cgImage: picture).perform([ask])
        times.append(Double(DispatchTime.now().uptimeNanoseconds - from) / 1e6)
        // A panel’s outside and inside are both rectangles, so keep the bigger of any two that mostly overlap.
        var kept: [CGRect] = []
        for box in (ask.results ?? []).map(\.boundingBox).sorted(by: { $0.width * $0.height > $1.width * $1.height }) {
            let inside = kept.contains { k in
                let both = k.intersection(box)
                return !both.isNull && both.width * both.height > 0.5 * box.width * box.height
            }
            if !inside { kept.append(box) }
        }
        print(name)
        for b in kept { print(name, b.minX, 1 - b.maxY, b.maxX, 1 - b.minY) }
    }
    times.sort()
    FileHandle.standardError.write(Data(String(format: "Vision: middle %.1f ms, slowest %.1f ms\n", times[times.count / 2], times.last!).utf8))
}

func draw(_ out: String, _ columns: Int, _ tall: CGFloat, _ pages: [String]) {
    let all = pages.map { URL(fileURLWithPath: $0) }.map { ($0, read($0)) }
    let gap: CGFloat = 24, label: CGFloat = 34
    let widths = all.map { tall * CGFloat($0.1.wide) / CGFloat($0.1.tall) }
    var rows: [[Int]] = []
    for n in all.indices { if n % columns == 0 { rows.append([]) }; rows[rows.count - 1].append(n) }
    let wide = rows.map { $0.reduce(gap) { $0 + max(widths[$1], 120) + gap } }.max()!
    let high = CGFloat(rows.count) * (tall + label + gap) + gap
    let bits = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(wide), pixelsHigh: Int(high), bitsPerSample: 8, samplesPerPixel: 4,
                                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bits)
    NSColor(white: 0.93, alpha: 1).setFill()
    NSRect(x: 0, y: 0, width: wide, height: high).fill()
    for (r, row) in rows.enumerated() {
        var x = gap
        let y = high - CGFloat(r + 1) * (tall + label + gap)
        for n in row {
            let (url, page) = all[n], box = NSRect(x: x, y: y, width: widths[n], height: tall)
            NSGraphicsContext.current!.imageInterpolation = .high
            NSGraphicsContext.current!.cgContext.draw(image(page), in: box)
            let lines = try! String(contentsOf: url.deletingPathExtension().appendingPathExtension("txt"), encoding: .utf8).split(separator: "\n")
            let sure = Double(lines[0])!, trusted = sure >= 0.5
            let colour = trusted ? NSColor(red: 0.85, green: 0.1, blue: 0.25, alpha: 1) : NSColor(white: 0.45, alpha: 1)
            for (k, line) in lines.dropFirst().enumerated() {
                let p = line.split(separator: " ").map { CGFloat(Double($0)!) }
                let b = NSRect(x: box.minX + p[0] * box.width, y: box.maxY - p[3] * box.height, width: (p[2] - p[0]) * box.width, height: (p[3] - p[1]) * box.height)
                colour.setStroke()
                let edge = NSBezierPath(rect: b.insetBy(dx: 2, dy: 2)); edge.lineWidth = 4
                if !trusted { edge.setLineDash([8, 6], count: 2, phase: 0) }
                edge.stroke()
                let dot = NSRect(x: b.midX - 15, y: b.midY - 15, width: 30, height: 30)
                colour.setFill(); NSBezierPath(ovalIn: dot).fill()
                let text = NSAttributedString(string: "\(k + 1)", attributes: [.font: NSFont.boldSystemFont(ofSize: 18), .foregroundColor: NSColor.white])
                text.draw(at: NSPoint(x: dot.midX - text.size().width / 2, y: dot.midY - text.size().height / 2))
            }
            let what = lines.count < 2 ? "whole page" : trusted ? String(format: "%.2f", sure) : String(format: "%.2f, so whole page", sure)
            let name = url.deletingPathExtension().lastPathComponent.split(separator: "-")[0]
            NSAttributedString(string: "\(name) · \(what)", attributes: [.font: NSFont.systemFont(ofSize: 17), .foregroundColor: NSColor.black])
                .draw(at: NSPoint(x: x, y: y + tall + 6))
            x += max(widths[n], 120) + gap
        }
    }
    try! bits.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: out))
}

func gray(_ from: String, _ to: String) {
    let start = DispatchTime.now().uptimeNanoseconds
    let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: from) as CFURL, nil)!, picture = CGImageSourceCreateImageAtIndex(source, 0, nil)!
    let (w, h) = (picture.width, picture.height)
    var bytes = Data(count: w * h)
    bytes.withUnsafeMutableBytes { raw in
        let page = CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w,
                             space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue)!
        page.draw(picture, in: CGRect(x: 0, y: 0, width: w, height: h))
    }
    print(String(format: "Opened %d × %d in %.1f ms", w, h, Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6))
    try! (Data("P5\n\(w) \(h)\n255\n".utf8) + bytes).write(to: URL(fileURLWithPath: to))
}

let words = Array(CommandLine.arguments.dropFirst())
switch words.first {
case "vision": vision(words[1])
case "draw": draw(words[1], Int(words[2])!, CGFloat(Double(words[3])!), Array(words[4...]))
case "gray": gray(words[1], words[2])
default: print("vision FOLDER | draw OUT COLUMNS TALL PAGE... | gray PICTURE OUT")
}
