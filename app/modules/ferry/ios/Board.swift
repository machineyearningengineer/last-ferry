import ExactAppModules
import MetalKit
import UIKit

/// Somewhere to draw, on a phone. Nobody can touch it.
class Board: ExactNativeView {
  let screen = MTKView()
  private let bump = UIImpactFeedbackGenerator(style: .soft)
  /// Somebody has asked for less movement.
  var calm: Bool { UIAccessibility.isReduceMotionEnabled }
  /// How much the clock and camera take from the wider side.
  var sides: CGFloat { max(window?.safeAreaInsets.left ?? 0, window?.safeAreaInsets.right ?? 0) }

  override init(frame: CGRect) {
    super.init(frame: frame)
    backgroundColor = UIColor(red: 0.024, green: 0.051, blue: 0.059, alpha: 1)
    isUserInteractionEnabled = false
    isAccessibilityElement = false
    addSubview(screen)
  }
  required init?(coder: NSCoder) { nil }
  func knock(_ strength: CGFloat) { bump.impactOccurred(intensity: strength) }
  /// Only a Mac has a desktop to sail in from.
  func embark() -> Bool { false }
  /// It has a new size.
  func laid() {}
  /// It was put on the screen, or taken off.
  func moved() {}
  override func layoutSubviews() {
    super.layoutSubviews()
    screen.frame = bounds
    laid()
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    moved()
  }
}
