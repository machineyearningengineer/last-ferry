import AppKit

/// The scroll bar of a strip, on a Mac. It shows while the strip moves or the pointer is beside it, and a click or a drag
/// anywhere beside it goes there. The route under the page is the one VoiceOver and the keys use.
final class ShoreView: NSView {
  let shore = Shore()
  var list = "", share: CGFloat = 1
  var shapes: [CGFloat] = [] { didSet { measure() } }
  /// The controls are up. They have a route of their own, so this waits until you reach for it.
  var up = false { didSet { if up != oldValue { settle() } } }
  private var paints = ("", "", ""), near = false, going = false, out: Task<Void, Never>?
  private weak var pages: NSScrollView?
  private nonisolated(unsafe) var heard: (any NSObjectProtocol)?

  override init(frame: CGRect) {
    super.init(frame: frame)
    Self.all.add(self)
    wantsLayer = true
    layer?.addSublayer(shore.root)
    setAccessibilityElement(false)
    shore.calm = { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    shore.caught = { NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now) }
  }
  required init?(coder: NSCoder) { nil }
  deinit { heard.map(NotificationCenter.default.removeObserver) }
  override var isFlipped: Bool { true }

  func show(pale: String, night: String, font: String) {
    paints = (pale, night, font)
    paint()
    find()
  }
  private func paint() {
    let dark = effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
    shore.paint(.init(pale: Paint.read(paints.0, dark: dark), night: Paint.read(paints.1, dark: dark), font: SpinePainter.face(paints.2, 15, bold: true) as CTFont, scale: window?.backingScaleFactor ?? 2))
  }
  override func layout() {
    super.layout()
    shore.fit(bounds.size)
    find()
  }
  override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); paint() }
  override func viewDidChangeBackingProperties() { super.viewDidChangeBackingProperties(); paint() }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    if window == nil { shore.release() } else { find() }
  }

  private func find() {
    if pages == nil || pages?.window !== window, window != nil, let found = list(list) {
      heard.map(NotificationCenter.default.removeObserver)
      pages = found
      found.contentView.postsBoundsChangedNotifications = true
      heard = NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification, object: found.contentView, queue: nil) { [weak self] _ in
        MainActor.assumeIsolated { self?.moved() }
      }
    }
    measure()
  }
  private func measure() {
    guard let pages else { return }
    let wide = pages.contentView.bounds.width * share
    shore.fit(pages: shapes.map { $0 * wide }, room: pages.contentView.bounds.height)
    tell()
  }
  private func tell() { if let span = pages?.span { Helm.saw(span, of: list) } }
  private func trace() { if shore.shown, let pages, let place = pages.place { shore.follow(place) } }
  private func moved() {
    going = true
    tell()
    settle()
    leave(after: 0.9)
  }
  /// It goes a moment after you do, so crossing its edge doesn't make it flicker.
  private func leave(after wait: Double) {
    out?.cancel()
    out = Task { [weak self] in
      try? await Task.sleep(for: .seconds(wait))
      guard !Task.isCancelled, let self else { return }
      going = false
      settle()
    }
  }
  private func settle() {
    shore.show(near || shore.holding || going && !up)
    shore.reach(near || shore.holding)
    trace()
  }

  override func updateTrackingAreas() {
    super.updateTrackingAreas()
    trackingAreas.forEach(removeTrackingArea)
    addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self))
  }
  override func mouseEntered(with event: NSEvent) { near = true; settle() }
  override func mouseExited(with event: NSEvent) { near = false; going = true; settle(); leave(after: 0.6) }

  /// The one you'd take here. The last few points are the window's own edge. Presses go through it to the page, so `Haul`, which
  /// hears them first, asks.
  static func under(_ event: NSEvent, list: String) -> ShoreView? {
    all.allObjects.first { side in
      let at = side.convert(event.locationInWindow, from: nil)
      return side.list == list && side.window != nil && side.window === event.window && side.shore.shown && side.shore.works
        && side.bounds.contains(at) && (Shore.line - 14...Shore.line + 6).contains(at.x)
    }
  }
  private static let all = NSHashTable<ShoreView>.weakObjects()
  func press(_ event: NSEvent) { shore.press(convert(event.locationInWindow, from: nil).y) }
  func pull(_ event: NSEvent) { shore.move(convert(event.locationInWindow, from: nil).y) }
  func free() { shore.release(); settle() }
}
