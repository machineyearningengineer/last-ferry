import AppKit
import ExactAppModules

/// Flow on a Mac: two fingers, a wheel, the arrow keys or a click.
class FlowStage: ExactNativeView {
  var middle: (String) -> Void = { _ in }
  var open: (String) -> Void = { _ in }
  var near: () -> Void = {}
  /// Somebody has asked for less movement.
  var calm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }

  let reel = Reel()
  private let glide = Glide()
  private var look = FlowLook(), jump = -1.0, told = "", asked = 0
  private var clock: CADisplayLink?
  private var pulls = false, rest: Task<Void, Never>?
  private var buttons: [FlowButton]?

  override init(frame: CGRect) {
    super.init(frame: frame)
    wantsLayer = true
    layer?.masksToBounds = true
    layer?.addSublayer(reel.root)
    setAccessibilityElement(true)
    setAccessibilityRole(.list)
    setAccessibilityLabel("Shelf")
    NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(calmed), name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
  }
  required init?(coder: NSCoder) { nil }
  override var isFlipped: Bool { true }
  @objc private func calmed() { reel.calm = calm }
  private var dark: Bool { effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua }

  /// `go` is a series to bring to the middle, each time `jump` goes up. `now` is the one the screen around it names, which
  /// is told again if it missed it. A screen with a panel over it hears nothing.
  func show(_ all: [FlowCover], _ look: FlowLook, go: String, jump: Double, now: String) {
    let held = reel.all.isEmpty ? go : reel.all[reel.middle].id
    self.look = look
    if all != reel.all {
      buttons = nil
      asked = 0
      // Whatever you're looking at stays in the middle when others come or go.
      if let to = all.firstIndex(where: { $0.id == held }) {
        if to != reel.middle { set(reel.at + CGFloat(to - reel.middle)) }
      } else {
        set(min(reel.at.rounded(), CGFloat(max(0, all.count - 1))))
      }
    }
    reel.calm = calm
    reel.show(all, look, dark: dark)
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
    rest?.cancel()
    NSWorkspace.shared.notificationCenter.removeObserver(self)
  }

  private func set(_ to: CGFloat) {
    glide.stop()
    reel.at = to
  }
  /// The screen around it says what's in the middle, and asks for more before you get to the end.
  private func tell() {
    guard !reel.all.isEmpty else { return }
    let id = reel.all[reel.middle].id
    if id != told {
      told = id
      middle(id)
      noteFocusRingMaskChanged()
    }
    if reel.middle + 20 >= reel.all.count, asked != reel.all.count {
      asked = reel.all.count
      near()
    }
  }
  func move(to index: Int, slowly: Bool = true) {
    let to = CGFloat(min(max(0, index), max(0, reel.all.count - 1)))
    // From far away it starts close by, so it never rushes past hundreds.
    if abs(to - reel.at) > 12 { reel.at = to + (to > reel.at ? -6 : 6) }
    guard slowly, !calm, let window, window.occlusionState.contains(.visible) else {
      set(to)
      return tell()
    }
    glide.begin(reel.at, to)
    if clock == nil {
      clock = displayLink(target: self, selector: #selector(tick))
      clock?.add(to: .main, forMode: .common)
    }
    clock?.isPaused = false
  }
  @objc private func tick() {
    guard glide.on else {
      clock?.isPaused = true
      return
    }
    reel.at = glide.now()
    tell()
  }
  private var heading: Int { Int((glide.target ?? reel.at).rounded()) }

  override func scrollWheel(with event: NSEvent) {
    guard event.hasPreciseScrollingDeltas else {
      // A wheel that clicks moves one at a time.
      let way = event.scrollingDeltaX != 0 ? event.scrollingDeltaX : event.scrollingDeltaY
      if way != 0 { move(to: heading + (way < 0 ? 1 : -1)) }
      return
    }
    if event.phase == .began || event.phase == .mayBegin { pulls = false }
    if !pulls {
      guard event.momentumPhase.isEmpty, abs(event.scrollingDeltaX) > abs(event.scrollingDeltaY) else { return super.scrollWheel(with: event) }
      pulls = true
      pull = reel.at
    }
    rest?.cancel()
    let last = CGFloat(max(0, reel.all.count - 1))
    pull = min(last + 0.4, max(-0.4, pull - event.scrollingDeltaX / reel.step))
    set(calm ? min(last, max(0, pull.rounded())) : pull)
    tell()
    // It settles on the nearest once your fingers, and what's left of their push, have gone.
    rest = Task { [weak self] in
      try? await Task.sleep(for: .milliseconds(event.momentumPhase == .ended ? 0 : 90))
      guard !Task.isCancelled, let self else { return }
      self.move(to: self.reel.middle)
    }
  }
  private var pull: CGFloat = 0

  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { false }
  override func mouseDown(with event: NSEvent) { window?.makeFirstResponder(self) }
  override func mouseUp(with event: NSEvent) {
    guard let i = reel.hit(convert(event.locationInWindow, from: nil)) else { return }
    if i == heading { open(reel.all[i].id) } else { move(to: i) }
  }

  override var acceptsFirstResponder: Bool { true }
  override var canBecomeKeyView: Bool { true }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    // The arrow keys work at once, unless somebody is typing.
    if let window, window.firstResponder === window { window.makeFirstResponder(self) }
  }
  override func drawFocusRingMask() { NSBezierPath(roundedRect: focusRingMaskBounds, xRadius: 6, yRadius: 6).fill() }
  override var focusRingMaskBounds: NSRect { reel.all.isEmpty ? .zero : reel.frame(reel.middle).insetBy(dx: -4, dy: -4) }
  override func keyDown(with event: NSEvent) {
    guard event.modifierFlags.isDisjoint(with: [.command, .control, .option]), !reel.all.isEmpty else { return super.keyDown(with: event) }
    switch event.specialKey {
    case .leftArrow: move(to: heading - 1)
    case .rightArrow: move(to: heading + 1)
    case .home: move(to: 0)
    case .end: move(to: reel.all.count - 1)
    case .carriageReturn, .enter: open(reel.all[reel.middle].id)
    case _ where event.charactersIgnoringModifiers == " ": open(reel.all[reel.middle].id)
    default: super.keyDown(with: event)
    }
  }

  override func layout() {
    super.layout()
    reel.scale = window?.backingScaleFactor ?? 2
    reel.root.frame = bounds
    reel.bounds = bounds
  }
  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    reel.show(reel.all, look, dark: dark)
  }

  /* Every series is a button with its name, in order, even the ones that aren't drawn. */
  override func accessibilityChildren() -> [Any]? {
    if let buttons { return buttons }
    let made = reel.all.indices.map { FlowButton($0, on: self) }
    buttons = made
    return made
  }
}

