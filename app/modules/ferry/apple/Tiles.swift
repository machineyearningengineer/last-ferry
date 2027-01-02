import CoreGraphics
import Foundation
import ImageIO
import QuartzCore

/// A strip uses top-left page coordinates. Round out to source pixels and draw
/// the entire expanded rectangle so adjacent tile boundaries agree at any scale.
struct StripTile {
  let source: CGRect
  let target: CGRect

  init?(pixels: CGSize, frame: CGRect, clip: CGRect) {
    let visible = frame.intersection(clip)
    guard !visible.isEmpty, pixels.width > 0, pixels.height > 0 else { return nil }
    let x = frame.width / pixels.width, y = frame.height / pixels.height
    source = CGRect(x: (visible.minX - frame.minX) / x, y: (visible.minY - frame.minY) / y,
                    width: visible.width / x, height: visible.height / y)
      .insetBy(dx: -1, dy: -1).integral.intersection(CGRect(origin: .zero, size: pixels))
    target = CGRect(x: frame.minX + source.minX * x, y: frame.minY + source.minY * y,
                    width: source.width * x, height: source.height * y)
  }

  func draw(_ image: CGImage, in context: CGContext) {
    guard let part = image.cropping(to: source) else { return }
    context.saveGState()
    context.translateBy(x: target.minX, y: target.maxY)
    context.scaleBy(x: 1, y: -1)
    context.draw(part, in: CGRect(origin: .zero, size: target.size))
    context.restoreGState()
  }
}

/// Each layer has one immutable page. CATiledLayer can call draw on several threads.
final class StripLayer: CATiledLayer, @unchecked Sendable {
  private let page: StripPicture
  init(_ picture: StripPicture) {
    page = picture
    super.init()
    tileSize = CGSize(width: 1024, height: 512)
    needsDisplayOnBoundsChange = true
  }
  override init(layer: Any) {
    page = (layer as! StripLayer).page
    super.init(layer: layer)
  }
  required init?(coder: NSCoder) { nil }
  override class func fadeDuration() -> CFTimeInterval { 0 }
  override func draw(in ctx: CGContext) {
    let picture = page.image
    let size = CGSize(width: picture.width, height: picture.height)
    guard let tile = StripTile(pixels: size, frame: bounds, clip: ctx.boundingBoxOfClipPath) else { return }
    page.inTurn { tile.draw(picture, in: ctx) }
  }
  /// What a page is known by, if it's on a server.
  nonisolated static func online(_ url: URL) -> String? {
    url.path.range(of: "/f/online/").map { "online/" + url.path[$0.upperBound...] }
  }
  nonisolated static func load(_ url: URL) async -> StripPicture? {
    if let key = online(url) {
      guard let data = try? await StreamPages.shared.bytes(key), !Task.isCancelled else { return nil }
      return StripPicture(data)
    }
    guard let data = await Asked.bytes(url), !Task.isCancelled else { return nil }
    return StripPicture(data)
  }
}

/// Layer copies share the same admission and lifetime. Keep the ordinary lazy
/// image available so pressure can drop the cached one even while on screen.
final class StripPicture: Sendable {
  #if os(macOS)
  let raster: StripRaster?
  #endif
  let original: CGImage
  private let cache: StripCache?
  private let enormous: Bool
  private static let turn = NSLock()
  var image: CGImage { cache?.image(for: self) ?? original }

