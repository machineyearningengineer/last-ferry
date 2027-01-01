import CoreGraphics
import QuartzCore

/// The route under a page, with a handle: where it's drawn, and what a press or a voice does to it. The view around it
/// is the device's own. The handle is under the pointer all the way, and comes to rest on a page when you let go.
@MainActor final class Helm {
  /// `from` and `to` are the pages you can see, which are two on an open book.
  struct Place: Equatable { var from = 1, to = 1, total = 1, rtl = false }
  /// The handle is over another page. Nothing has turned yet.
  var dragged: (Int) -> Void = { _ in }
  /// Go here. Anything that said `dragged` ends with one of these, even if you changed your mind.
  var dropped: (Int) -> Void = { _ in }
  /// A pointer is over this page, or over nothing. Nothing has been asked for.
  var hovered: (Int) -> Void = { _ in }
  /// The page a pointer or a handle is over, and where that is. Nothing, once it has gone.
  var ahead: (Int?, CGFloat) -> Void = { _, _ in }
  /// What's drawn over the route at a point, in its measure.
  enum Spot: Equatable { case page(Int), between, away }
  var above: (CGPoint) -> Spot = { _ in .away }
  /// The pointer goes along what's drawn there, and this is the page it's on now.
  var along: (CGFloat) -> Int? = { _ in nil }
  var calm: () -> Bool = { false }
  /// The handle has come to rest.
  var rested: () -> Void = {}

  private(set) var place = Place()
  /// The page you chose here. While you can still see it, the handle stays on it.
  private var chosen: Int?
  /// Where the handle rests. Seeing the last page is being at the end.
  var stop: Int {
    if let chosen { return chosen }
    return place.to >= place.total ? place.total : place.from
  }
  /// The strip this is the route of. Nothing, for a book.
  var list = "" { didSet { if list != oldValue { view = Self.views[list]; draw(gliding: false) } } }
  /// How much of it you can see, in pages from the first. Nothing, for a book: you see whole pages of that.
  private(set) var view: ClosedRange<Double>?
  private static var views: [String: ClosedRange<Double>] = [:]
  private static let all = NSHashTable<Helm>.weakObjects()
  /// A strip has moved.
  static func saw(_ view: ClosedRange<Double>, of list: String) {
    guard views[list] != view else { return }
    views[list] = view
    for helm in all.allObjects where helm.list == list {
      helm.view = view
      if helm.held == nil { helm.frame(gliding: false) }
    }
  }
  let root = CALayer()
  private let done = CALayer(), rest = CAShapeLayer(), lights = CAShapeLayer(), glass = CALayer(), knob = CALayer()
  private var stars: [Int] = [], over = 0
  private var size = CGSize.zero
  /// Where the handle is while it's held, how far from its middle it was taken, and what it has said.
  private var held: CGFloat?, grip: CGFloat = 0, start: CGFloat = 0, moving = false, told: Int?

  nonisolated static let knob: CGFloat = 22
  /// How tall the outline round what you can see is.
  nonisolated static let glass: CGFloat = 34
  private nonisolated static let edge: CGFloat = 4, slack: CGFloat = 3

  init() {
    rest.lineWidth = 2
    rest.lineDashPattern = [6, 4]
    rest.fillColor = nil
    knob.bounds = CGRect(x: 0, y: 0, width: Self.knob, height: Self.knob)
    knob.cornerRadius = Self.knob / 2
    knob.borderWidth = 3
    glass.borderWidth = 2
    glass.cornerRadius = Self.glass / 2
    for part in [rest, done, lights, glass, knob] { root.addSublayer(part) }
    Self.all.add(self)
  }

