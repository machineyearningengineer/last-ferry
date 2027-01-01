import UIKit

/// The route under a page, on a phone: a finger, or VoiceOver.
final class HelmView: UIControl {
  let helm = Helm()
  private var pale = "pale", lamp = "lamp"
  /// What's drawn over it wants the same paint, and to know whether anybody can see it.
  var painted: (_ dark: Bool, _ scale: CGFloat) -> Void = { _, _ in }
  var seen: (Bool) -> Void = { _ in } { didSet { seen(window != nil) } }
  /// The window, as measured here.
  var across: CGRect? { window.map { convert($0.bounds, from: $0) } }

  override init(frame: CGRect) {
    super.init(frame: frame)
    layer.addSublayer(helm.root)
    isAccessibilityElement = true
    accessibilityLabel = "Page"
    accessibilityIdentifier = "slider"
    helm.calm = { UIAccessibility.isReduceMotionEnabled }
    registerForTraitChanges([UITraitUserInterfaceStyle.self, UITraitDisplayScale.self]) { (view: HelmView, _: UITraitCollection) in view.paint() }
  }
  required init?(coder: NSCoder) { nil }

  func show(_ place: Helm.Place, pale: String, lamp: String) {
    (self.pale, self.lamp) = (pale, lamp)
    paint()
    helm.show(place)
    isEnabled = helm.works
  }
  private func paint() {
    let dark = traitCollection.userInterfaceStyle == .dark
    helm.paint(pale: Paint.read(pale, dark: dark), lamp: Paint.read(lamp, dark: dark), scale: max(1, traitCollection.displayScale))
    painted(dark, max(1, traitCollection.displayScale))
  }
  override func layoutSubviews() {
    super.layoutSubviews()
    helm.fit(bounds.size)
  }
  override func willMove(toWindow new: UIWindow?) {
    super.willMove(toWindow: new)
    if new == nil { helm.cancel(gone: true) }
  }

  override func didMoveToWindow() {
    super.didMoveToWindow()
    seen(window != nil)
  }

  override func beginTracking(_ touch: UITouch, with event: UIEvent?) -> Bool {
    // A thumb is wider than the handle.
    helm.press(touch.location(in: self).x, reach: Helm.knob)
    return helm.holding
  }
  override func continueTracking(_ touch: UITouch, with event: UIEvent?) -> Bool {
    helm.move(touch.location(in: self).x)
    return helm.holding
  }
  override func endTracking(_ touch: UITouch?, with event: UIEvent?) {
    if let touch { helm.move(touch.location(in: self).x) }
    helm.release()
  }
  override func cancelTracking(with event: UIEvent?) { helm.cancel() }
  /// Swiping back, or pulling a sheet, doesn't begin on the handle.
  override func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool { !(gesture is UIPanGestureRecognizer) }

  override var accessibilityTraits: UIAccessibilityTraits {
    get { helm.works ? .adjustable : [.adjustable, .notEnabled] }
    set {}
  }
  override var accessibilityValue: String? {
    get { helm.says }
    set {}
  }
  override func accessibilityIncrement() { helm.step(1) }
  override func accessibilityDecrement() { helm.step(-1) }
}
