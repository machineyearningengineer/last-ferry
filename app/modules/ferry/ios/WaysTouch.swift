import ExactAppModules
import UIKit

/// Flow on a phone. The system's own scrolling carries the finger, so it feels like everything else.
class FlowStage: ExactNativeView, UIScrollViewDelegate {
  var middle: (String) -> Void = { _ in }
  var open: (String) -> Void = { _ in }
  var near: () -> Void = {}
  /// Somebody has asked for less movement.
  var calm: Bool { UIAccessibility.isReduceMotionEnabled }

  let reel = Reel()
  private let glide = Glide(), pull = UIScrollView()
  private var look = FlowLook(), jump = -1.0, told = "", asked = 0
  private var clock: CADisplayLink?
  private var buttons: [Int: FlowButton] = [:]

  override init(frame: CGRect) {
    super.init(frame: frame)
    clipsToBounds = true
    layer.addSublayer(reel.root)
    pull.delegate = self
    pull.showsHorizontalScrollIndicator = false
    pull.decelerationRate = .fast
    pull.contentInsetAdjustmentBehavior = .never
    pull.scrollsToTop = false
    pull.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
    addSubview(pull)
    NotificationCenter.default.addObserver(self, selector: #selector(calmed), name: UIAccessibility.reduceMotionStatusDidChangeNotification, object: nil)
    registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (stage: FlowStage, _: UITraitCollection) in
      stage.reel.show(stage.reel.all, stage.look, dark: stage.dark)
    }
  }
  required init?(coder: NSCoder) { nil }
  @objc private func calmed() { reel.calm = calm }
  private var dark: Bool { traitCollection.userInterfaceStyle == .dark }

  /// `go` is a series to bring to the middle, each time `jump` goes up. `now` is the one the screen around it names, which
  /// is told again if it missed it. A screen with a panel over it hears nothing.
  func show(_ all: [FlowCover], _ look: FlowLook, go: String, jump: Double, now: String) {
    let held = reel.all.isEmpty ? go : reel.all[reel.middle].id, was = reel.middle
    self.look = look
    let new = all != reel.all
    reel.calm = calm
    reel.show(all, look, dark: dark)
    if new {
      buttons = [:]
      asked = 0
      room()
      // Whatever you're looking at stays in the middle when others come or go.
      if let to = all.firstIndex(where: { $0.id == held }) {
        if to != was { set(reel.at + CGFloat(to - was)) }
      } else {
        set(min(reel.at.rounded(), CGFloat(max(0, all.count - 1))))
      }
    }
    if jump != self.jump {
      let first = self.jump < 0
      self.jump = jump
      if let to = all.firstIndex(where: { $0.id == go }) { move(to: to, slowly: !first) }
    }
    told = now
    tell()
  }
  func close() {
    clock?.invalidate()
    NotificationCenter.default.removeObserver(self)
  }

