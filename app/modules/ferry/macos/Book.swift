import AppKit

/// A view that counts down from the top, like everything else here.
class Sheet: NSView {
  override var isFlipped: Bool { true }
}
/// Lets a page be dragged a little past its edge, and come back.
private final class Window: NSClipView {
  var loose = false
  override func constrainBoundsRect(_ to: NSRect) -> NSRect { loose ? to : super.constrainBoundsRect(to) }
  func put(_ to: NSPoint) {
    loose = true
    setBoundsOrigin(to)
    loose = false
  }
}
/// Two fingers turn the page, until you've zoomed in. Then they move around it. With Command they look closer, where the
/// pointer is.
private final class Zoom: NSScrollView {
  var swiped: (NSEvent) -> Void = { _ in }
  /// How close it is now, while fingers or a wheel change it, and whether they've finished.
  var felt: (Bool) -> Void = { _ in }
  var twice: (NSPoint) -> Void = { _ in }
  var near: Bool { magnification > 1.01 }
  /// Going by panels, a swipe goes to the next one. Says no if it isn't.
  var flicked: (NSEvent) -> Bool = { _ in false }
  private var resting: Task<Void, Never>?
  override func scrollWheel(with event: NSEvent) {
    if event.modifierFlags.contains(.command) { return roll(event) }
    if flicked(event) { return }
    if near { super.scrollWheel(with: event) } else { swiped(event) }
  }
  private func roll(_ event: NSEvent) {
    // What's left of a push after the fingers have gone isn't somebody looking closer.
    guard event.momentumPhase.isEmpty, let table = documentView else { return }
    setMagnification(Near.rolled(magnification, by: event.scrollingDeltaY, fine: event.hasPreciseScrollingDeltas, Near.book), centeredAt: table.convert(event.locationInWindow, from: nil))
    felt(false)
    // A wheel never says it has stopped.
    resting?.cancel()
    resting = Task { [weak self] in
      try? await Task.sleep(for: .milliseconds(200))
      if !Task.isCancelled { self?.felt(true) }
    }
  }
  override func magnify(with event: NSEvent) {
    super.magnify(with: event)
    felt(event.phase == .ended || event.phase == .cancelled)
  }
  override func smartMagnify(with event: NSEvent) { if let table = documentView { twice(table.convert(event.locationInWindow, from: nil)) } }
}

/// Turns pages on a Mac: a click at the side, the arrow keys, space, or two fingers on the trackpad.
/// Paper that curls is made by a phone, so here it slides.
final class Stage: NSView {
  /// Everything that changes how the book is made. The rest can change while it's open.
  struct Look: Equatable {
    var rows = "", base = "", rtl = false, wide = false, turn = "", end = "", paper = "", before = false, after = false, trim = false, shift = ""
  }
  var opened: (Stage) -> Void = { _ in }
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
  private var flick: CGFloat?

  /// The one that keys go to.
  static weak var front: Stage?
  var fronted: () -> Void = {}
  var keyed = "", keys: [BookKey] = []
  /// Nothing is moving, so a key can take you somewhere else.
  var still: Bool { !busy && pull == nil }

  var look = Look()
  var taps = true
  var jump = -1.0
  /// The first page you can see.
  var at = 1
  private var here = 0
  private(set) var leaves: [Leaf] = []
  private var rows: [[Page]] = []
  var pairing = Pairing()
  /// A page's shape came while another was turning.
  private var late = false
  let pages = Pages()
  private let zoom = Zoom(), clip = Window()
  private let table = Sheet()
  private var shown: LeafView?
  /// The leaf that's coming in beside it, and which way it was asked for.
  private var coming: LeafView?
  private var generation = 0
  private var busy = false
  private var waiting = 0
  /// How far two fingers have pulled the page, and how fast. Nothing, if they aren't.
  private var pull: CGFloat?
  private var speed: CGFloat = 0
  private var pressed: NSPoint?
  /// Where you've dragged a page to that you're close up to, even if that's past its edge.
  private var dragged: NSPoint?
  /// The last click was in the middle, and did what one click does.
  private var once = false