  var works: Bool { place.total > 1 }
  var holding: Bool { held != nil }
  /// The middle of the handle.
  var x: CGFloat { held ?? x(of: stop) }
  func x(of page: Int) -> CGFloat {
    let part = works ? CGFloat(min(max(page, 1), place.total) - 1) / CGFloat(place.total - 1) : 0
    let along = low + (high - low) * part
    return place.rtl ? size.width - along : along
  }
  func page(at x: CGFloat) -> Int {
    guard works, high > low else { return stop }
    let along = place.rtl ? size.width - x : x
    return 1 + Int((min(1, max(0, (along - low) / (high - low))) * CGFloat(place.total - 1)).rounded())
  }
  private var low: CGFloat { Self.edge + Self.knob / 2 }
  private var high: CGFloat { max(low, size.width - low) }

  func show(_ new: Place) {
    guard new != place else { return }
    let whole = new.total != place.total || new.rtl != place.rtl
    // A jump asks for one page, and the book answers with the two it opened at. The one you asked for is still where you are.
    if chosen == nil, place.from == place.to, new.from < new.to, new.to < new.total, (new.from...new.to).contains(place.from) { chosen = place.from }
    place = new
    if let page = chosen, !sees(page) { chosen = nil }
    if whole { rule() }
    // A finger that's holding it knows better.
    if held == nil { draw(gliding: !whole) }
  }
  func paint(pale: CGColor, lamp: CGColor, scale: CGFloat) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    (done.backgroundColor, rest.strokeColor, knob.borderColor, knob.backgroundColor) = (pale, pale, pale, lamp)
    // A faint pane with a clear edge: you can read it when it's no wider than the handle, and it's still not a light.
    (glass.backgroundColor, glass.borderColor) = (pale.copy(alpha: 0.18), pale.copy(alpha: 0.8))
    lights.fillColor = lamp
    for part in [done, rest, lights, glass, knob] { part.contentsScale = scale }
    CATransaction.commit()
  }
  func fit(_ new: CGSize) {
    guard new != size else { return }
    size = new
    rule()
    draw(gliding: false)
  }
  private func sees(_ page: Int) -> Bool { page >= place.from && page <= place.to }
  private func rule() {
    let line = CGMutablePath()
    // Counted from the far end, so the dashes stay still while the handle passes over them.
    let ends = (Self.edge, max(Self.edge, size.width - Self.edge))
    line.move(to: CGPoint(x: place.rtl ? ends.0 : ends.1, y: size.height / 2))
    line.addLine(to: CGPoint(x: place.rtl ? ends.1 : ends.0, y: size.height / 2))
    rest.path = line
    shine()
  }
  /// A star you left is a small light on the route.
  func mark(_ pages: [Int]) {
    guard pages != stars else { return }
    stars = pages
    shine()
  }
  private func shine() {
    let all = CGMutablePath(), wide: CGFloat = 6
    for page in stars where works && (1...place.total).contains(page) { all.addEllipse(in: CGRect(x: x(of: page) - wide / 2, y: (size.height - wide) / 2, width: wide, height: wide)) }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    lights.path = all
    CATransaction.commit()
  }
  private func draw(gliding: Bool) {
    CATransaction.begin()
    if gliding, !calm() {
      CATransaction.setAnimationDuration(Move.cross.time)
      CATransaction.setAnimationTimingFunction(Move.cross.curve)
    } else {
      CATransaction.setDisableActions(true)
      // One still gliding would trail behind a finger.
      for part in [done, glass, knob] { part.removeAllAnimations() }
    }
    let y = size.height / 2, begin = place.rtl ? size.width - Self.edge : Self.edge
    knob.position = CGPoint(x: x, y: y)
    done.frame = CGRect(x: min(begin, x), y: y - 1, width: abs(x - begin), height: 2)
    glass.frame = pane
    CATransaction.commit()
    if held == nil { rested() }
  }
  private func frame(gliding: Bool) {
    CATransaction.begin()
    CATransaction.setDisableActions(!gliding)
    glass.frame = pane
    CATransaction.commit()
  }
  /// Round everything you can see now. A page is half a step either side of its stop, and it's never tighter than the handle.
  private var pane: CGRect {
    let half = Self.glass / 2, tall = Self.glass
    guard held == nil else { return CGRect(x: x - half, y: (size.height - tall) / 2, width: tall, height: tall) }
    let seen = view ?? Double(place.from) - 1...Double(place.to)
    let ends = [x(at: seen.lowerBound + 0.5), x(at: seen.upperBound + 0.5)]
    let left = max(0, min(ends.min()!, x - half)), right = min(max(size.width, tall), max(ends.max()!, x + half))
    return CGRect(x: left, y: (size.height - tall) / 2, width: right - left, height: tall)
  }
  /// The same as `x(of:)`, between two pages.
  private func x(at page: Double) -> CGFloat {
    let part = works ? CGFloat(min(max(page, 1), Double(place.total)) - 1) / CGFloat(place.total - 1) : 0
    let along = low + (high - low) * part
    return place.rtl ? size.width - along : along
  }

  /* A finger or a pointer. */
  /// Where a pointer is, or nothing once it has gone. Over the handle there's nowhere new to go, but on the way past it
  /// you're still looking.
  func hover(_ at: CGFloat?) {
    let page = at.map { works && held == nil && (over > 0 || abs($0 - x) > Self.knob / 2) ? self.page(at: $0) : 0 } ?? 0
    if page > 0 || over > 0 { ahead(page > 0 ? page : nil, at ?? 0) }
    guard page != over else { return }
    over = page
    hovered(page)
  }
  /// A pointer has gone up from the route, onto the pages over it. They move with it all the way, the same as on the route.
  func reach(_ at: CGPoint) {
    guard over > 0 else { return }
    guard above(at) != .away else { return hover(nil) }
    guard let page = along(at.x), page != over else { return }
    over = page
    hovered(page)
  }
  var looking: Bool { over > 0 }
  /// Taking the handle leaves it where it is. Pressing the route brings it to you. `reach` is how near counts as the handle.
  func press(_ at: CGFloat, reach: CGFloat) {
    guard works, held == nil else { return }
    let now = x
    (start, moving, told) = (at, false, nil)
    grip = abs(at - now) <= reach ? at - now : 0
    held = within(at - grip)
    draw(gliding: grip == 0)
  }
  func move(_ at: CGFloat) {
    guard held != nil else { return }
    moving = moving || abs(at - start) > Self.slack
    guard moving else { return }
    held = within(at - grip)
    draw(gliding: false)
    let page = page(at: x)
    ahead(page, x)
    guard page != told ?? stop else { return }
    told = page
    dragged(page)
  }
  func release() {
    guard held != nil else { return }
    let page = page(at: x), said = told != nil
    (held, told) = (nil, nil)
    ahead(nil, 0)
    if page != stop || said { go(page) } else { draw(gliding: true) }
  }
  /// The system took the finger away, or the controls went, and then there's nobody to tell. Nothing turns.
  func cancel(gone: Bool = false) {
    guard held != nil else { return }
    let said = told != nil
    (held, told) = (nil, nil)
    ahead(nil, 0)
    draw(gliding: true)
    if said, !gone { dropped(stop) }
  }
  private func within(_ x: CGFloat) -> CGFloat { min(high, max(low, x)) }

  /* A voice. */
  /// The next pages you can't see yet, or the ones before. Two pages side by side are one step.
  @discardableResult func step(_ by: Int) -> Bool { jump(to: by > 0 ? place.to + 1 : place.from - 1) }
  @discardableResult func jump(to page: Int) -> Bool {
    guard works, held == nil, page != stop, (1...place.total).contains(page) else { return false }
    go(page)
    return true
  }
  private func go(_ page: Int) {
    // Known here at once, so asking again keeps going before the screen has answered.
    if !sees(page) { (place.from, place.to) = (page, page) }
    chosen = page
    draw(gliding: true)
    dropped(page)
  }
  var says: String { place.to > place.from ? "\(place.from)–\(place.to) of \(place.total)" : "\(stop) of \(place.total)" }
}
