import UIKit

/// The scroll bar of a strip, on a phone. Thumbs scroll right where it is, so it never takes a touch of its own: a short hold
/// takes it, and anything else still scrolls.
final class ShoreView: UIView, UIGestureRecognizerDelegate {
  let shore = Shore()
  var list = "", share: CGFloat = 1
  var shapes: [CGFloat] = [] { didSet { measure() } }
  /// The controls are up. They have a route of their own, so this waits until you reach for it.
  var up = false { didSet { if up != oldValue { settle() } } }
  private var paints = ("", "", ""), going = false, out: Task<Void, Never>?
  private weak var pages: UIScrollView?
  private var heard: NSKeyValueObservation?
  private let bump = UISelectionFeedbackGenerator()
  /// How long a finger stays on it before it’s yours, so a scroll near the edge is still a scroll.
  private static let wait = 0.12
  private lazy var hold = UILongPressGestureRecognizer(target: self, action: #selector(pulled))

  override init(frame: CGRect) {
    super.init(frame: frame)
    layer.addSublayer(shore.root)
    (isUserInteractionEnabled, isAccessibilityElement) = (false, false)
    hold.minimumPressDuration = Self.wait
    hold.delegate = self
    shore.calm = { UIAccessibility.isReduceMotionEnabled }
    shore.caught = { [weak self] in self?.bump.selectionChanged() }
    registerForTraitChanges([UITraitUserInterfaceStyle.self, UITraitDisplayScale.self]) { (view: ShoreView, _: UITraitCollection) in view.paint() }
  }
  required init?(coder: NSCoder) { nil }

  func show(pale: String, night: String, font: String) {
    paints = (pale, night, font)
    paint()
    find()
  }
  private func paint() {
    let dark = traitCollection.userInterfaceStyle == .dark
    shore.paint(.init(pale: Paint.read(paints.0, dark: dark), night: Paint.read(paints.1, dark: dark), font: SpinePainter.face(paints.2, 15, bold: true) as CTFont, scale: max(1, traitCollection.displayScale)))
  }
  override func layoutSubviews() {
    super.layoutSubviews()
    shore.fit(bounds.size)
    find()
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    if window == nil {
      shore.release()
      hold.view?.removeGestureRecognizer(hold)
      (heard, pages) = (nil, nil)
    } else { find() }
  }

  private func find() {
    if pages == nil, window != nil, let found = list(list) {
      pages = found
      found.addGestureRecognizer(hold)
      heard = found.observe(\.contentOffset) { [weak self] _, _ in MainActor.assumeIsolated { self?.moved() } }
    }
    measure()
  }
  private func measure() {
    guard let pages else { return }
    shore.fit(pages: shapes.map { $0 * pages.bounds.width * share }, room: pages.bounds.height)
    tell()
  }
  private func tell() { if let span = pages?.span { Helm.saw(span, of: list) } }
  private func trace() { if shore.shown, let pages, let place = pages.place { shore.follow(place) } }
  private func moved() {
    going = true
    tell()
    settle()
    leave()
  }
  private func leave() {
    out?.cancel()
    out = Task { [weak self] in
      try? await Task.sleep(for: .seconds(0.9))
      guard !Task.isCancelled, let self else { return }
      going = false
      settle()
    }
  }
  private func settle() {
    shore.show(shore.holding || going && !up)
    shore.reach(shore.holding)
    trace()
  }

  func gestureRecognizer(_ gesture: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
    let at = touch.location(in: self)
    return shore.shown && shore.works && at.x >= -4 && abs(at.y - shore.middle) <= 28
  }
  @objc private func pulled() {
    let y = hold.location(in: self).y
    switch hold.state {
    case .began:
      // One finger does one thing.
      pages?.panGestureRecognizer.isEnabled = false
      bump.selectionChanged()
      shore.press(y)
      settle()
    case .changed: shore.move(y)
    case .ended, .cancelled, .failed:
      pages?.panGestureRecognizer.isEnabled = true
      shore.release()
      going = true
      settle()
      leave()
    default: break
    }
  }
}