  override init(frame: CGRect) {
    super.init(frame: frame)
    wantsLayer = true
    layer?.masksToBounds = true
    zoom.allowsMagnification = true
    (zoom.minMagnification, zoom.maxMagnification) = (Near.book.lowerBound, Near.book.upperBound)
    (zoom.drawsBackground, zoom.automaticallyAdjustsContentInsets) = (false, false)
    setAccessibilityElement(true)
    setAccessibilityRole(.group)
    setAccessibilityLabel("Comic reader")
    setAccessibilityHelp("Press Return for controls. Use the arrow keys or Space to turn pages.")
    zoom.contentView = clip
    clip.drawsBackground = false
    zoom.documentView = table
    zoom.swiped = { [weak self] in self?.swiped($0) }
    zoom.flicked = { [weak self] in self?.flicked($0) ?? false }
    zoom.twice = { [weak self] in self?.magnify($0) }
    zoom.felt = { [weak self] over in
      guard let self else { return }
      if over, pinchedOut() || zoom.near && Near.rest(zoom.magnification) == 1 { _ = unzoom() } else { tell(zoom.magnification) }
    }
    addSubview(zoom)
    pages.found = { [weak self] in self?.learned($0) }
    pages.shaped = { [weak self] in _ = self?.pairUp() }
  }
  required init?(coder: NSCoder) { nil }

  func close() {
    generation &+= 1
    (busy, waiting, pull) = (false, 0, nil)
    once = false
    table.subviews.forEach { $0.removeFromSuperview() }
    (shown, coming) = (nil, nil)
  }
  func build() {
    close()
    layer?.backgroundColor = paper
    rows = (try? JSONDecoder().decode([[Page]].self, from: Data(look.rows.utf8))) ?? []
    rows = pairing.open(rows, shift: look.shift)
    guard !rows.isEmpty else { return }
    (pages.base, pages.trims, pages.rtl) = (look.base, look.trim, look.rtl)
    leaves = made()
    turn(to: leaf(with: at), animated: false)
    opened(self)
  }
  private func made() -> [Leaf] {
    Leaf.all(rows, wide: look.wide, sides: false, rtl: look.rtl, before: look.before, after: look.after)
  }
  /// What's on the screen, if it's pages and you haven't zoomed in on them.
  var spread: Spread? {
    zoom.near ? nil : open
  }
  /// The same, however close you are.
  private var open: Spread? { spread(at: here) }
  func spread(at index: Int) -> Spread? {
    guard leaves.indices.contains(index), case .pages(let slots) = leaves[index].kind else { return nil }
    return Spread(slots: pages.trimmed(slots), leaves: leaves, rtl: look.rtl, light: look.paper == "white", base: look.base)
  }
  var leafHere: Int { here }
  var leafStep: Int { 1 }
  var nearness: CGFloat { zoom.magnification }
  func hands() {}
  var there: Bool { window != nil && !isHiddenOrHasHiddenAncestor }
  private var paper: CGColor { CGColor(gray: look.paper == "white" ? 1 : 0, alpha: 1) }

