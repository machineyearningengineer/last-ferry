import ExactAppModules
import UIKit

/// Turns pages. UIKit does the paper and the finger, and the screen around it is told where you are.
final class Book: LocalFerry_BookPages {
  private let stage = Stage()
  override var view: ExactNativeView { stage }

  override init(events: ExactNativeEvents) {
    super.init(events: events)
    stage.turned = { [weak self] at, last in try? self?.emitTurned(Spot(at: Double(at), last: Double(last))) }
    stage.beyond = { [weak self] way in try? self?.emitBeyond(Double(way)) }
    stage.middle = { [weak self] in try? self?.emitMiddle("") }
    stage.held = { [weak self] in try? self?.emitHeld(Double($0)) }
  }
  override func update(_ props: Props) {
    stage.show(
      Stage.Look(rows: props.rows, base: props.base, rtl: props.rtl, wide: props.wide, turn: props.turn, end: props.end, paper: props.paper, before: props.before, after: props.after, trim: props.trim),
      taps: props.taps, go: (Int(props.page), props.jump))
  }
  override func destroy() { stage.close() }
}

final class Stage: ExactNativeView, UIScrollViewDelegate, UIGestureRecognizerDelegate, UIPageViewControllerDataSource, UIPageViewControllerDelegate {
  /// Everything that changes how the book is made. The rest can change while it's open.
  struct Look: Equatable {
    var rows = "", base = "", rtl = false, wide = false, turn = "", end = "", paper = "", before = false, after = false, trim = false
    var sides: Bool { wide && turn == "curl" }
  }
  var turned: (Int, Int) -> Void = { _, _ in }
  var beyond: (Int) -> Void = { _ in }
  var middle: () -> Void = {}
  /// Somebody wants to do something with this page.
  var held: (Int) -> Void = { _ in }

