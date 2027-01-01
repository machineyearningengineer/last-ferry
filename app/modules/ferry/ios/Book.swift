import ExactAppModules
import UIKit

/// Turns pages. UIKit does the paper and the finger, and the screen around it is told where you are.
final class Stage: ExactNativeView, UIScrollViewDelegate, UIGestureRecognizerDelegate, UIPageViewControllerDataSource, UIPageViewControllerDelegate {
  /// Everything that changes how the book is made. The rest can change while it's open.
  struct Look: Equatable {
    var rows = "", base = "", rtl = false, wide = false, turn = "", end = "", paper = "", before = false, after = false, trim = false, shift = ""
    var sides: Bool { wide && turn == "curl" }
  }
  var turned: (Int, Int) -> Void = { _, _ in }
  var shortcut: (String) -> Void = { _ in }
  var beyond: (Int) -> Void = { _ in }
  var middle: (String) -> Void = { _ in }
  /// Somebody wants to do something with this page.
  var held: (Int) -> Void = { _ in }
  /// How close you are now, out of a hundred, and whether to say so.
  var neared: (Int, Bool) -> Void = { _, _ in }
  var told = 0
  /// Going by panels, and how close the one you're at is.
  var panels = Panels(), panelNear: CGFloat = 1
  private lazy var flicks = [UISwipeGestureRecognizer.Direction.left, .right].map { way in
    let flick = UISwipeGestureRecognizer(target: self, action: #selector(flicked))
    (flick.direction, flick.isEnabled) = (way, false)
    return flick
  }

  /// The one that keys go to.
  static weak var front: Stage?
  var fronted: () -> Void = {}
  var keyed = "", keys: [BookKey] = []
  var still: Bool { !busy }

  var look = Look()
  var taps = true
  var jump = -1.0
  /// The first page you can see.
  var at = 1
  private(set) var leaves: [Leaf] = []
  let pages = Pages()
  private let zoom = UIScrollView()
  private var book: UIPageViewController?
  private var busy = false
  private var waiting = 0
  private lazy var once = UITapGestureRecognizer(target: self, action: #selector(tapped))
  private lazy var long = UILongPressGestureRecognizer(target: self, action: #selector(pressing))
  /// The last tap in the middle, in case another comes straight after it.
  private var first: (at: CGPoint, time: TimeInterval)?

  override init(frame: CGRect) {
    super.init(frame: frame)
    zoom.delegate = self
    zoom.maximumZoomScale = Near.book.upperBound
    zoom.isScrollEnabled = false
    zoom.showsVerticalScrollIndicator = false
    zoom.showsHorizontalScrollIndicator = false
    zoom.contentInsetAdjustmentBehavior = .never
    addSubview(zoom)
    flicks.forEach(zoom.addGestureRecognizer)
    pages.found = { [weak self] in self?.learned($0) }
    for tap in [once, long] {
      tap.delegate = self
      zoom.addGestureRecognizer(tap)
    }
  }
  required init?(coder: NSCoder) { nil }

  func close() {
    book?.willMove(toParent: nil)
    book?.view.removeFromSuperview()
    book?.removeFromParent()
    book = nil
  }

  func build() {
    close()
    let rows = (try? JSONDecoder().decode([[Page]].self, from: Data(look.rows.utf8))) ?? []
    guard !rows.isEmpty else { return }
    (pages.base, pages.trims, pages.rtl) = (look.base, look.trim, look.rtl)
    leaves = Leaf.all(rows, wide: look.wide, sides: look.sides, rtl: look.rtl, before: look.before, after: look.after)
    let spine: UIPageViewController.SpineLocation = look.sides ? .mid : look.rtl ? .max : .min
    let curl = look.turn == "curl"
    let book = UIPageViewController(
      transitionStyle: curl ? .pageCurl : .scroll, navigationOrientation: .horizontal, options: curl ? [.spineLocation: spine.rawValue] : [.interPageSpacing: 16])
    book.isDoubleSided = look.sides
    (book.dataSource, book.delegate) = (self, self)
    // UIKit's own taps don't know about the middle.
    for tap in book.gestureRecognizers where tap is UITapGestureRecognizer { tap.isEnabled = false }
    book.view.backgroundColor = paper
    backgroundColor = paper
    (busy, waiting, self.book) = (false, 0, book)
    fit()
    zoom.addSubview(book.view)
    adopt()
    setNeedsLayout()
    turn(to: leaf(with: at), animated: false)
    Taken.open(on: self)
  }
  /// What's on the screen, if it's pages and you haven't zoomed in on them.
  var spread: Spread? {
    zoom.zoomScale == 1 ? shown : nil
  }
  /// The same, however close you are.
  private var shown: Spread? { spread(at: here) }
  func spread(at index: Int) -> Spread? {
    guard leaves.indices.contains(index) else { return nil }
    let slots = leaves[index..<min(leaves.count, index + leafStep)].flatMap { leaf -> [Leaf.Slot] in
      if case .pages(let slots) = leaf.kind { return slots }
      return []
    }
    return slots.isEmpty ? nil : Spread(slots: pages.trimmed(look.sides && look.rtl ? slots.reversed() : slots), leaves: leaves, rtl: look.rtl, light: look.paper == "white", base: look.base)
  }
  var leafHere: Int { here }
  /// With two sides, a turn is two leaves.
  var leafStep: Int { look.sides ? 2 : 1 }
  var nearness: CGFloat { zoom.zoomScale }
  var there: Bool { window != nil }
  private var paper: UIColor { look.paper == "white" ? .white : .black }
  /// UIKit wants to know which screen a book is on.
  private func adopt() {
    guard let book, book.parent == nil, window != nil else { return }
    var next = self.next
    while let here = next, !(here is UIViewController) { next = here.next }
    guard let screen = next as? UIViewController else { return }
    screen.addChild(book)
    book.didMove(toParent: screen)
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    adopt()
    if window != nil { come() }
  }
  override func layoutSubviews() {
    super.layoutSubviews()
    guard zoom.frame.size != bounds.size || book?.view.frame.size != bounds.size, zoom.zoomScale == 1 || zoom.frame.size != bounds.size else { return }
    fit()
    zoom.frame = bounds
    zoom.contentSize = bounds.size
    book?.view.frame = zoom.bounds
    arrive(here, animated: false)
  }

  private func make(_ index: Int) -> UIViewController? {
    guard leaves.indices.contains(index) else { return nil }
    return LeafController(index: index, leaf: leaves[index], pages: pages, words: look.end, paper: paper, held: held)
  }
  private var here: Int { book?.viewControllers?.compactMap { ($0 as? LeafController)?.index }.min() ?? 0 }
  func pageViewController(_: UIPageViewController, viewControllerBefore old: UIViewController) -> UIViewController? { near(old, look.rtl ? 1 : -1) }
  func pageViewController(_: UIPageViewController, viewControllerAfter old: UIViewController) -> UIViewController? { near(old, look.rtl ? -1 : 1) }
  private func near(_ old: UIViewController, _ step: Int) -> UIViewController? { (old as? LeafController).flatMap { make($0.index + step) } }

  /// Goes to a leaf. With two sides, that's the pair it's in.
  func turn(to index: Int, animated: Bool) {
    guard let book, !leaves.isEmpty else { return }
    let step = leafStep
    let first = min(max(0, index), leaves.count - 1) / step * step
    // From one panel to the next, the page turns while you're on your way there.
    let passing = panels.on && animated
    if passing, first == here { return panels.way = 1 }
    if !passing { fit() }
    let pair = (first..<first + step).compactMap(make)
    let forward = first >= here
    let still = UIAccessibility.isReduceMotionEnabled
    let set = { (move: Bool, then: @escaping () -> Void) in
      book.setViewControllers(self.look.rtl ? pair.reversed() : pair, direction: forward == self.look.rtl ? .reverse : .forward, animated: move) { _ in then() }
    }
    let settle = { [weak self] in
      guard let self else { return }
      self.busy = false
      self.settled(animated: animated && self.look.turn != "none")
      let more = self.waiting
      self.waiting = 0
      if more != 0 { if self.panels.on { self.skip(more) } else { self.turn(to: self.here + more * step, animated: false) } }
    }
    busy = true
    if passing, !still, look.turn != "none" { arrive(first, animated: true) }
    if animated, look.turn == "fade" || (still && look.turn != "none"), !(passing && still) {
      UIView.transition(with: book.view, duration: Move.dock.time, options: .transitionCrossDissolve, animations: { set(false) {} }, completion: { _ in settle() })
    } else if animated, look.turn != "none", !(passing && still) {
      set(true, settle)
    } else {
      set(false) {}
      settle()
    }
  }
  /// Somebody tapping quickly is never held up. What they tapped while a page was turning happens at once afterwards.
  func step(_ by: Int) {
    if busy { waiting += by } else if !pass(by) { turn(to: here + by * leafStep, animated: true) }
  }
  func pageViewController(_: UIPageViewController, didFinishAnimating _: Bool, previousViewControllers _: [UIViewController], transitionCompleted done: Bool) {
    if done { settled(animated: true) }
  }
  private func settled(animated: Bool = false) {
    let shown = (here..<min(leaves.count, here + leafStep))
    if case .beyond(let way) = leaves[here].kind { return beyond(way) }
    arrive(here, animated: animated)
    let numbers = shown.flatMap { leaves[$0].pages }
    if let first = numbers.min(), let last = numbers.max() {
      at = first
      turned(first, last)
    }
    let place = here
    pages.around(leaves, shown) { [weak self] in self?.here == place }
  }

  func gestureRecognizer(_: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith _: UIGestureRecognizer) -> Bool { false }
  /// Keys come to whichever was touched last.
  private func come() {
    becomeFirstResponder()
    if Self.front !== self { (Self.front = self, fronted()) }
  }
  @objc private func tapped() {
    come()
    let at = once.location(in: self), now = ProcessInfo.processInfo.systemUptime, side = zoom.zoomScale > 1.01 && !panels.on ? 0 : zone(at.x)
    let before = first
    first = nil
    if side != 0 { return step(look.rtl ? -side : side) }
    // Nothing waits to see if a second tap is coming. If one does, it takes back what the first did and looks closer.
    if let before, now - before.time < 0.35, hypot(at.x - before.at.x, at.y - before.at.y) < 44 {
      middle("twice")
      return magnify()
    }
    first = (at, now)
    middle("")
  }
  @objc private func flicked(_ flick: UISwipeGestureRecognizer) {
    come()
    step((flick.direction == .left) == look.rtl ? -1 : 1)
  }
  private func magnify() {
    if enter(at: once.location(in: self)) || unzoom() { return }
    let closer = spread?.closer(in: bounds) ?? (by: Near.twice, middle: nil), point = once.location(in: book?.view)
    near(closer.by, CGPoint(x: closer.middle ?? point.x, y: point.y))
  }
  /// Every page starts as it fits, however you got to it.
  private func fit() {
    zoom.zoomScale = 1
    tell(1, aloud: false)
  }
  private func near(_ by: CGFloat, _ point: CGPoint) {
    let size = CGSize(width: bounds.width / by, height: bounds.height / by)
    zoom.zoom(to: CGRect(origin: CGPoint(x: point.x - size.width / 2, y: point.y - size.height / 2), size: size), animated: !UIAccessibility.isReduceMotionEnabled)
    tell(by)
  }
  @objc private func pressing() {
    guard long.state == .began, let view = book?.view, let page = shown?.page(at: long.location(in: view).x, of: view.bounds.width), page.opens else { return }
    held(page.at)
  }
  func viewForZooming(in _: UIScrollView) -> UIView? { book?.view }
  func scrollViewDidZoom(_: UIScrollView) {
    // Fingers are on it. What moves by itself has already said where it's going.
    if zoom.pinchGestureRecognizer?.state == .changed { tell(zoom.zoomScale) }
    hands()
  }
  /// What a finger moves: the page that turns, the part of it you see, or the story, one panel for each swipe.
  func hands() {
    let near = zoom.zoomScale > 1.01, turns = !near && !panels.on
    zoom.isScrollEnabled = near && (!panels.on || loose)
    for flick in flicks { flick.isEnabled = panels.on && !zoom.isScrollEnabled }
    for g in book?.gestureRecognizers ?? [] where !(g is UITapGestureRecognizer) { g.isEnabled = turns }
    for case let inside as UIScrollView in book?.view.subviews ?? [] { inside.isScrollEnabled = turns }
  }

  func scrollViewDidEndZooming(_: UIScrollView, with _: UIView?, atScale near: CGFloat) {
    if pinchedOut() || near != 1 && Near.rest(near) == 1 { _ = unzoom() } else { tell(near) }
  }

  override var canBecomeFirstResponder: Bool { true }
  override var keyCommands: [UIKeyCommand]? {
    keys.map { key in
      let (name, held) = key.parts
      // There's no asking for a place on the keyboard here, only for what it types.
      let place = name.count == 4 && name.hasPrefix("Key")
      let input = Self.inputs[name] ?? (place ? String(name.suffix(1)) : name).lowercased()
      var flags: UIKeyModifierFlags = []
      if held.contains("Control") { flags.insert(.control) }
      if held.contains("Meta") { flags.insert(.command) }
      // A capital is the same key with Shift.
      if held.contains("Shift") || (Self.inputs[name] == nil && !place && name != name.lowercased()) { flags.insert(.shift) }
      let command = UIKeyCommand(title: "", action: #selector(pressed), input: input, modifierFlags: flags, propertyList: key.chord)
      command.discoverabilityTitle = key.says
      command.wantsPriorityOverSystemBehavior = true
      command.allowsAutomaticLocalization = false
      return command
    }
  }
  private static let inputs = [
    "ArrowLeft": UIKeyCommand.inputLeftArrow, "ArrowRight": UIKeyCommand.inputRightArrow, "ArrowUp": UIKeyCommand.inputUpArrow, "ArrowDown": UIKeyCommand.inputDownArrow,
    "PageUp": UIKeyCommand.inputPageUp, "PageDown": UIKeyCommand.inputPageDown, "Home": UIKeyCommand.inputHome, "End": UIKeyCommand.inputEnd,
    "Escape": UIKeyCommand.inputEscape, "Enter": "\r", "Space": " ",
  ]
  @objc private func pressed(_ command: UIKeyCommand) {
    guard let key = keys.first(where: { $0.chord == command.propertyList as? String }) else { return }
    press(key)
  }
  func read(_ by: Int) { if !pan(0, CGFloat(by)) { step(by) } }
  /// Moves around a page you've zoomed in on. Says no once there's no more of it that way.
  func pan(_ x: CGFloat, _ y: CGFloat) -> Bool {
    guard zoom.zoomScale > 1.01, !panels.on else { return false }
    let at = zoom.contentOffset, room = CGSize(width: zoom.contentSize.width - bounds.width, height: zoom.contentSize.height - bounds.height)
    let to = CGPoint(x: min(max(0, at.x + x * bounds.width * 0.6), max(0, room.width)), y: min(max(0, at.y + y * bounds.height * 0.6), max(0, room.height)))
    guard hypot(to.x - at.x, to.y - at.y) > 1 else { return false }
    zoom.setContentOffset(to, animated: !UIAccessibility.isReduceMotionEnabled)
    return true
  }
  func unzoom() -> Bool {
    let left = panels.leave()
    hands()
    guard zoom.zoomScale > 1.001 else { return left }
    zoom.setZoomScale(1, animated: !UIAccessibility.isReduceMotionEnabled)
    tell(1)
    return true
  }
  private var centre: CGPoint { CGPoint(x: (zoom.contentOffset.x + bounds.midX) / zoom.zoomScale, y: (zoom.contentOffset.y + bounds.midY) / zoom.zoomScale) }
  /// To the next stop that way. The middle of what you're looking at stays there.
  func closer(_ on: Bool) { near(Near.stop(CGFloat(told) / 100, closer: on, Near.book), centre) }
  func closest() {
    if enter(at: nil) { return }
    near(spread?.closer(in: bounds).by ?? Near.twice, centre)
  }
  /// Moves to a part of a page and fills the screen with it. `part` is from 0 to 1 of the whole drawing, across and down from
  /// its top left. Says no if that page isn't on the screen. The next turn puts the page back as it fits.
  func look(at page: Int, _ part: CGRect, animated: Bool) -> Bool {
    guard !busy, let place = shown?.place(of: page, part, in: bounds) else { return false }
    let to = Near.look(at: place, in: bounds.size)
    go(to, animated: animated)
    tell(to.near, aloud: false)
    return true
  }
  func go(_ to: (near: CGFloat, seen: CGRect), animated: Bool) {
    guard animated, !UIAccessibility.isReduceMotionEnabled else { return zoom.zoom(to: to.seen, animated: false) }
    let (time, a, b, c, d) = (Move.cross.time, Move.cross.a, Move.cross.b, Move.cross.c, Move.cross.d)
    let move = UIViewPropertyAnimator(duration: time, controlPoint1: CGPoint(x: CGFloat(a), y: CGFloat(b)), controlPoint2: CGPoint(x: CGFloat(c), y: CGFloat(d))) { [zoom] in zoom.zoom(to: to.seen, animated: false) }
    move.startAnimation()
  }
  func announce(_ says: String) { UIAccessibility.post(notification: .announcement, argument: says) }
  override func accessibilityScroll(_ way: UIAccessibilityScrollDirection) -> Bool {
    switch way {
    case .left, .next: step(look.rtl && way == .left ? -1 : 1)
    case .right, .previous: step(look.rtl && way == .right ? 1 : -1)
    default: return false
    }
    return true
  }
}
