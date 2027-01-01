import ExactAppModules
import QuartzCore

#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// The ferry at the end of a chapter. It's as tall as the way to the next stop, and your scrolling sails it from one to the
/// other, with the light. The pool of light round it is on the water, which is behind the words.
final class FerryCrossing: LocalFerry_FerryCrossing {
  private let way = Waterway()
  override var view: ExactNativeView { way }
  override func update(_ props: Props) {
    way.show(ink: props.ink, lamp: props.lamp, lit: props.lit, sails: props.sails, joined: props.joined, calm: props.calm)
  }
}

/// A view that's only looked at. It never takes a press, and it's drawn again when it's another size or another time of day.
class Still: ExactNativeView {
  func draw() {}
  #if os(macOS)
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    var home: CALayer? { wantsLayer = true; return layer }
    var dark: Bool { effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); setAccessibilityElement(false); moved() }
    override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); draw() }
    override func layout() { super.layout(); draw() }
  #else
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool { false }
    var home: CALayer? { layer }
    var dark: Bool { traitCollection.userInterfaceStyle == .dark }
    private var told = false
    override func didMoveToWindow() {
      super.didMoveToWindow()
      if !told { registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (view: Still, _: UITraitCollection) in view.draw() } }
      told = true
      moved()
    }
    override func layoutSubviews() { super.layoutSubviews(); draw() }
  #endif
  func moved() {}
  /// Nothing in it moves by itself.
  func still(_ work: () -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    work()
    CATransaction.commit()
  }
}

final class Waterway: Still {
  private let boat = Ferryboat()
  private var ink = "ink", lamp = "lamp", lit = false, sails = false, joined = false, calm = false
  /// Whether the next chapter was there when this came onto the screen. One that comes while you look doesn't move the ferry.
  private var berth: Bool?
  private weak var page: Scroller?
  private weak var water: Shallows?
  private var trip = Crossing()
  /// The line behind it, the light on that line, and the light in each stop. The rings are only there as the light leaves or arrives.
  private let wake = CALayer(), lights = CALayer(), tail = CAGradientLayer(), gone = CALayer(), ahead = CALayer()
  private let rings = [CAShapeLayer(), CAShapeLayer()]
  private static let long: CGFloat = 84

  func show(ink: String, lamp: String, lit: Bool, sails: Bool, joined: Bool, calm: Bool) {
    // The Mac's own Reduce Motion doesn't reach the screens, so it's asked for here.
    #if os(macOS)
      let calm = calm || NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    #endif
    if (lit, sails, calm) != (self.lit, self.sails, self.calm) { trip.forget() }
    (self.ink, self.lamp, self.lit, self.sails, self.joined, self.calm) = (ink, lamp, lit, sails, joined, calm)
    (boat.ink, boat.lamp) = (ink, lit ? lamp : ink)
    boat.paint()
    draw()
  }

  override func draw() {
    guard let home else { return }
    still {
      if boat.superview == nil {
        home.addSublayer(wake)
        home.addSublayer(lights)
        for one in [tail, gone, ahead] + rings { lights.addSublayer(one) }
        addSubview(boat)
        // The stops are 20 wide with a line round them, and the light is inside it.
        for one in [gone, ahead] { (one.bounds, one.cornerRadius) = (CGRect(x: 0, y: 0, width: 16, height: 16), 8) }
        for ring in rings {
          ring.bounds = CGRect(x: 0, y: 0, width: 36, height: 36)
          ring.path = CGPath(ellipseIn: ring.bounds.insetBy(dx: 1, dy: 1), transform: nil)
          (ring.fillColor, ring.lineWidth, ring.opacity) = (nil, 2, 0)
        }
      }
      let light = Paint.read(lamp, dark: dark)
      wake.backgroundColor = Paint.read(ink, dark: dark)
      (gone.backgroundColor, ahead.backgroundColor) = (light, light)
      for ring in rings { ring.strokeColor = light }
      tail.colors = [Shade.ember.cg(dark: dark).copy(alpha: 0) ?? light, Shade.flame.cg(dark: dark), light]
      lights.isHidden = !lit
    }
    follow()
  }

  // MARK: where it is

