import CoreGraphics
import Foundation

/// A cover in the theme's two colours: its darks become the darker one, and its lights the lighter. So it's never a negative.
struct CoverTint: Hashable, Sendable {
  let dark: UInt32, light: UInt32
  /// What covers wear now. Nothing means their own colours.
  @MainActor static var now: CoverTint? { didSet { if now != oldValue { NotificationCenter.default.post(name: changed, object: nil) } } }
  static let changed = Notification.Name("page.lastferry.tint")

  init?(_ one: String, _ other: String) {
    func read(_ said: String) -> UInt32? { said.split(separator: "#").last.flatMap { UInt32($0.prefix(6), radix: 16) } }
    guard let a = read(one), let b = read(other) else { return nil }
    (dark, light) = (a, b)
  }

  /// A new picture. The one it came from isn't touched. It's drawn in greys first, and then each grey is given its colour.
  func print(_ image: CGImage) -> CGImage? {
    let all = CGRect(x: 0, y: 0, width: image.width, height: image.height)
    let inks = (0..<256).flatMap { step in
      [16, 8, 0].map { by -> UInt8 in
        let a = Int(dark >> UInt32(by) & 255), b = Int(light >> UInt32(by) & 255)
        return UInt8(a + (b - a) * step / 255)
      }
    }
    guard let space = CGColorSpace(name: CGColorSpace.sRGB), let greys = CGColorSpace(name: CGColorSpace.genericGrayGamma2_2),
      let grey = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: greys, bitmapInfo: CGImageAlphaInfo.none.rawValue)
    else { return nil }
    grey.draw(image, in: all)
    guard let data = grey.makeImage()?.dataProvider, let two = CGColorSpace(indexedBaseSpace: space, last: 255, colorTable: inks),
      let inked = CGImage(
        width: image.width, height: image.height, bitsPerComponent: 8, bitsPerPixel: 8, bytesPerRow: grey.bytesPerRow, space: two, bitmapInfo: [], provider: data, decode: nil, shouldInterpolate: false, intent: .defaultIntent),
      // What draws it wants it in this order.
      let paper = CGContext(
        data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
    else { return nil }
    paper.draw(inked, in: all)
    return paper.makeImage()
  }
}

/// Draws a cover again when what covers wear changes.
@MainActor final class TintWatch {
  var again: () -> Void = {}
  private var watch: NSObjectProtocol?
  init() {
    watch = NotificationCenter.default.addObserver(forName: CoverTint.changed, object: nil, queue: nil) { [weak self] _ in MainActor.assumeIsolated { self?.again() } }
  }
  /// Whoever asked has gone, though what it drew may still be on its way out.
  func stop() { again = {} }
  isolated deinit { if let watch { NotificationCenter.default.removeObserver(watch) } }
}