  private var look = Look()
  private var taps = true
  private var jump = -1.0
  /// The first page you can see.
  private var at = 1
  private var leaves: [Leaf] = []
  private let pages = Pages()
  private let zoom = UIScrollView()
  private var book: UIPageViewController?
  private var busy = false
  private var waiting = 0
  private lazy var once = UITapGestureRecognizer(target: self, action: #selector(tapped))
  private lazy var long = UILongPressGestureRecognizer(target: self, action: #selector(pressing))
  private lazy var twice = UITapGestureRecognizer(target: self, action: #selector(magnify))

  override init(frame: CGRect) {
    super.init(frame: frame)
    zoom.delegate = self
    zoom.maximumZoomScale = 4
    zoom.isScrollEnabled = false
    zoom.showsVerticalScrollIndicator = false
    zoom.showsHorizontalScrollIndicator = false
    zoom.contentInsetAdjustmentBehavior = .never
    addSubview(zoom)
    twice.numberOfTapsRequired = 2
    once.require(toFail: twice)
    for tap in [once, twice, long] {
      tap.delegate = self
      zoom.addGestureRecognizer(tap)
    }
  }
  required init?(coder: NSCoder) { nil }

  func show(_ new: Look, taps: Bool, go: (page: Int, jump: Double)) {
    self.taps = taps
    // Another chapter always starts where it's told to. Folding and new settings keep your page.
    let moved = go.jump != jump || new.rows != look.rows
    if moved { (at, jump) = (go.page, go.jump) }
    if new != look {
      look = new
      build()
    } else if moved {
      turn(to: leaf(with: at), animated: false)
    }
  }
  func close() {
    book?.willMove(toParent: nil)
    book?.view.removeFromSuperview()
    book?.removeFromParent()
    book = nil
  }

  private func build() {
    close()
    let rows = (try? JSONDecoder().decode([[Page]].self, from: Data(look.rows.utf8))) ?? []
    guard !rows.isEmpty else { return }
    (pages.base, pages.trims) = (look.base, look.trim)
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
    zoom.zoomScale = 1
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
  private var shown: Spread? {
    guard !leaves.isEmpty else { return nil }
    let slots = leaves[here..<min(leaves.count, here + (look.sides ? 2 : 1))].flatMap { leaf -> [Leaf.Slot] in
      if case .pages(let slots) = leaf.kind { return slots }
      return []
    }
    return slots.isEmpty ? nil : Spread(slots: pages.trimmed(look.sides && look.rtl ? slots.reversed() : slots), leaves: leaves, rtl: look.rtl, light: look.paper == "white", base: look.base)
  }
  /// Waits until the edges of what's on the screen are known.
  func known() async { if look.trim, let print = spread?.slots.first?.page?.print { _ = await pages.get(print) } }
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
    if window != nil { becomeFirstResponder() }
  }
  override func layoutSubviews() {
    super.layoutSubviews()
    guard zoom.frame.size != bounds.size || book?.view.frame.size != bounds.size, zoom.zoomScale == 1 || zoom.frame.size != bounds.size else { return }
    zoom.zoomScale = 1
    zoom.frame = bounds
    zoom.contentSize = bounds.size
    book?.view.frame = zoom.bounds
  }

  // Leaves are numbered in reading order. Right to left, the next one is on the left.
  private func leaf(with page: Int) -> Int { leaves.firstIndex { $0.pages.contains(page) } ?? leaves.firstIndex { !$0.pages.isEmpty } ?? 0 }
  private func make(_ index: Int) -> UIViewController? {
    guard leaves.indices.contains(index) else { return nil }
    return LeafController(index: index, leaf: leaves[index], pages: pages, words: look.end, paper: paper, held: held)
  }
  private var here: Int { book?.viewControllers?.compactMap { ($0 as? LeafController)?.index }.min() ?? 0 }
  func pageViewController(_: UIPageViewController, viewControllerBefore old: UIViewController) -> UIViewController? { near(old, look.rtl ? 1 : -1) }
  func pageViewController(_: UIPageViewController, viewControllerAfter old: UIViewController) -> UIViewController? { near(old, look.rtl ? -1 : 1) }
  private func near(_ old: UIViewController, _ step: Int) -> UIViewController? { (old as? LeafController).flatMap { make($0.index + step) } }

  /// Goes to a leaf. With two sides, that's the pair it's in.
  private func turn(to index: Int, animated: Bool) {
    guard let book, !leaves.isEmpty else { return }
    let step = look.sides ? 2 : 1
    let first = min(max(0, index), leaves.count - 1) / step * step
    let pair = (first..<first + step).compactMap(make)
    let forward = first >= here
    let still = UIAccessibility.isReduceMotionEnabled
    let set = { (move: Bool, then: @escaping () -> Void) in
      book.setViewControllers(self.look.rtl ? pair.reversed() : pair, direction: forward == self.look.rtl ? .reverse : .forward, animated: move) { _ in then() }
    }
    let settle = { [weak self] in
      guard let self else { return }
      self.busy = false
      self.settled()
      let more = self.waiting
      self.waiting = 0
      if more != 0 { self.turn(to: self.here + more * step, animated: false) }
    }
    busy = true
    if animated, look.turn == "fade" || (still && look.turn != "none") {
      UIView.transition(with: book.view, duration: 0.15, options: .transitionCrossDissolve, animations: { set(false) {} }, completion: { _ in settle() })
    } else if animated, look.turn != "none" {
      set(true, settle)
    } else {
      set(false) {}
      settle()
    }
  }
  /// Somebody tapping quickly is never held up. What they tapped while a page was turning happens at once afterwards.
  private func step(_ by: Int) {
    if busy { waiting += by } else { turn(to: here + by * (look.sides ? 2 : 1), animated: true) }
  }
  func pageViewController(_: UIPageViewController, didFinishAnimating _: Bool, previousViewControllers _: [UIViewController], transitionCompleted done: Bool) {
    if done { settled() }
  }
  private func settled() {
    let shown = (here..<min(leaves.count, here + (look.sides ? 2 : 1)))
    if case .beyond(let way) = leaves[here].kind { return beyond(way) }
    let numbers = shown.flatMap { leaves[$0].pages }
    if let first = numbers.min(), let last = numbers.max() {
      at = first
      turned(first, last)
    }
    let near = leaves[max(0, here - 2)..<min(leaves.count, here + 6)]
    pages.soon(near.flatMap(\.prints))
  }

  // The sides turn the page, and the middle shows the controls. On an open Duo the middle is wider, so nobody has to tap
  // the crease.
  private func zone(_ x: CGFloat) -> Int {
    guard taps, bounds.width > 0 else { return 0 }
    let edge = look.wide ? 0.25 : 0.3
    let part = x / bounds.width
    return part < edge ? -1 : part > 1 - edge ? 1 : 0
  }
  func gestureRecognizer(_ tap: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
    // Only the middle waits to see if a second tap is coming, so a page turns the moment you ask.
    tap !== twice || zoom.zoomScale > 1 || zone(touch.location(in: self).x) == 0
  }
  func gestureRecognizer(_: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith _: UIGestureRecognizer) -> Bool { false }
  @objc private func tapped() {
    let side = zoom.zoomScale > 1 ? 0 : zone(once.location(in: self).x)
    if side == 0 { middle() } else { step(look.rtl ? -side : side) }
  }
  @objc private func magnify() {
    if zoom.zoomScale > 1 { return zoom.setZoomScale(1, animated: true) }
    let closer = spread?.closer(in: bounds) ?? (by: 2, middle: nil)
    let (point, size) = (twice.location(in: book?.view), CGSize(width: bounds.width / closer.by, height: bounds.height / closer.by))
    zoom.zoom(to: CGRect(origin: CGPoint(x: (closer.middle ?? point.x) - size.width / 2, y: point.y - size.height / 2), size: size), animated: true)
  }
  @objc private func pressing() {
    guard long.state == .began, let view = book?.view, let page = shown?.page(at: long.location(in: view).x, of: view.bounds.width), page.opens else { return }
    held(page.at)
  }
  func viewForZooming(in _: UIScrollView) -> UIView? { book?.view }
  func scrollViewDidZoom(_: UIScrollView) {
    let near = zoom.zoomScale > 1.01
    zoom.isScrollEnabled = near
    for g in book?.gestureRecognizers ?? [] where !(g is UITapGestureRecognizer) { g.isEnabled = !near }
    for case let inside as UIScrollView in book?.view.subviews ?? [] { inside.isScrollEnabled = !near }
  }

  override var canBecomeFirstResponder: Bool { true }
  override var keyCommands: [UIKeyCommand]? {
    [UIKeyCommand.inputLeftArrow, UIKeyCommand.inputRightArrow, " "].map { key in
      let command = UIKeyCommand(input: key, modifierFlags: [], action: #selector(pressed))
      command.wantsPriorityOverSystemBehavior = true
      return command
    }
  }
  @objc private func pressed(_ key: UIKeyCommand) {
    let right = key.input == UIKeyCommand.inputRightArrow
    step(key.input == " " ? 1 : right == look.rtl ? -1 : 1)
  }
  override func accessibilityScroll(_ way: UIAccessibilityScrollDirection) -> Bool {
    switch way {
    case .left, .next: step(look.rtl && way == .left ? -1 : 1)
    case .right, .previous: step(look.rtl && way == .right ? 1 : -1)
    default: return false
    }
    return true
  }
}
