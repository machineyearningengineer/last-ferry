import ExactAppModules
import QuartzCore

#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// The ferry on a shelf with nothing on it. It hops as it comes in and each time you tap it: it crouches, jumps, lands before
/// its cargo does, and only just catches the lamp. It's the hop from our front page, and `cargo gate` keeps the two alike.
/// It's drawn here because a screen can't squash anything yet.
final class HoppingBoat: LocalFerry_HoppingBoat {
  private let boat = Ferryboat()
  override var view: ExactNativeView { boat }
  override func update(_ props: Props) {
    (boat.ink, boat.lamp) = (props.ink, props.lamp)
    boat.paint()
    boat.hop(props.hops, calm: props.calm)
  }
}

/// In the logo's own units, where the ferry is 64 wide. Each step is when, across, up or down, turn, wide, tall.
private nonisolated enum Hop {
  static let hull: [[Double]] = [[0, 0, 0, 0, 1, 1], [0.1, 0, 0, 0, 1.1, 0.74], [0.15, 0, 0, 0, 1.1, 0.74], [0.29, 0, -17, -2, 0.95, 1.08], [0.41, 0, 0, 0, 1, 1], [0.45, 0, 0, 0, 1.12, 0.72], [0.51, 0, 0, 0, 1, 1.04], [0.6, 6, 0, 3, 1, 1], [0.66, 8, 2, 9, 1.05, 0.9], [0.76, 3, 0, -4, 1, 1], [0.86, -1, 0, 2, 1, 1], [1, 0, 0, 0, 1, 1]]
  static let crate: [[Double]] = [[0, 0, 0, 0, 1, 1], [0.1, 0, 5, 0, 1.03, 0.95], [0.15, 0, 5, 0, 1.03, 0.95], [0.29, 0, -18, -3, 1, 1], [0.37, -1, -21, -6, 1, 1], [0.48, 0, 5, 0, 1.06, 0.9], [0.54, 0, -2, 1, 1, 1], [0.6, 5, 0, 3, 1, 1], [0.66, 7, 1, 7, 1, 1], [0.76, 3, 0, -4, 1, 1], [0.86, -1, 0, 2, 1, 1], [1, 0, 0, 0, 1, 1]]
  static let lamp: [[Double]] = [[0, 0, 0, 0, 1, 1], [0.1, 0, 5, 0, 1.03, 0.95], [0.15, 0, 5, 0, 1.03, 0.95], [0.29, 1, -20, 6, 1, 1], [0.4, 5, -29, 17, 1, 1], [0.5, 10, -19, 28, 1, 1], [0.6, 14, -4, 33, 1, 1], [0.66, 14, 3, 24, 1.05, 0.9], [0.76, 5, -3, -7, 1, 1], [0.86, -1, 0, 3, 1, 1], [1, 0, 0, 0, 1, 1]]
  static let time = 1.7
}

final class Ferryboat: ExactNativeView {
  var ink = "ink", lamp = "lamp"
  private struct Part { let layer = CAShapeLayer(), points: [(CGFloat, CGFloat)], feet: (CGFloat, CGFloat), steps: [[Double]] }
  private let parts = [
    Part(points: [(3, 40), (61, 40), (51, 58), (13, 58)], feet: (32, 58), steps: Hop.hull),
    Part(points: [(10, 6), (36, 6), (31.5, 34), (10, 34)], feet: (21, 34), steps: Hop.crate),
    Part(points: [(42, 6), (54, 6), (54, 34), (37.5, 34)], feet: (46, 34), steps: Hop.lamp),
  ]
  private var hops: Double?, size: CGFloat = 0

  #if os(macOS)
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    private var home: CALayer? { wantsLayer = true; return layer }
    private var dark: Bool { effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua }
    override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); paint() }
    override func layout() { super.layout(); place() }
  #else
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool { false }
    private var home: CALayer? { layer }
    private var dark: Bool { traitCollection.userInterfaceStyle == .dark }
    override func didMoveToWindow() {
      super.didMoveToWindow()
      registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (boat: Ferryboat, _: UITraitCollection) in boat.paint() }
      paint()
    }
    override func layoutSubviews() { super.layoutSubviews(); place() }
  #endif

  func paint() {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for (i, part) in parts.enumerated() { part.layer.fillColor = Paint.read(i == 2 ? lamp : ink, dark: dark) }
    CATransaction.commit()
  }

  private func place() {
    guard bounds.width > 0, bounds.width != size, let home else { return }
    size = bounds.width
    let one = size / 64
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for part in parts {
      if part.layer.superlayer == nil { home.addSublayer(part.layer) }
      part.layer.bounds = CGRect(x: 0, y: 0, width: size, height: size)
      part.layer.anchorPoint = CGPoint(x: part.feet.0 / 64, y: part.feet.1 / 64)
      part.layer.position = CGPoint(x: part.feet.0 * one, y: part.feet.1 * one)
      let line = CGMutablePath()
      line.addLines(between: part.points.map { CGPoint(x: $0.0 * one, y: $0.1 * one) })
      line.closeSubpath()
      part.layer.path = line
    }
    CATransaction.commit()
    if waiting { play(after: Move.dock.time) }
  }

  /// It waits for the page it's on to come to rest.
  private var waiting = false
  func hop(_ times: Double, calm: Bool) {
    defer { hops = times }
    if hops == times { return }
    if calm { return waiting = false }
    if hops == nil && size == 0 { return waiting = true }
    play(after: hops == nil ? Move.dock.time : 0)
  }

  private func play(after wait: Double) {
    waiting = false
    let one = Double(size / 64), turn = Double.pi / 180
    for (i, part) in parts.enumerated() {
      let go = CAKeyframeAnimation(keyPath: "transform")
      go.values = part.steps.map { s in
        let there = CATransform3DMakeTranslation(s[1] * one, s[2] * one, 0)
        return NSValue(caTransform3D: CATransform3DScale(CATransform3DRotate(there, s[3] * turn, 0, 0, 1), s[4], s[5], 1))
      }
      go.keyTimes = part.steps.map { NSNumber(value: $0[0]) }
      go.timingFunctions = part.steps.dropLast().map { s in
        s[0] == 0.15 ? Move.dock.curve : s[0] == 0.29 && i == 0 ? Move.cast.curve : Move.cross.curve
      }
      (go.duration, go.beginTime, go.fillMode) = (Hop.time, part.layer.convertTime(CACurrentMediaTime(), from: nil) + wait, .backwards)
      part.layer.add(go, forKey: "hop")
    }
  }
}
