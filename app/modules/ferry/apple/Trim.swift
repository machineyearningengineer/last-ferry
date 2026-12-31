import CoreGraphics

/// Finds the part of a page that has something on it, so blank edges don't take up a small screen.
enum Trim {
  static let whole = CGRect(x: 0, y: 0, width: 1, height: 1)
  /// How big the copy is that it looks at.
  private static let most = 512
  /// How far from the paper something has to be to count as drawn, out of 255. Scans and JPEGs are never quite even.
  private static let faint = 24
  /// The most it takes off one side. More than that, and the empty space is probably part of the drawing.
  private static let deep = 0.15

  /// Which part of the picture to show, from 0 to 1. All of it, unless its edges are plain white or plain black.
  nonisolated static func inked(_ image: CGImage) async -> CGRect { await Task.detached(priority: .userInitiated) { look(image) }.value }

  nonisolated static func look(_ image: CGImage) -> CGRect {
    let scale = min(1, Double(most) / Double(max(image.width, image.height, 1)))
    let (wide, tall) = (Int(Double(image.width) * scale), Int(Double(image.height) * scale))
    guard wide > 16, tall > 16 else { return whole }
    var dots = [UInt8](repeating: 255, count: wide * tall)
    let drawn = dots.withUnsafeMutableBytes { room in
      guard let paper = CGContext(data: room.baseAddress, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return false }
      // Where a picture is clear, you see white.
      paper.setFillColor(gray: 1, alpha: 1)
      paper.fill(CGRect(x: 0, y: 0, width: wide, height: tall))
      paper.interpolationQuality = .medium
      paper.draw(image, in: CGRect(x: 0, y: 0, width: wide, height: tall))
      return true
    }
    guard drawn else { return whole }
    /// How much of one side is blank. `dot` counts lines in from that side. Each side is its own, because a drawing often runs
    /// off one of them.
    func edge(_ lines: Int, _ long: Int, _ dot: (Int, Int) -> UInt8) -> Double {
      let ends = [Int(dot(0, 0)), Int(dot(0, long - 1))]
      guard ends.allSatisfy({ $0 > 230 }) || ends.allSatisfy({ $0 < 25 }) else { return 0 }
      let paper = ends[0] > 230 ? 255 : 0, far = Int(Double(lines) * deep)
      // A speck of dust is let go. A page number isn't.
      func plain(_ line: Int) -> Bool { (0..<long).count { abs(Int(dot(line, $0)) - paper) > faint } * 100 <= long }
      // A sliver is left on, so nothing touches the side of the screen.
      return Double(max(0, ((0..<far).first { !plain($0) } ?? far) - 2)) / Double(lines)
    }
    // Only a page that's dark in every corner is on black paper. A scan can have a shadow down one side.
    let paper = [0, wide - 1, (tall - 1) * wide, tall * wide - 1].allSatisfy { dots[$0] < 25 } ? 0 : 255
    /// Whether any line across the middle has something on it.
    func marked(_ lines: Int, _ long: Int, _ dot: (Int, Int) -> UInt8) -> Bool {
      let (skip, ends) = (Int(Double(lines) * deep), Int(Double(long) * deep))
      return (skip..<lines - skip).contains { line in
        (ends..<long - ends).count { abs(Int(dot(line, $0)) - paper) > faint } * 100 > long
      }
    }
    // A blank page has no edges to take off. It stays as big as the page beside it.
    guard marked(tall, wide, { dots[$0 * wide + $1] }) || marked(wide, tall, { dots[$1 * wide + $0] }) else { return whole }
    let left = edge(wide, tall) { dots[$1 * wide + $0] }, right = edge(wide, tall) { dots[$1 * wide + wide - 1 - $0] }
    let top = edge(tall, wide) { dots[$0 * wide + $1] }, bottom = edge(tall, wide) { dots[(tall - 1 - $0) * wide + $1] }
    return CGRect(x: left, y: top, width: 1 - left - right, height: 1 - top - bottom)
  }
}