  override func layout() {
    super.layout()
    guard zoom.frame.size != bounds.size else { return }
    fit()
    zoom.frame = bounds
    table.frame = bounds
    shown?.frame = table.bounds
    // A page that was half way in when the window changed starts from its own place again.
    coming?.frame.size = table.bounds.size
    arrive(coming?.index ?? here, animated: false)
  }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    window?.makeFirstResponder(self)
  }
  override func becomeFirstResponder() -> Bool {
    if Self.front !== self { (Self.front = self, fronted()) }
    return true
  }

  private func make(_ index: Int) -> LeafView? {
    guard leaves.indices.contains(index) else { return nil }
    let leaf = LeafView(leaf: leaves[index], index: index, pages: pages, words: look.end, dark: look.paper != "white")
    leaf.frame = table.bounds
    table.addSubview(leaf)
    return leaf
  }
  /// Which side the leaf at `index` comes in from: 1 is the right.
  private func side(_ index: Int) -> CGFloat { (index > here) == look.rtl ? -1 : 1 }

  func turn(to index: Int, animated: Bool) {
    guard !leaves.isEmpty else { return }
    // From one panel to the next, the page turns while you're on your way there.
    let passing = panels.on && animated
    if !passing { fit() }
    let index = min(max(0, index), leaves.count - 1)
    guard animated, index != here, shown != nil, let next = make(index) else {
      // At the very first or last leaf there's nowhere to go.
      if animated { return panels.way = 1 }
      close()
      shown = make(index)
      here = index
      return settled()
    }
    let still = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    coming = next
    if look.turn == "none" || passing && still { return land(index) }
    if passing { arrive(index, animated: true) }
    if look.turn == "fade" || still {
      next.alphaValue = 0
      move({ next.animator().alphaValue = 1 }) { self.land(index) }
    } else {
      next.frame.origin.x = side(index) * (table.bounds.width + Self.gap)
      slide(index)
    }
  }
  private static let gap: CGFloat = 16
  private func slide(_ index: Int) {
    let way = side(index)
    move({
      self.coming?.animator().setFrameOrigin(.zero)
      self.shown?.animator().setFrameOrigin(NSPoint(x: -way * (self.table.bounds.width + Self.gap), y: 0))
    }) { self.land(index) }
  }
  private func move(_ what: @escaping () -> Void, then: @escaping @MainActor @Sendable () -> Void) {
    busy = true
    let mine = generation
    NSAnimationContext.runAnimationGroup { how in
      (how.duration, how.timingFunction) = (Move.dock.time, Move.dock.curve)
      what()
    } completionHandler: {
      // A jump can replace the pages without changing the chapter or its settings.
      MainActor.assumeIsolated { if self.generation == mine, self.busy { then() } }
    }
  }
  private func land(_ index: Int) {
    guard let next = coming else { return }
    shown?.removeFromSuperview()
    (shown, coming, here, busy) = (next, nil, index, false)
    (next.frame, next.alphaValue) = (table.bounds, 1)
    settled(animated: look.turn != "none")
    let more = waiting
    waiting = 0
    if more != 0 { if panels.on { skip(more) } else { turn(to: here + more, animated: false) } }
  }
  /// Somebody pressing quickly is never held up. What they pressed while a page was turning happens at once afterwards.
  func step(_ by: Int) {
    if !panels.on { fit() }
    if busy { waiting += by } else if pull == nil, !pass(by) { turn(to: here + by, animated: true) }
  }
  /// An online chapter only knows each page's shape when it arrives, so the pages after it may pair up another way. What's in
  /// front of you stays, unless it's two pages that can't share. Says whether the screen changed.
  private func pairUp() -> Bool {
    guard look.wide, shown != nil, leaves.indices.contains(here) else { return false }
    late = busy || pull != nil
    guard !late, let new = pairing.again(), new.map(\.count) != rows.map(\.count) else { return false }
    let (was, left) = (leaves[here].pages, leaves.count - here)
    rows = new
    leaves = made()
    let index = !was.isEmpty ? leaf(with: at) : here == 0 ? 0 : leaves.count - left
    if leaves[index].pages != was {
      turn(to: index, animated: false)
      return true
    }
    here = index
    shown?.index = index
    ahead()
    return false
  }
  private func settled(animated: Bool = false) {
    if late {
      // Coming back to a pair that can't stay together, you see its second page first.
      let numbers = leaves[here].pages
      if let first = numbers.min(), let last = numbers.max() { at = at > last ? last : first }
      if look.wide { pairing.saw(numbers) }
      if pairUp() { return }
    }
    if case .beyond(let way) = leaves[here].kind { return beyond(way) }
    arrive(here, animated: animated)
    let numbers = leaves[here].pages
    if let first = numbers.min(), let last = numbers.max() {
      at = first
      if look.wide { pairing.saw(numbers) }
      turned(first, last)
    }
    ahead()
  }
  private func ahead() {
    let (place, mine) = (here, generation)
    pages.around(leaves, here..<here + 1) { [weak self] in self?.here == place && self?.generation == mine }
  }

  /// One swipe is one panel, however far it goes.
  private func flicked(_ event: NSEvent) -> Bool {
    guard panels.on, !loose else { return false }
    if event.phase == .began { flick = 0 }
    guard event.momentumPhase.isEmpty, let far = flick, abs(event.scrollingDeltaX) > abs(event.scrollingDeltaY) else { return true }
    flick = far + event.scrollingDeltaX
    if let now = flick, abs(now) > 30 {
      flick = nil
      step((now < 0) == look.rtl ? -1 : 1)
    }
    return true
  }
  /* Two fingers. The page follows them, and lets go when they do. */
  private func swiped(_ event: NSEvent) {
    // What's left of a push after the fingers have gone.
    guard event.momentumPhase.isEmpty else { return }
    if event.phase == .began || event.phase == .changed, pull == nil {
      guard !busy, abs(event.scrollingDeltaX) > abs(event.scrollingDeltaY) else { return }
      pull = 0
    }
    guard var far = pull else { return }
    if event.phase == .ended || event.phase == .cancelled { return letGo(event.phase == .ended) }
    far += event.scrollingDeltaX
    speed = speed * 0.6 + event.scrollingDeltaX * 0.4
    pull = far
    let way = far < 0 ? 1 : -1, index = here + (look.rtl ? -way : way)
    if far != 0, coming?.index != index {
      coming?.removeFromSuperview()
      coming = make(index)
    }
    // It gives a little where there's nothing more, so you can feel that's the end.
    let shift = coming == nil ? far * 0.25 : far
    shown?.setFrameOrigin(NSPoint(x: shift, y: 0))
    coming?.setFrameOrigin(NSPoint(x: shift + CGFloat(way) * (table.bounds.width + Self.gap), y: 0))
  }
  private func letGo(_ meant: Bool) {
    guard let far = pull else { return }
    let quick = abs(speed) > 6 && (speed < 0) == (far < 0)
    pull = nil
    speed = 0
    if meant, let index = coming?.index, quick || abs(far) > table.bounds.width * 0.3 { return slide(index) }
    let back = (far < 0 ? 1 : -1) * (table.bounds.width + Self.gap)
    move({
      self.shown?.animator().setFrameOrigin(.zero)
      self.coming?.animator().setFrameOrigin(NSPoint(x: back, y: 0))
    }) {
      self.coming?.removeFromSuperview()
      (self.coming, self.busy) = (nil, false)
      if self.late { _ = self.pairUp() }
      let more = self.waiting
      self.waiting = 0
      if more != 0 { self.turn(to: self.here + more, animated: false) }
    }
  }

  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { false }
  override func mouseDown(with event: NSEvent) {
    guard bounds.contains(convert(event.locationInWindow, from: nil)) else { return }
    window?.makeFirstResponder(self)
    pressed = event.locationInWindow
  }
  /// Zoomed in, the page goes where you drag it.
  override func mouseDragged(with event: NSEvent) {
    guard zoom.near, pressed != nil else { return }
    let at = dragged ?? clip.bounds.origin
    let to = NSPoint(x: at.x - event.deltaX / zoom.magnification, y: at.y - event.deltaY / zoom.magnification)
    let edge = clip.constrainBoundsRect(CGRect(origin: to, size: clip.bounds.size)).origin
    dragged = to
    // It gives a little past its edge, like a page that has nothing after it.
    clip.put(NSPoint(x: edge.x + (to.x - edge.x) * 0.25, y: edge.y + (to.y - edge.y) * 0.25))
  }
  /// Let go past its edge, it comes back.
  private func settle() {
    guard dragged != nil else { return }
    dragged = nil
    let to = clip.constrainBoundsRect(clip.bounds).origin
    guard hypot(to.x - clip.bounds.minX, to.y - clip.bounds.minY) > 0.1 else { return }
    guard !Self.calm else { return clip.put(to) }
    NSAnimationContext.runAnimationGroup { how in
      (how.duration, how.timingFunction) = (Move.cross.time, Move.cross.curve)
      clip.animator().setBoundsOrigin(to)
    }
  }
  override func mouseUp(with event: NSEvent) {
    guard let from = pressed else { return }
    pressed = nil
    settle()
    let to = event.locationInWindow
    guard hypot(to.x - from.x, to.y - from.y) < 5 else { return }
    if event.modifierFlags.contains(.control) { return ask(table.convert(to, from: nil).x) }
    let point = convert(to, from: nil), side = zoom.near && !panels.on ? 0 : zone(point.x)
    let second = once && event.clickCount == 2
    once = false
    if side != 0 { return step(look.rtl ? -side : side) }
    // Nothing waits to see if a second click is coming. If one does, it takes back what the first did.
    if second {
      middle("twice")
      return magnify(table.convert(to, from: nil))
    }
    once = true
    middle("")
  }
  private func magnify(_ point: NSPoint, first: Bool = false) {
    if enter(at: first ? nil : point) { return }
    if unzoom() { return }
    let closer = spread?.closer(in: table.bounds) ?? (by: 1, middle: nil)
    near(closer.by, NSPoint(x: closer.middle ?? point.x, y: point.y))
  }
  /// Every page starts as it fits, however you got to it.
  private func fit() {
    go((1, table.bounds), animated: false)
    tell(1, aloud: false)
  }
  /// This is the one thing that moves what you see. It's the clip that's animated because that can be stopped: an animated
  /// `magnify` or `setMagnification` carries on underneath, and ends up where it was going.
  func go(_ to: (near: CGFloat, seen: CGRect), animated: Bool) {
    let clip = zoom.contentView, slow = animated && !Self.calm
    NSAnimationContext.runAnimationGroup { how in
      (how.duration, how.timingFunction) = (slow ? Move.cross.time : .zero, Move.cross.curve)
      clip.animator().bounds = to.seen
    }
    if slow { return }
    clip.bounds = to.seen
    zoom.reflectScrolledClipView(clip)
  }
  /// What's at the point stays where it is.
  private func near(_ by: CGFloat, _ point: NSPoint) {
    tell(by)
    let room = table.bounds.size, now = zoom.contentView.bounds, size = CGSize(width: room.width / by, height: room.height / by)
    func start(_ point: CGFloat, _ from: CGFloat, _ far: CGFloat, _ size: CGFloat, _ room: CGFloat) -> CGFloat {
      min(max(0, point - (point - from) * size / max(1, far)), room - size)
    }
    go((by, CGRect(origin: CGPoint(x: start(point.x, now.minX, now.width, size.width, room.width), y: start(point.y, now.minY, now.height, size.height, room.height)), size: size)), animated: true)
  }
  /// Nothing animated ever arrives while the screen is off, so then it goes straight there.
  private static var calm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion || CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
  override func rightMouseDown(with event: NSEvent) { ask(table.convert(event.locationInWindow, from: nil).x) }
  override func accessibilityPerformPress() -> Bool { middle(""); return true }
  override func accessibilityPerformShowMenu() -> Bool {
    // A cover can be on either side. A blank slot or an unsupported page has no menu.
    guard let page = open?.slots.compactMap(\.page).filter(\.opens).min(by: { $0.at < $1.at }) else { return false }
    held(page.at)
    return true
  }
  private func ask(_ x: CGFloat) {
    if let page = open?.page(at: x, of: table.bounds.width), page.opens { held(page.at) }
  }

  override var acceptsFirstResponder: Bool { true }
  override func keyDown(with event: NSEvent) {
    let chord = event.chord
    guard let key = keys.first(where: { $0.chord == chord }) else { return super.keyDown(with: event) }
    press(key, repeated: event.isARepeat)
  }
  func read(_ by: Int) {
    if !pan(0, CGFloat(by)), shown?.scrollEnding(by) != true { step(by) }
  }
  /// Moves around a page you've zoomed in on, most of a screen at a time. Says no once there's no more of it that way.
  func pan(_ x: CGFloat, _ y: CGFloat) -> Bool {
    guard zoom.near, !panels.on else { return false }
    let clip = zoom.contentView, at = clip.bounds
    let to = clip.constrainBoundsRect(at.offsetBy(dx: x * at.width * 0.6, dy: y * at.height * 0.6)).origin
    guard hypot(to.x - at.minX, to.y - at.minY) > 1 else { return false }
    clip.scroll(to: to)
    zoom.reflectScrolledClipView(clip)
    return true
  }
  func unzoom() -> Bool {
    // Or it's only just on its way in.
    let left = panels.leave()
    guard zoom.near || told > 100 else { return left }
    let clip = zoom.contentView.bounds
    near(1, NSPoint(x: clip.midX, y: clip.midY))
    return true
  }
  /// To the next stop that way. The middle of what you're looking at stays there.
  func closer(_ on: Bool) {
    let clip = zoom.contentView.bounds
    // From where it's going, so quick presses add up.
    near(Near.stop(CGFloat(told) / 100, closer: on, Near.book), NSPoint(x: clip.midX, y: clip.midY))
  }
  /// As close as a double click goes, in the middle.
  func closest() { magnify(NSPoint(x: table.bounds.midX, y: table.bounds.midY), first: true) }
  /// Moves to a part of a page and fills the screen with it. `part` is from 0 to 1 of the whole drawing, across and down from
  /// its top left. Says no if that page isn't on the screen. The next turn puts the page back as it fits.
  func look(at page: Int, _ part: CGRect, animated: Bool) -> Bool {
    guard !busy, pull == nil, let place = open?.place(of: page, part, in: table.bounds) else { return false }
    let to = Near.look(at: place, in: table.bounds.size)
    tell(to.near, aloud: false)
    go(to, animated: animated)
    return true
  }
  func announce(_ says: String) {
    NSAccessibility.post(element: self, notification: .announcementRequested, userInfo: [.announcement: says, .priority: NSAccessibilityPriorityLevel.medium.rawValue])
  }
}
