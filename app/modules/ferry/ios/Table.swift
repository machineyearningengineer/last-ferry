import ExactAppModules
import MetalKit
import UIKit

/// Where a cover is, on a phone. Nobody can touch it.
final class Slip: ExactNativeView {
  var cover = "", round: CGFloat = 0, came = 0
  /// The heading that folds says when this cover isn't drawn, or is drawn somewhere else.
  var unseen = false, stand: Stand?
  /// Most of it is on the screen, with nothing pushed over it.
  var seen: Bool {
    guard let window, !unseen, bounds.width > 1 else { return false }
    let it = stand?.on ?? self, mine = it.convert(stand?.at ?? bounds, to: window)
    var up: UIView? = it, shown = mine.intersection(window.bounds)
    while let here = up {
      if here.isHidden || here.alpha < 0.01 { return false }
      // A bar that's folded away is still there, just cut off.
      if here.clipsToBounds { shown = shown.intersection(here.convert(here.bounds, to: window)) }
      up = here.superview
    }
    return shown.width * shown.height > mine.width * mine.height * 0.6
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    isUserInteractionEnabled = false
    isAccessibilityElement = false
    (unseen, stand) = (false, nil)
    if window != nil { Slips.came(self) }
  }
}

/// A picture of the screen as it was, with the book on it. A tap takes it away. On its way back there’s no picture, and the tap
/// goes to what’s underneath.
final class Table: UIView {
  static var calm: Bool { UIAccessibility.isReduceMotionEnabled || UIAccessibility.isVoiceOverRunning }
  let board = MTKView()
  let cover: String, back: Bool
  var pressed: () -> Void = {}

  init?(over view: UIView, cover: String, back: Bool, chip: MTLDevice) {
    guard let window = view.window else { return nil }
    let how = UIGraphicsImageRendererFormat.preferred()
    how.opaque = true
    let photo = back ? nil : UIGraphicsImageRenderer(bounds: window.bounds, format: how).image { _ in window.drawHierarchy(in: window.bounds, afterScreenUpdates: false) }
    (self.cover, self.back) = (cover, back)
    super.init(frame: window.bounds)
    layer.contents = photo?.cgImage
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
  func beside(_ slot: CGRect, of slip: Slip) -> SIMD4<Float> {
    var page: UIView = slip
    while let up = page.superview, up !== superview { page = up }
    let at = page.convert(CGPoint(x: slot.minX > 6 ? slot.minX - 4 : slot.maxX + 4, y: slot.midY), from: self)
    var dot = [UInt8](repeating: 0, count: 4)
    guard let space = CGColorSpace(name: CGColorSpace.sRGB), let sheet = CGContext(data: &dot, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return .zero }
    sheet.translateBy(x: -at.x, y: -at.y)
    page.layer.render(in: sheet)
    guard dot[3] > 230 else { return .zero }
    return SIMD4(Float(dot[0]) / 255, Float(dot[1]) / 255, Float(dot[2]) / 255, 1)
  }
  func leave() {
    isUserInteractionEnabled = false
    UIView.animate(withDuration: Move.cast.time) { self.alpha = 0 } completion: { _ in self.go() }
    // It goes even if its animation never says it ended.
    Task { try? await Task.sleep(for: .seconds(Move.cast.time + 0.2)); go() }
  }
  private func go() {
    board.isPaused = true
    removeFromSuperview()
  }
  /// What it was a picture of has changed shape.
  override func layoutSubviews() {
    super.layoutSubviews()
    if board.frame.size != bounds.size { pressed() }
  }
  override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    if back { pressed() }
    return !back && super.point(inside: point, with: event)
  }
  override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) { pressed() }
}

extension Strip {
  var there: Bool { slip.window != nil }
}
extension UIScrollView {
  /// The part of it that's on the screen, in its own places.
  var seen: CGRect { bounds }
  var ended: Bool { bounds.maxY >= contentSize.height + adjustedContentInset.bottom - 1 }
  /// How much bigger than it was laid out.
  var bigger: CGFloat { 1 }
  /// Somebody's fingers have it.
  var taken: Bool { isTracking || isDecelerating }
  /// No, once it's at an end.
  func slide(by y: CGFloat) -> Bool {
    let top = -adjustedContentInset.top, foot = max(top, contentSize.height + adjustedContentInset.bottom - bounds.height)
    let to = max(top, min(foot, contentOffset.y + y))
    guard to != contentOffset.y else { return abs(y) < 0.5 }
    contentOffset.y = to
    return true
  }
  /// What's on it now. Nothing is drawn where there's nothing.
  func drawn() -> CGImage? {
    guard bounds.width >= 1, bounds.height >= 1 else { return nil }
    let how = UIGraphicsImageRendererFormat.preferred()
    how.opaque = false
    return UIGraphicsImageRenderer(size: bounds.size, format: how).image { _ in drawHierarchy(in: CGRect(origin: .zero, size: bounds.size), afterScreenUpdates: false) }.cgImage
  }
}
