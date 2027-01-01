import AppKit

/// The route under a page, on a Mac: a pointer, or VoiceOver. It never takes the keys, so after a click the arrows still turn
/// pages. `Dial` hears them once Tab has reached it.
final class HelmView: NSView {
  let helm = Helm()
  private var pale = "pale", lamp = "lamp", told = ""
  /// What's drawn over it wants the same paint, and to know whether anybody can see it.
  var painted: (_ dark: Bool, _ scale: CGFloat) -> Void = { _, _ in }
  var seen: (Bool) -> Void = { _ in } { didSet { seen(window != nil) } }
  /// The window, as measured here.
  var across: CGRect? { window?.contentView.map { convert($0.bounds, from: $0) } }

  override init(frame: CGRect) {
    super.init(frame: frame)
    wantsLayer = true
    layer?.addSublayer(helm.root)
    setAccessibilityElement(true)
    setAccessibilityRole(.slider)
    setAccessibilityLabel("Page")
    setAccessibilityIdentifier("slider")
    setAccessibilityOrientation(.horizontal)
    helm.calm = { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    helm.rested = { [weak self] in
      guard let self else { return }
      if told != helm.says { NSAccessibility.post(element: self, notification: .valueChanged) }
      told = helm.says
    }
  }
  required init?(coder: NSCoder) { nil }
  override var isFlipped: Bool { true }

  func show(_ place: Helm.Place, pale: String, lamp: String) {
    (self.pale, self.lamp) = (pale, lamp)
    paint()
    helm.show(place)
  }
  private func paint() {
    let dark = effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
    helm.paint(pale: Paint.read(pale, dark: dark), lamp: Paint.read(lamp, dark: dark), scale: window?.backingScaleFactor ?? 2)
    painted(dark, window?.backingScaleFactor ?? 2)
  }
  override func layout() {
    super.layout()
    helm.fit(bounds.size)
  }
  override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); paint() }
  override func viewDidChangeBackingProperties() { super.viewDidChangeBackingProperties(); paint() }
  override func viewWillMove(toWindow new: NSWindow?) {
    super.viewWillMove(toWindow: new)
    if new == nil {
      helm.hover(nil)
      helm.cancel(gone: true)
    }
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    seen(window != nil)
  }

  override var mouseDownCanMoveWindow: Bool { false }
  private func x(_ event: NSEvent) -> CGFloat { convert(event.locationInWindow, from: nil).x }
  override func updateTrackingAreas() {
    super.updateTrackingAreas()
    trackingAreas.forEach(removeTrackingArea)
    addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self))
  }
  override func mouseMoved(with event: NSEvent) { helm.hover(x(event)) }
  override func mouseExited(with event: NSEvent) { helm.hover(nil) }
  override func mouseDown(with event: NSEvent) {
    helm.hover(nil)
    helm.press(x(event), reach: Helm.knob / 2)
  }
  override func mouseDragged(with event: NSEvent) { helm.move(x(event)) }
  override func mouseUp(with event: NSEvent) {
    helm.move(x(event))
    helm.release()
  }

  /// Exact stops clicks getting here while a menu is open, and doesn't say so. VoiceOver has to be stopped as well.
  private var behind: Bool {
    guard let holder = superview, let outer = holder.superview else { return false }
    return holder.hitTest(holder.convert(CGPoint(x: frame.midX, y: frame.midY), to: outer)) == nil
  }
  override func isAccessibilityEnabled() -> Bool { helm.works && !behind }
  override func accessibilityValue() -> Any? { NSNumber(value: helm.stop) }
  override func setAccessibilityValue(_ value: Any?) {
    if let page = (value as? NSNumber)?.doubleValue ?? (value as? String).flatMap(Double.init), page.isFinite, abs(page) < 1e6 { helm.jump(to: Int(page.rounded())) }
  }
  override func accessibilityValueDescription() -> String? { helm.says }
  override func accessibilityMinValue() -> Any? { NSNumber(value: 1) }
  override func accessibilityMaxValue() -> Any? { NSNumber(value: helm.place.total) }
  override func accessibilityPerformIncrement() -> Bool { helm.step(1) }
  override func accessibilityPerformDecrement() -> Bool { helm.step(-1) }
}
