import Foundation
import CoreGraphics
import ImageIO

/// A picture that's ready to draw, no bigger than `most` if you say so. Unpacking one takes a while, so it isn't done on the
/// thread that draws.
nonisolated func unpack(_ data: Data, most: Int? = nil) async -> CGImage? {
  await Task.detached(priority: .userInitiated) {
    guard let file = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
    guard let most else { return CGImageSourceCreateImageAtIndex(file, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary) }
    let small = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: most, kCGImageSourceShouldCacheImmediately: true] as CFDictionary
    guard let image = CGImageSourceCreateThumbnailAtIndex(file, 0, small) else { return nil }
    // A small JPEG comes back with its colours in an order Apple's texture loader misreads: gold sails turned blue. This order it reads right.
    let order = CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
    guard let space = CGColorSpace(name: CGColorSpace.sRGB),
      let paper = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: order)
    else { return nil }
    paper.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    return paper.makeImage()
  }.value
}

/// Covers that are ready to draw. It keeps the ones you were just looking at, up to a limit, and forgets the rest.
@MainActor final class Prints {
  static let shared = Prints()
  final class Print: Sendable {
    let image: CGImage
    /// The colour there's most of, not counting greys unless that's all there is.
    let dye: CGColor
    init(_ image: CGImage, _ dye: CGColor) { (self.image, self.dye) = (image, dye) }
  }
  private let kept = NSCache<NSString, Print>()
  init() { kept.totalCostLimit = 96 << 20 }

  private func name(_ from: String, _ most: Int, _ tint: CoverTint?) -> NSString { "\(most) \(tint.map { "\($0.dark) \($0.light) " } ?? "")\(from)" as NSString }
  func now(_ from: String, most: Int, tint: CoverTint? = nil) -> Print? { kept.object(forKey: name(from, most, tint)) }
  private var loading: [String: Task<Print?, Never>] = [:]
  func get(_ from: String, most: Int, tint: CoverTint? = nil) async -> Print? {
    if let it = now(from, most: most, tint: tint) { return it }
    guard !Task.isCancelled else { return nil }
    let key = name(from, most, tint) as String
    if let pending = loading[key] { return await pending.value }
    // One decode even if several views ask during a transition. A view going away
    // must not cancel the shared request for the other views.
    let task = Task<Print?, Never> {
      guard let data = await Self.bytes(from), let image = await unpack(data, most: most) else { return nil }
      return await Task.detached {
        let worn = tint.flatMap { $0.print(image) } ?? image
        return Print(worn, Self.dye(worn))
      }.value
    }
    loading[key] = task
    defer { loading[key] = nil }
    guard let it = await task.value else { return nil }
    kept.setObject(it, forKey: key as NSString, cost: it.image.bytesPerRow * it.image.height)
    return it
  }
  /// A cover that came from a server is a file the app keeps for its screens, and the engine doesn't have it.
  nonisolated static let own = "app:/tmp/"
  nonisolated static func bytes(_ at: String) async -> Data? {
    if StreamPages.online(at) { return try? await StreamPages.shared.bytes(at) }
    guard at.hasPrefix(own) else {
      guard let url = URL(string: at), let (data, response) = try? await URLSession.shared.data(from: url), (response as? HTTPURLResponse)?.statusCode == 200 else { return nil }
      return data
    }
    let file = URL(filePath: NSTemporaryDirectory()).appending(path: Bundle.main.bundleIdentifier ?? "page.lastferry.app").appending(path: at.dropFirst(own.count))
    return await Waiting.run { try? Data(contentsOf: file) }
  }
  nonisolated static func dye(_ image: CGImage) -> CGColor {
    let (w, h) = (24, 36)
    var dots = [UInt8](repeating: 0, count: w * h * 4)
    let drawn = dots.withUnsafeMutableBytes { raw -> Bool in
      guard let space = CGColorSpace(name: CGColorSpace.sRGB),
        let paper = CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
      else { return false }
      paper.interpolationQuality = .medium
      paper.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
      return true
    }
    guard drawn else { return Shade.unknown.cg() }
    // Twelve families of colour, and one for greys. Greys count for less, so a white page with a red coat is red.
    var sums = [SIMD4<Double>](repeating: .zero, count: 13)
    for i in 0..<(w * h) {
      let (r, g, b) = (Double(dots[i * 4]) / 255, Double(dots[i * 4 + 1]) / 255, Double(dots[i * 4 + 2]) / 255)
      let top = max(r, g, b), low = min(r, g, b), far = top - low
      var hue = 0.0
      if far > 0 { hue = top == r ? (g - b) / far : top == g ? 2 + (b - r) / far : 4 + (r - g) / far }
      let grey = far < 0.12, weight = grey ? 0.25 : 0.3 + far
      sums[grey ? 12 : Int((hue * 2 + 12).rounded()) % 12] += SIMD4(r, g, b, 1) * weight
    }
    guard let most = sums.max(by: { $0.w < $1.w }), most.w > 0 else { return Shade.unknown.cg() }
    return CGColor(srgbRed: most.x / most.w, green: most.y / most.w, blue: most.z / most.w, alpha: 1)
  }
}