  private var quiet = false
  private func room() {
    quiet = true
    pull.contentSize = CGSize(width: bounds.width + reel.step * CGFloat(max(0, reel.all.count - 1)), height: bounds.height)
    quiet = false
  }
  private func set(_ to: CGFloat) {
    glide.stop()
    follow(to)
  }
  /// Moves it, and leaves the finger's own place where it should be.
  private func follow(_ to: CGFloat) {
    reel.at = to
    quiet = true
    pull.contentOffset.x = to * reel.step
    quiet = false
  }
  /// The screen around it says what's in the middle, and asks for more before you get to the end.
  private func tell() {
    guard !reel.all.isEmpty else { return }
    let id = reel.all[reel.middle].id
    if id != told {
      told = id
      middle(id)
    }
    if reel.middle + 20 >= reel.all.count, asked != reel.all.count {
      asked = reel.all.count
      near()
    }
  }
  func move(to index: Int, slowly: Bool = true) {
    let to = CGFloat(min(max(0, index), max(0, reel.all.count - 1)))
    // From far away it starts close by, so it never rushes past hundreds.
    if abs(to - reel.at) > 12 { follow(to + (to > reel.at ? -6 : 6)) }
    guard slowly, !calm, window != nil else {
      set(to)
      return tell()
    }
    glide.begin(reel.at, to)
    if clock == nil {
      clock = CADisplayLink(target: self, selector: #selector(tick))
      clock?.add(to: .main, forMode: .common)
    }
    clock?.isPaused = false
  }
  @objc private func tick() {
    guard glide.on else {
      clock?.isPaused = true
      return
    }
    follow(glide.now())
    tell()
  }
  private var heading: Int { Int((glide.target ?? reel.at).rounded()) }

  func scrollViewWillBeginDragging(_ scrollView: UIScrollView) { glide.stop() }
  func scrollViewDidScroll(_ scrollView: UIScrollView) {
    guard !quiet, !glide.on else { return }
    let last = CGFloat(max(0, reel.all.count - 1)), to = pull.contentOffset.x / reel.step
    reel.at = calm ? min(last, max(0, to.rounded())) : to
    tell()
  }
  func scrollViewWillEndDragging(_ scrollView: UIScrollView, withVelocity velocity: CGPoint, targetContentOffset: UnsafeMutablePointer<CGPoint>) {
    targetContentOffset.pointee.x = (targetContentOffset.pointee.x / reel.step).rounded() * reel.step
  }
  @objc private func tapped(_ tap: UITapGestureRecognizer) {
    becomeFirstResponder()
    guard let i = reel.hit(tap.location(in: self)) else { return }
    if i == heading { open(reel.all[i].id) } else { move(to: i) }
  }

  override var canBecomeFirstResponder: Bool { true }
  override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    switch presses.first?.key?.keyCode {
    case .keyboardLeftArrow: move(to: heading - 1)
    case .keyboardRightArrow: move(to: heading + 1)
    case .keyboardHome: move(to: 0)
    case .keyboardEnd: move(to: reel.all.count - 1)
    case .keyboardReturnOrEnter, .keyboardSpacebar: if !reel.all.isEmpty { open(reel.all[reel.middle].id) }
    default: super.pressesBegan(presses, with: event)
    }
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    guard reel.bounds != bounds else { return }
    reel.scale = traitCollection.displayScale
    let at = reel.at
    reel.root.frame = bounds
    reel.bounds = bounds
    quiet = true
    pull.frame = bounds
    room()
    follow(at)
  }

  /* Every series is a button with its name, in order, even the ones that aren't drawn. */
  override func accessibilityElementCount() -> Int { reel.all.count }
  override func accessibilityElement(at index: Int) -> Any? {
    guard reel.all.indices.contains(index) else { return nil }
    let button = buttons[index] ?? FlowButton(index, on: self)
    buttons[index] = button
    return button
  }
  override func index(ofAccessibilityElement element: Any) -> Int { (element as? FlowButton)?.index ?? NSNotFound }
}

final class FlowButton: UIAccessibilityElement {
  private weak var stage: FlowStage?
  let index: Int
  init(_ index: Int, on stage: FlowStage) {
    (self.index, self.stage) = (index, stage)
    super.init(accessibilityContainer: stage)
    accessibilityTraits = .button
    accessibilityLabel = stage.reel.all[index].says
    accessibilityIdentifier = "series-\(stage.reel.all[index].id)"
  }
  override var accessibilityFrameInContainerSpace: CGRect {
    get { stage.map { $0.reel.frame(index).intersection($0.bounds.insetBy(dx: 1, dy: 1)) } ?? .zero }
    set {}
  }
  /// Moving onto one brings it to the middle, so what's said is what's seen.
  override func accessibilityElementDidBecomeFocused() { stage?.move(to: index) }
  override func accessibilityActivate() -> Bool {
    guard let stage, stage.reel.all.indices.contains(index) else { return false }
    stage.move(to: index, slowly: false)
    stage.open(stage.reel.all[index].id)
    return true
  }
}

/// The back of a book, on a phone. The button around it takes the taps.
final class SpineStage: ExactNativeView {
  let painter = SpinePainter()
  override init(frame: CGRect) {
    super.init(frame: frame)
    (isOpaque, isUserInteractionEnabled, contentMode, isAccessibilityElement) = (false, false, .redraw, false)
    painter.again = { [weak self] in self?.setNeedsDisplay() }
    registerForTraitChanges([UITraitUserInterfaceStyle.self, UITraitPreferredContentSizeCategory.self]) { (spine: SpineStage, _: UITraitCollection) in spine.setNeedsDisplay() }
  }
  required init?(coder: NSCoder) { nil }
  override func draw(_ rect: CGRect) {
    guard let c = UIGraphicsGetCurrentContext() else { return }
    painter.draw(in: c, size: bounds.size, dark: traitCollection.userInterfaceStyle == .dark, words: UIFontMetrics(forTextStyle: .body).scaledValue(for: 1, compatibleWith: traitCollection))
  }
}
