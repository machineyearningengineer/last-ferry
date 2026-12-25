import ExactAppModules
import MetalKit
import UIKit

/// Where a cover is, on a phone. Nobody can touch it.
final class Slip: ExactNativeView {
  var cover = "", round: CGFloat = 0, came = 0
  /// Most of it is on the screen, with nothing pushed over it.
  var seen: Bool {
    guard let window, bounds.width > 1 else { return false }
    var up: UIView? = self
    while let here = up {
      if here.isHidden || here.alpha < 0.01 { return false }
      up = here.superview
    }
    let mine = convert(bounds, to: window), shown = mine.intersection(window.bounds)
    return shown.width * shown.height > mine.width * mine.height * 0.6
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    isUserInteractionEnabled = false
    isAccessibilityElement = false
    if window != nil { Slips.came(self) }
  }
}

/// A picture of the screen as it was, with the book on it. A tap takes it away.
final class Table: UIView {
  static var calm: Bool { UIAccessibility.isReduceMotionEnabled || UIAccessibility.isVoiceOverRunning }
  let board = MTKView()
  let cover: String
  var pressed: () -> Void = {}
  private let photo: UIImage

  init?(over slip: Slip, chip: MTLDevice) {
    guard let window = slip.window else { return nil }
    let how = UIGraphicsImageRendererFormat.preferred()
    how.opaque = true
    photo = UIGraphicsImageRenderer(bounds: window.bounds, format: how).image { _ in window.drawHierarchy(in: window.bounds, afterScreenUpdates: false) }
    cover = slip.cover
    super.init(frame: window.bounds)
    layer.contents = photo.cgImage
    isAccessibilityElement = false
    (board.device, board.colorPixelFormat, board.depthStencilPixelFormat, board.sampleCount) = (chip, .bgra8Unorm, .depth32Float, 4)
    (board.clearColor, board.preferredFramesPerSecond) = (MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0), 120)
    (board.isOpaque, board.isUserInteractionEnabled, board.frame) = (false, false, bounds)
    addSubview(board)
    window.addSubview(self)
    autoresizingMask = [.flexibleWidth, .flexibleHeight]
  }
  required init?(coder: NSCoder) { nil }

  /// The colour just beside a cover, for the gap it leaves.
  func beside(_ slot: CGRect) -> SIMD4<Float> {
    let much = photo.scale, x = slot.minX > 6 ? slot.minX - 4 : slot.maxX + 4
    guard let one = photo.cgImage?.cropping(to: CGRect(x: Int(x * much), y: Int(slot.midY * much), width: 1, height: 1)), let space = CGColorSpace(name: CGColorSpace.sRGB) else { return .zero }
    var dot = [UInt8](repeating: 0, count: 4)
    CGContext(data: &dot, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)?
      .draw(one, in: CGRect(x: 0, y: 0, width: 1, height: 1))
    return SIMD4(Float(dot[0]) / 255, Float(dot[1]) / 255, Float(dot[2]) / 255, 1)
  }
  func leave(_ long: TimeInterval) {
    isUserInteractionEnabled = false
    UIView.animate(withDuration: long) { self.alpha = 0 } completion: { _ in
      self.board.isPaused = true
      self.removeFromSuperview()
    }
  }
  /// What it was a picture of has changed shape.
  override func layoutSubviews() {
    super.layoutSubviews()
    if board.frame.size != bounds.size { pressed() }
  }
  override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) { pressed() }
}