  init?(_ data: Data, cache: StripCache = .shared) {
    let bytes = data as CFData
    guard let source = CGImageSourceCreateWithData(bytes, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCache: false] as CFDictionary)
    else { return nil }
    guard image.width <= Dots.most / image.height else { return nil }
    enormous = image.width * image.height > Dots.full
    original = image
    #if os(macOS)
    raster = StripRaster(source, image)
    #endif
    guard CGImageSourceGetType(source) as String? == "public.png",
          let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let depth = properties[kCGImagePropertyDepth] as? Int,
          let cost = StripCache.cost(width: image.width, height: image.height, depth: max(depth, image.bitsPerComponent)),
          image.bitsPerPixel <= 32, image.bytesPerRow <= cost / image.height
    else { self.cache = nil; return }
    self.cache = cache
    cache.add(self, bytes: bytes, cost: cost)
  }

  deinit { cache?.remove(self) }

  /// Drawing any tile of an enormous picture unpacks the whole of it, so they all take turns. It isn't shown at half its
  /// size as a page is, because a strip that's long but not wide would be blurred.
  func inTurn(_ draw: () -> Void) {
    guard enormous else { return draw() }
    Self.turn.withLock { autoreleasepool(invoking: draw) }
  }
}

/// Bound decoded PNG pixels across all live pages. The lock protects the
/// budget and images together. Drawing always happens outside it.
final class StripCache: @unchecked Sendable {
  static let shared = StripCache(monitorPressure: true)
  static let limit = 32 * 1024 * 1024
  private let lock = NSLock()
  private var images: [ObjectIdentifier: (image: CGImage, cost: Int)] = [:]
  private var used = 0
  private var paused = false
  private let pressure: DispatchSourceMemoryPressure?

  init(monitorPressure: Bool = false) {
    guard monitorPressure else { pressure = nil; return }
    let pressure = DispatchSource.makeMemoryPressureSource(eventMask: [.normal, .warning, .critical])
    self.pressure = pressure
    pressure.setEventHandler { [weak self] in
      guard let self else { return }
      setPressure(self.pressure?.data != .normal)
    }
    pressure.activate()
  }

  // Charge even grayscale as RGBA, rounding rows up for alignment. Exclude
  // high-depth sources even if ImageIO presents an 8-bit output image.
  static func cost(width: Int, height: Int, depth: Int) -> Int? {
    guard (1...8).contains(depth), width > 0, width <= limit / 4, height > 0 else { return nil }
    let stride = (width * 4 + 63) / 64 * 64
    guard height <= limit / stride else { return nil }
    return stride * height
  }

  fileprivate func add(_ page: StripPicture, bytes: CFData, cost: Int) {
    lock.withLock {
      guard !paused, cost <= Self.limit - used,
            let source = CGImageSourceCreateWithData(bytes, nil),
            let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCache: true] as CFDictionary)
      else { return }
      images[ObjectIdentifier(page)] = (image, cost)
      used += cost
    }
  }

  fileprivate func image(for page: StripPicture) -> CGImage? {
    lock.withLock { images[ObjectIdentifier(page)]?.image }
  }

  fileprivate func remove(_ page: StripPicture) {
    lock.withLock {
      if let entry = images.removeValue(forKey: ObjectIdentifier(page)) { used -= entry.cost }
    }
  }

  func setPressure(_ low: Bool) {
    lock.withLock {
      paused = low
      if low {
        images.removeAll()
        used = 0
      }
    }
  }
}

#if os(macOS)
/// Decode a tall WebP once off the UI thread. A clipped layer can then scroll
/// without scheduling a fresh WebP decode for every exposed tile.
final class StripRaster: Sendable {
  private static let slots = DispatchSemaphore(value: 3)
  let image: CGImage

  init?(_ source: CGImageSource, _ header: CGImage) {
    guard CGImageSourceGetType(source) as String? == "org.webmproject.webp",
          header.height <= 16384, header.width <= 16384, header.height > 0,
          header.bitsPerComponent <= 8, header.bitsPerPixel <= 32,
          max(header.bytesPerRow, header.width * 4) <= (48 * 1024 * 1024) / header.height,
          !Task.isCancelled, Self.slots.wait(timeout: .now()) == .success else { return nil }
    let options = [kCGImageSourceShouldCache: true, kCGImageSourceShouldCacheImmediately: true] as CFDictionary
    guard let decoded = CGImageSourceCreateImageAtIndex(source, 0, options) else {
      Self.slots.signal()
      return nil
    }
    image = decoded
  }

  deinit { Self.slots.signal() }
}
#endif
