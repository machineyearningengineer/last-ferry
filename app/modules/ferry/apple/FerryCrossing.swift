import ExactAppModules
import QuartzCore

#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// The ferry at the end of a chapter. It's as tall as the way to the next stop, and your scrolling sails it from one to the other.
final class FerryCrossing: LocalFerry_FerryCrossing {
  private let way = Waterway()
  override var view: ExactNativeView { way }
  override func update(_ props: Props) {
    (way.boat.ink, way.boat.lamp) = (props.ink, props.lamp)
    way.boat.paint()
    (way.sails, way.joined) = (props.sails && !props.calm, props.joined)
    way.follow()
  }
}

final class Waterway: ExactNativeView {
  let boat = Ferryboat()
  var sails = false, joined = false
  /// Whether the next chapter was there when this came onto the screen. One that comes while you look doesn't move the ferry.
  private var berth: Bool?
  private weak var page: Scroller?

  #if os(macOS)
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func viewDidMoveToWindow() {
      super.viewDidMoveToWindow()
      setAccessibilityElement(false)
      moved()
    }
    override func layout() { super.layout(); follow() }
    private func watch(_ page: Scroller?) {
      NotificationCenter.default.removeObserver(self)
      guard let page else { return }
      NotificationCenter.default.addObserver(self, selector: #selector(slid), name: NSView.boundsDidChangeNotification, object: page.contentView)
    }
    @objc private func slid() { follow() }
  #else
    private var watching: NSKeyValueObservation?
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
    override func didMoveToWindow() { super.didMoveToWindow(); moved() }
    override func layoutSubviews() { super.layoutSubviews(); follow() }
    private func watch(_ page: Scroller?) {
      watching = page?.observe(\.contentOffset) { [weak self] _, _ in MainActor.assumeIsolated { self?.follow() } }
    }
  #endif

  /// A row is used again for another stop, perhaps in another list.
  private func moved() {
    if boat.superview == nil { addSubview(boat) }
    berth = nil
    page = window == nil ? nil : sequence(first: superview, next: { $0?.superview }).lazy.compactMap { $0 as? Scroller }.first
    watch(page)
    follow()
  }
  func follow() {
    guard bounds.height > Sail.size else { return }
    var part: CGFloat = 0
    if let page {
      let seen = page.seen, at = convert(bounds, to: page).offsetBy(dx: 0, dy: -seen.minY)
      if at.maxY < 0 || at.minY > seen.height { berth = nil } else if berth == nil { berth = joined }
      if sails { part = Sail.part(start: at.minY, way: bounds.height - Sail.size, tall: seen.height, joined: berth ?? joined) }
    }
    let to = CGRect(x: (bounds.width - Sail.size) / 2, y: (bounds.height - Sail.size) * part, width: Sail.size, height: Sail.size)
    if boat.frame != to { boat.frame = to }
  }
}

/// Where a page meets the stop beside it. It's drawn once for each width, and nothing about it changes as you scroll.
final class PageEdge: LocalFerry_PageEdge {
  private let edge = EdgeView()
  override var view: ExactNativeView { edge }
  override func update(_ props: Props) {
    (edge.foot, edge.shade) = (props.foot, props.shade)
    edge.draw()
  }
}

final class EdgeView: ExactNativeView {
  var foot = true, shade = ""
  private let fade = CAGradientLayer(), print = CALayer()
  private var drawn = ""
  #if os(macOS)
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    private var home: CALayer? { wantsLayer = true; return layer }
    private var dark: Bool { effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); setAccessibilityElement(false) }
    override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); draw() }
    override func layout() { super.layout(); draw() }
  #else
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool { false }
    private var home: CALayer? { layer }
    private var dark: Bool { traitCollection.userInterfaceStyle == .dark }
    override func layoutSubviews() { super.layoutSubviews(); draw() }
  #endif

  func draw() {
    let wide = Int((bounds.width / Grain.square).rounded(.up)), now = "\(wide) \(bounds.height) \(foot) \(shade) \(dark)"
    guard wide > 0, now != drawn, let home else { return }
    drawn = now
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    defer { CATransaction.commit() }
    home.masksToBounds = true
    let ink = Paint.read(shade, dark: dark)
    if ProcessInfo.processInfo.environment["EDGE"] == "fade" {
      if fade.superlayer == nil { home.addSublayer(fade) }
      fade.frame = bounds
      fade.colors = (0...8).map { ink.copy(alpha: { $0 * $0 * (3 - 2 * $0) }(CGFloat($0) / 8)) as Any }
      (fade.startPoint, fade.endPoint) = (CGPoint(x: 0, y: foot ? 0 : 1), CGPoint(x: 0, y: foot ? 1 : 0))
      return
    }
    if print.superlayer == nil { home.addSublayer(print) }
    (print.magnificationFilter, print.contentsGravity) = (.nearest, .resize)
    print.frame = CGRect(x: 0, y: 0, width: CGFloat(wide) * Grain.square, height: CGFloat(Grain.deep) * Grain.square)
    guard let space = CGColorSpace(name: CGColorSpace.sRGB),
      let sheet = CGContext(data: nil, width: wide, height: Grain.deep, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { return }
    sheet.setFillColor(ink)
    for down in 0..<Grain.deep {
      for across in 0..<wide where Grain.on(across, down) { sheet.fill(CGRect(x: across, y: foot ? Grain.deep - 1 - down : down, width: 1, height: 1)) }
    }
    print.contents = sheet.makeImage()
  }
}
