import AppKit
import QuartzCore

/// Ferry opens once, from nothing, into what you left. The window waits out of sight until the shelf or your page is really in
/// it and it's the size it's going to be. Then it fills out from the middle in one move. Starting is never slower for it: if
/// something takes too long, the window opens with whatever is there.
@MainActor final class Curtain {
  static let shared = Curtain()
  /// The longest anybody waits for a window, and for the picture of a page once the rest is ready, in seconds.
  private static let most = 0.9, page = 0.4
  private enum Stage { case waiting, hung, done }
  private var stage = Stage.waiting
  private weak var window: NSWindow?
  /// A page has been drawn.
  var drawn = false
  /// What's waiting for the window.
  var opened: () -> Void = {}
  /// The window is there, but nobody can see it yet.
  var closed: Bool { stage == .hung }

  /// Only for the first window, and only when somebody is there to see it.
  func hang(_ window: NSWindow) {
    guard stage == .waiting else { return }
    let asked = ProcessInfo.processInfo.arguments
    guard !asked.contains("--exact-background"), !asked.contains("--exact-probe"), !window.styleMask.contains(.fullScreen), !window.isVisible else { return stage = .done }
    (stage, self.window) = (.hung, window)
    (window.animationBehavior, window.alphaValue) = (.none, 0)
    Task {
      try? await Task.sleep(for: .seconds(Self.most))
      open()
    }
  }
  /// The first start has its own way in, and it has the window from here.
  func leave() { (stage, window) = (.done, nil) }
  func open(reading: Bool) async {
    let until = CACurrentMediaTime() + Self.page
    while closed, reading, !drawn, CACurrentMediaTime() < until { try? await Task.sleep(for: .milliseconds(8)) }
    open()
  }
  private func open() {
    guard closed else { return }
    stage = .done
    guard let window else { return }
    window.animationBehavior = .default
    guard let all = window.contentView?.superview, let layer = all.layer, window.isVisible, !window.isMiniaturized, !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else {
      window.alphaValue = 1
      return opened()
    }
    // Everything is laid out and drawn before the first frame, so nothing but the shape moves.
    all.layoutSubtreeIfNeeded()
    let (solid, paper, shadow) = (window.isOpaque, window.backgroundColor, window.hasShadow)
    (window.isOpaque, window.backgroundColor, window.hasShadow) = (false, .clear, false)
    let mask = CAShapeLayer(), box = layer.bounds
    mask.frame = box
    mask.path = Self.shape(box, 1)
    layer.mask = mask
    CATransaction.begin()
    CATransaction.setCompletionBlock { [weak window] in
      MainActor.assumeIsolated {
        layer.mask = nil
        guard let window else { return }
        (window.isOpaque, window.backgroundColor, window.hasShadow) = (solid, paper, shadow)
        window.invalidateShadow()
      }
    }
    let fill = CABasicAnimation(keyPath: "path")
    (fill.fromValue, fill.toValue) = (Self.shape(box, 0), mask.path)
    (fill.duration, fill.timingFunction) = (Self.time, Move.dock.curve)
    mask.add(fill, forKey: "fill")
    let light = CABasicAnimation(keyPath: "opacity")
    (light.fromValue, light.toValue, light.duration) = (0, 1, Move.give.time)
    mask.add(light, forKey: "light")
    CATransaction.commit()
    CATransaction.flush()
    window.alphaValue = 1
    opened()
  }
  /// A whole window is a long way to go from nothing, so it takes a little longer than a sheet does.
  static let time = Move.dock.time * 1.25
  /// From a short line in the middle, like the one a sheet is pulled by, to all of it.
  static func shape(_ box: CGRect, _ part: CGFloat) -> CGPath {
    let from = CGSize(width: min(box.width, 96), height: 6)
    let size = CGSize(width: from.width + (box.width - from.width) * part, height: from.height + (box.height - from.height) * part)
    let round = 3 + 11 * part
    return CGPath(roundedRect: CGRect(x: box.midX - size.width / 2, y: box.midY - size.height / 2, width: size.width, height: size.height), cornerWidth: min(round, size.width / 2), cornerHeight: min(round, size.height / 2), transform: nil)
  }
}
