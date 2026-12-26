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
  private let picture: CGImage
  init(_ image: CGImage) {
    picture = image
    super.init()
    tileSize = CGSize(width: 1024, height: 512)
    needsDisplayOnBoundsChange = true
  }
  override init(layer: Any) {
    picture = (layer as! StripLayer).picture
    super.init(layer: layer)
  }
  required init?(coder: NSCoder) { nil }
  override class func fadeDuration() -> CFTimeInterval { 0 }
  override func draw(in ctx: CGContext) {
    let size = CGSize(width: picture.width, height: picture.height)
    StripTile(pixels: size, frame: bounds, clip: ctx.boundingBoxOfClipPath)?.draw(picture, in: ctx)
  }
  nonisolated static func load(_ url: URL) async -> CGImage? {
    guard let (data, response) = try? await URLSession.shared.data(from: url),
          (response as? HTTPURLResponse)?.statusCode == 200, !Task.isCancelled,
          let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
    return CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCache: false] as CFDictionary)
  }
}
