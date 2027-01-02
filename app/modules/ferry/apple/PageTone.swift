import CoreGraphics
import Foundation
import ImageIO

/// The colours along one edge of a page, from left to right. It's worked out once, and only the colours are kept.
nonisolated final class PageTone: Sendable {
  static let parts = 24, rows = 9
  let along: [SIMD3<Double>], mean: SIMD3<Double>
  init(_ along: [SIMD3<Double>]) { (self.along, mean) = (along, along.reduce(.zero, +) / Double(max(along.count, 1))) }

  /// `across` and `deep` go from 0 to 1. Further from the page, its colours run together.
  func at(_ across: CGFloat, deep: CGFloat) -> SIMD3<Double> {
    guard along.count > 1 else { return mean }
    let to = min(max(Double(across) * Double(along.count) - 0.5, 0), Double(along.count - 1)), i = Int(to), part = to - Double(i)
    let here = along[i] * (1 - part) + along[min(i + 1, along.count - 1)] * part
    return here + (mean - here) * Double(min(max(deep, 0), 1))
  }

  @MainActor private static let kept = { let all = NSCache<NSString, PageTone>(); all.countLimit = 64; return all }()
  /// It never asks a server for a page. One that comes from a server is looked at once it's here.
  @MainActor static func of(_ address: String, foot: Bool) async -> PageTone? {
    let key = "\(foot) \(address)" as NSString
    if let it = kept.object(forKey: key) { return it }
    guard let url = URL(string: address) else { return nil }
    let data: Data?
    if let online = StripLayer.online(url) { data = await StreamPages.shared.had(online) } else { data = await Prints.bytes(address) }
    guard let data, let it = await Task.detached(priority: .utility, operation: { look(data, foot: foot) }).value else { return nil }
    kept.setObject(it, forKey: key)
    return it
  }
  static func look(_ data: Data, foot: Bool) -> PageTone? {
    guard let (wide, tall) = Dots.of(data), wide * tall <= Dots.full, let file = CGImageSourceCreateWithData(data as CFData, nil), let image = CGImageSourceCreateImageAtIndex(file, 0, [kCGImageSourceShouldCache: false] as CFDictionary) else { return nil }
    let thin = min(image.height, max(rows, image.width / 100))
    guard let edge = image.cropping(to: CGRect(x: 0, y: foot ? image.height - thin : 0, width: image.width, height: thin)), let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
    var dots = [UInt8](repeating: 0, count: parts * rows * 4)
    let drawn = dots.withUnsafeMutableBytes { raw -> Bool in
      guard let paper = CGContext(data: raw.baseAddress, width: parts, height: rows, bitsPerComponent: 8, bytesPerRow: parts * 4, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return false }
      // What you can see through is white here, the way it is on paper.
      paper.setFillColor(CGColor(gray: 1, alpha: 1))
      paper.fill(CGRect(x: 0, y: 0, width: parts, height: rows))
      paper.interpolationQuality = .medium
      paper.draw(edge, in: CGRect(x: 0, y: 0, width: parts, height: rows))
      return true
    }
    guard drawn else { return nil }
    // The middle one of the rows, so a thin line drawn round the page doesn't count.
    return PageTone((0..<parts).map { across in
      (0..<rows).map { row in
        let at = (row * parts + across) * 4
        return SIMD3(Double(dots[at]), Double(dots[at + 1]), Double(dots[at + 2])) / 255
      }.sorted { ($0 as SIMD3<Double>).sum() < $1.sum() }[rows / 2]
    })
  }
}