  /// What tells it that the page moved. A row can also be put somewhere else with nobody scrolling.
  private var watching: [NSKeyValueObservation] = []
  private func watch() {
    #if os(macOS)
      NotificationCenter.default.removeObserver(self)
      guard let page else { return }
      NotificationCenter.default.addObserver(self, selector: #selector(slid), name: NSView.boundsDidChangeNotification, object: page.contentView)
      for above in sequence(first: superview, next: { $0?.superview }).prefix(while: { $0 !== page.contentView }) {
        above?.postsFrameChangedNotifications = true
        NotificationCenter.default.addObserver(self, selector: #selector(slid), name: NSView.frameDidChangeNotification, object: above)
      }
    #else
      watching = []
      guard let page else { return }
      let moved: @Sendable () -> Void = { [weak self] in MainActor.assumeIsolated { self?.follow() } }
      watching = [page.observe(\.contentOffset) { _, _ in moved() }]
      for above in sequence(first: superview, next: { $0?.superview }).prefix(while: { $0 !== page }) {
        if let layer = above?.layer { watching.append(layer.observe(\.position) { _, _ in moved() }) }
      }
    #endif
  }
  #if os(macOS)
    @objc private func slid() { follow() }
  #endif

  /// A row is used again for another stop, perhaps in another list.
  override func moved() {
    berth = nil
    trip.forget()
    page = window == nil ? nil : sequence(first: superview, next: { $0?.superview }).lazy.compactMap { $0 as? Scroller }.first
    // The nearest water is this stop's own.
    water = page == nil ? nil : sequence(first: superview, next: { $0?.superview }).prefix { $0 !== page }.lazy.compactMap { $0.flatMap { Self.water(in: $0, 2) } }.first
    watch()
    draw()
  }
  private static func water(in view: ExactNativeView, _ deep: Int) -> Shallows? {
    view as? Shallows ?? (deep == 0 ? nil : view.subviews.lazy.compactMap { water(in: $0, deep - 1) }.first)
  }

  private func follow() {
    guard bounds.height > Sail.size else { return }
    var part: CGFloat = 0, gathered: CGFloat = 1
    if let page {
      let seen = page.seen, at = convert(bounds, to: page).offsetBy(dx: 0, dy: -seen.minY)
      if at.maxY < 0 || at.minY > seen.height { (berth, trip) = (nil, Crossing()) } else if berth == nil { berth = joined }
      if sails && !calm {
        part = Sail.part(start: at.minY, way: bounds.height - Sail.size, tall: seen.height, joined: berth ?? joined)
        gathered = Sail.gathered(start: at.minY, tall: seen.height)
      }
    }
    let middle = bounds.width / 2, top = (bounds.height - Sail.size) * part, light = Crossing.light(part)
    let to = CGRect(x: middle - Sail.size / 2, y: top, width: Sail.size, height: Sail.size)
    still {
      if boat.frame != to { boat.frame = to }
      // The stops are 16 above this and 16 below it, and the line goes from the edge of the one to the ferry.
      wake.frame = CGRect(x: middle - 1, y: -6, width: 2, height: part == 0 ? 0 : top + 18 + light.next * 30)
      let from = max(-6, top + 12 - Self.long)
      tail.frame = CGRect(x: middle - 1, y: from, width: 2, height: top + 12 - from)
      (gone.position, ahead.position) = (CGPoint(x: middle, y: -16), CGPoint(x: middle, y: bounds.height + 16))
      (rings[0].position, rings[1].position) = (gone.position, ahead.position)
      (tail.opacity, gone.opacity) = (Float(light.tail), Float(light.last * gathered))
      ahead.opacity = Float(min(1, light.next * 2))
      ahead.transform = CATransform3DMakeScale(max(light.next, 0.01), max(light.next, 0.01), 1)
    }
    if let water {
      let at = convert(CGPoint(x: middle, y: 0), to: water), foot = at.y + bounds.height
      water.words = at.y - 38...(sails ? foot + 48 : foot - 42)
      water.pool(at: CGPoint(x: at.x, y: at.y + top + Sail.size / 2), lit ? gathered : 0)
    }
    if let ring = trip.ring(part), lit, sails, !calm, page != nil { show(ring) }
  }

  /// Once, as the light goes or comes.
  private func show(_ ring: Crossing.Ring) {
    let move = ring.arrives ? Move.dock : .cast
    let grow = CABasicAnimation(keyPath: "transform.scale"), fade = CABasicAnimation(keyPath: "opacity")
    (grow.fromValue, grow.toValue, fade.fromValue, fade.toValue) = (0.6, 2, 1, 0)
    let both = CAAnimationGroup()
    // It goes further than most things do, so it takes longer.
    (both.animations, both.duration, both.timingFunction) = ([grow, fade], move.time * 2.5, move.curve)
    rings[ring.stop == .last ? 0 : 1].add(both, forKey: "ring")
  }
}