/// The system asks these on the main thread, and doesn't say so.
final class FlowButton: NSAccessibilityElement {
  private weak var stage: FlowStage?
  private let index: Int
  @MainActor init(_ index: Int, on stage: FlowStage) {
    (self.index, self.stage) = (index, stage)
    super.init()
    setAccessibilityRole(.button)
    setAccessibilityParent(stage)
    setAccessibilityLabel(stage.reel.all[index].says)
    setAccessibilityIdentifier("series-\(stage.reel.all[index].id)")
  }
  override func accessibilityFrame() -> NSRect {
    let (stage, index) = (stage, index)
    return MainActor.assumeIsolated {
      guard let stage, let window = stage.window else { return .zero }
      return window.convertToScreen(stage.convert(stage.reel.frame(index), to: nil))
    }
  }
  /// Moving onto one brings it to the middle, so what's said is what's seen.
  override func setAccessibilityFocused(_ on: Bool) {
    let (stage, index) = (stage, index)
    MainActor.assumeIsolated { if on { stage?.move(to: index) } }
  }
  override func isAccessibilityFocused() -> Bool {
    let (stage, index) = (stage, index)
    return MainActor.assumeIsolated {
      guard let stage else { return false }
      return stage.window?.firstResponder === stage && stage.reel.middle == index
    }
  }
  override func accessibilityPerformPress() -> Bool {
    let (stage, index) = (stage, index)
    return MainActor.assumeIsolated {
      guard let stage, stage.reel.all.indices.contains(index) else { return false }
      stage.move(to: index, slowly: false)
      stage.open(stage.reel.all[index].id)
      return true
    }
  }
}

/// The back of a book, on a Mac. The button around it takes the clicks.
final class SpineStage: ExactNativeView {
  let painter = SpinePainter()
  override init(frame: CGRect) {
    super.init(frame: frame)
    wantsLayer = true
    layerContentsRedrawPolicy = .duringViewResize
    setAccessibilityElement(false)
    painter.again = { [weak self] in self?.needsDisplay = true }
  }
  required init?(coder: NSCoder) { nil }
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    needsDisplay = true
  }
  override func draw(_ dirty: NSRect) {
    guard let c = NSGraphicsContext.current?.cgContext else { return }
    painter.draw(in: c, size: bounds.size, dark: effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua, words: 1)
  }
}
