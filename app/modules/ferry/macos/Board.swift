import AppKit
import ExactAppModules
import MetalKit

/// Somewhere to draw, on a Mac. Nobody can click it.
class Board: ExactNativeView {
  let screen = MTKView()
  /// Somebody has asked for less movement.
  var calm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
  /// Nothing on a Mac takes room from the sides.
  let sides: CGFloat = 0

  override init(frame: CGRect) {
    super.init(frame: frame)
    wantsLayer = true
    layer?.backgroundColor = Shade.deep.cg()
    setAccessibilityElement(false)
    addSubview(screen)
  }
  required init?(coder: NSCoder) { nil }
  /// A phone taps your hand here. A Mac has nothing like it.
  func knock(_ strength: CGFloat) {}
  /// The first time, it sails in from your desktop.
  func embark() -> Bool { (self as? Water).map(Opening.begin) ?? false }
  /// It has a new size.
  func laid() {}
  /// It was put on the screen, or taken off.
  func moved() {}
  override func layout() {
    super.layout()
    screen.frame = bounds
    laid()
  }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    moved()
  }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
}
