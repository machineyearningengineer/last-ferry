import AppKit
import ExactAppModules

/// Anything whose ring isn't round all of it.
@MainActor protocol Ringed: NSView { var ring: NSRect { get } }

/// What the keyboard is on. Arrows go to whatever is nearest that way, on every screen and in every menu and sheet, so none
/// of them has to know its own order. Exact keeps the list of what can be reached, and leaves out what's covered.
@MainActor final class Steer {
  static let shared = Steer()

  struct Coat: Equatable { var line = "", edge = "", round: CGFloat = 0 }
  var paint = Coat() { didSet { if paint != oldValue { draw() } } }

  private let ring = Halo()
  private var watched: [ObjectIdentifier: NSKeyValueObservation] = [:]
  private var notes: [any NSObjectProtocol] = []
  private var heard: Any?
  /// The ring is for somebody using keys. A click puts it away.
  private(set) var keyed = false
  /// Looking for what can be reached moves the focus for a moment. Nobody needs to see that.
  private var looking = false
  /// Told what was pressed, or that Tab went somewhere.
  var felt: (@MainActor (String) -> Void)?
  /// What was on before, newest last, so coming back to a page finds your place.
  private var trail: [String] = []
  /// Where you were in each part of the window.
  private var kept: [String: String] = [:]

  func start() {
    guard heard == nil else { return }
    heard = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .rightMouseDown]) { [weak self] event in
      self?.keyed = event.type == .keyDown
      if event.type == .keyDown { self?.mend() }
      if event.type == .leftMouseDown { self?.pressed(event) }
      // Words being typed have the window to themselves.
      if event.type == .keyDown, self?.window?.firstResponder is NSText { self?.felt?("typing") }
      if event.type == .keyDown, self?.tab(event) == true || self?.typed(event) == true { return nil }
      self?.draw()
      return event
    }
    let center = NotificationCenter.default
    for name in [NSWindow.didBecomeKeyNotification, NSWindow.didUpdateNotification] {
      notes.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] note in
        let window = note.object as? NSWindow
        MainActor.assumeIsolated { window.map { self?.follow($0) } }
      })
    }
  }
  /// A view that had the keys can go away with them, as a book does when it closes, and then the window keeps them to itself
  /// and nothing answers. The page gets them back before the next one lands.
  private func mend() {
    if let window, window.firstResponder === window { window.makeFirstResponder(root(window)) }
  }
  private func follow(_ window: NSWindow) {
    guard window === self.window else { return }
    if watched[ObjectIdentifier(window)] == nil {
      watched = watched.filter { id, _ in NSApp.windows.contains { ObjectIdentifier($0) == id } }
      watched[ObjectIdentifier(window)] = window.observe(\.firstResponder) { [weak self] _, _ in
        MainActor.assumeIsolated { self?.draw() }
      }
    }
    draw()
  }

  /// Tab passes over buttons on a Mac, unless a setting for the whole Mac says otherwise, and then it stops at every one as
  /// the Mac does. Here it goes from one part of the window to the next, and the arrows go about inside it.
  private func tab(_ event: NSEvent) -> Bool {
    guard event.keyCode == 48, !NSApp.isFullKeyboardAccessEnabled, (event.window ?? window) === window, !(window?.firstResponder is Stage),
          event.modifierFlags.isDisjoint(with: [.command, .control, .option]) else { return false }
    let way = event.modifierFlags.contains(.shift) ? "part-back" : "part-on"
    felt?(way)
    return go(way)
  }
  /// The nearest thing with a name to where the pointer is.
  private func pressed(_ event: NSEvent) {
    guard let window, event.window === window, let all = window.contentView else { return }
    var view = all.hitTest(all.superview?.convert(event.locationInWindow, from: nil) ?? event.locationInWindow)
    while let one = view, one.accessibilityIdentifier().isEmpty { view = one.superview }
    felt?(view?.accessibilityIdentifier() ?? "")
  }

  /// Down from what you typed goes to what it found, and so does Return in a search. Escape leaves what you're typing in, and the
  /// next one goes on from there, so a search keeps its words until then. In a sheet it closes the sheet.
  private func typed(_ event: NSEvent) -> Bool {
    guard let window, (event.window ?? window) === window else { return false }
    // A slider would keep up and down to itself, and there'd be no way off it.
    if window.firstResponder is NSSlider, let way = [NSEvent.SpecialKey.upArrow: "up", .downArrow: "down", .leftArrow: "left", .rightArrow: "right"][event.specialKey ?? .f1] { return go(way) }
    guard let words = window.firstResponder as? NSTextView, words.isFieldEditor, !words.hasMarkedText(),
          event.modifierFlags.isDisjoint(with: [.command, .control, .option, .shift]) else { return false }
    let name = (words.delegate as? NSView)?.accessibilityIdentifier() ?? ""
    let search = name.hasPrefix("search") || name.hasPrefix("seek")
    switch event.specialKey {
    case .downArrow: return go("into")
    case .carriageReturn, .enter: return search && !words.string.isEmpty && go("into")
    case _ where event.keyCode == 53 && window.sheetParent == nil: return window.makeFirstResponder(root(window))
    default: return false
    }
  }

  /// The window that's being used, or the sheet in front of it.
  private var window: NSWindow? {
    let all = NSApp.windows.filter { $0.styleMask.contains(.titled) }
    return all.last { $0.isVisible && $0.sheetParent != nil } ?? all.first { $0.sheetParent == nil && $0.titleVisibility == .hidden }
  }
  /// Where Exact's order begins. It can be inside the window's own view, but in a sheet it's that view itself.
  private func root(_ window: NSWindow) -> NSView? { (window.sheetParent == nil ? window.initialFirstResponder : nil) ?? window.contentView }
  private var on: NSView? {
    guard let view = window?.firstResponder as? NSView, view.window != nil, !(view is Stage), !(view is NSText), !view.isHiddenOrHasHiddenAncestor,
          view.acceptsFirstResponder, !fills(view) else { return nil }
    return view
  }
  /// The page itself, or what closes a menu when you press beside it.
  private func fills(_ view: NSView) -> Bool {
    guard let all = window?.contentView else { return true }
    return !(view is any Ringed) && view.bounds.width >= all.bounds.width * 0.98 && view.bounds.height >= all.bounds.height * 0.9
  }

  /// Whether the ring is on a control, and not on something in a list.
  var ringed: Bool { keyed && on != nil && on?.enclosingScrollView == nil }

  func draw() {
    guard !looking else { return }
    // The caret is the colour of what you're typing. A Mac's own is its accent, which isn't one of ours.
    if let words = window?.firstResponder as? NSTextView, let ink = words.textColor, words.insertionPointColor != ink { words.insertionPointColor = ink }
    guard keyed, let view = on, !paint.line.isEmpty else { return ring.leave() }
    // A field marks itself, with `Lit`. Exact draws the system's own ring round a button, and this one takes its place.
    if view.focusRingType != .none { view.focusRingType = .none }
    let place = view.enclosingScrollView?.documentView ?? view.window?.contentView
    guard let place else { return ring.leave() }
    let all = (view as? any Ringed)?.ring ?? view.bounds
    let room = room(view, all)
    ring.show(round: place.convert(all, from: view).insetBy(dx: -room, dy: -room), on: place, paint)
  }

  /// Clear of what it's round, unless that would take it over the edge of the card or the list it's in.
  private func room(_ view: NSView, _ all: NSRect) -> CGFloat {
    // 8 in all with its lines, which is the least there is round anything at the top of a page.
    var most: CGFloat = 5, above = view.superview
    while let one = above, !fills(one) {
      if one is NSClipView || one.layer.map({ $0.cornerRadius > 0 && ($0.masksToBounds || $0.backgroundColor != nil) }) == true {
        let at = one.convert(all, from: view)
        most = min(most, at.minX - one.bounds.minX - 4, one.bounds.maxX - at.maxX - 4)
      }
      above = one.superview
    }
    return max(-4, most)
  }

  /* Moving. */
  func go(_ way: String) -> Bool {
    if let stage = Stage.front, stage.there, stage.does(way) { return true }
    guard let window else { return false }
    keyed = true
    if let flow = window.firstResponder as? FlowStage, flow.steer(way) { return true }
    if let slider = window.firstResponder as? NSSlider, way == "left" || way == "right" {
      // A twentieth of the way at a time, or its own step if that's more.
      let step = max(slider.altIncrementValue, (slider.maxValue - slider.minValue) / 20)
      slider.doubleValue += way == "left" ? -step : step
      return slider.sendAction(slider.action, to: slider.target)
    }
    switch way {
    case "up", "down", "left", "right": return move(way, tries: 3)
    case "page-up": return turn(-1)
    case "page-down": return turn(1)
    case "top": return end(first: true)
    case "bottom": return end(first: false)
    case "act": return act()
    case "side-first", "side-last", "side-none":
      let sides = stages(window.contentView).sorted { rect($0).minX < rect($1).minX }
      // A strip isn't a view of ours, so its keys are heard by the page.
      let side = way == "side-none" ? nil : way == "side-first" ? sides.first : sides.last
      Stage.front = side
      return window.makeFirstResponder(side ?? root(window))
    case "next", "back", "part-on", "part-back": return along(way == "next" || way == "part-on" ? 1 : -1, parts: way.hasPrefix("part"))
    default: return enter(fresh: true)
    }
  }
  private func stages(_ view: NSView?) -> [Stage] {
    guard let view else { return [] }
    return view is Stage ? [view as! Stage] : view.subviews.flatMap(stages)
  }
  /// To the next part, and to where you were in it. A menu or a sheet is all one part, so there it's the next thing.
  private func along(_ way: Int, parts: Bool) -> Bool {
    if parts, NSApp.isFullKeyboardAccessEnabled { return false }
    let all = places()
    guard !all.isEmpty else { return false }
    // What's being typed in is a place as well.
    let here = on ?? ((window?.firstResponder as? NSText)?.delegate as? NSView)
    let named = all.map(part), at = here.flatMap(all.firstIndex)
    var order: [String] = []
    for one in named where !order.contains(one) { order.append(one) }
    guard parts, order.count > 1, !order.contains("") else {
      return land(all[at.map { ($0 + way + all.count) % all.count } ?? (way > 0 ? 0 : all.count - 1)])
    }
    guard let at, let now = order.firstIndex(of: named[at]) else { return enter() }
    if let name = here?.accessibilityIdentifier(), !name.isEmpty { kept[named[at]] = name }
    let to = order[(now + way + order.count) % order.count]
    let mine = zip(all, named).filter { $0.1 == to }.map(\.0)
    // Your place, or somewhere to begin.
    let one = mine.first { !$0.accessibilityIdentifier().isEmpty && $0.accessibilityIdentifier() == kept[to] }
    return (one ?? first(mine.filter(shown)) ?? mine.first).map(land) ?? false
  }
  /// The part of the window something's in: a list, the sidebar, what's open beside it, or else the bar along the top with its
  /// filters. Nothing, in front of the page.
  private func part(_ view: NSView) -> String {
    var last: NSView?, above = view.superview
    while let one = above, one.accessibilityIdentifier() != "app" {
      if one.accessibilityIdentifier().hasSuffix("-sheet") { return "" }
      if !one.accessibilityIdentifier().isEmpty { last = one }
      above = one.superview
    }
    guard above != nil else { return "" }
    return last.map { $0 is NSScrollView || ["docked", "side-two"].contains($0.accessibilityIdentifier()) ? $0.accessibilityIdentifier() : "bar" } ?? "bar"
  }
  private func land(_ view: NSView) -> Bool {
    guard view.window?.makeFirstResponder(view) == true else { return false }
    // Enough room round it that you can see there's more.
    view.scrollToVisible(view.bounds.insetBy(dx: -24, dy: -24))
    let name = view.accessibilityIdentifier()
    if !name.isEmpty { trail = trail.filter { $0 != name }.suffix(40) + [name] }
    draw()
    soon { self.draw() }
    return true
  }
  /// Somewhere to begin: where you were, or else the first thing that can be seen on the page itself.
  private func enter(fresh: Bool = false) -> Bool {
    let seen = places().filter { shown($0) }
    if !fresh, let was = trail.reversed().lazy.compactMap({ name in seen.first { $0.accessibilityIdentifier() == name } }).first { return land(was) }
    let rows = seen.filter { $0.enclosingScrollView != nil }
    let main = rows.max { size($0) < size($1) }?.enclosingScrollView
    return (first(rows.filter { $0.enclosingScrollView === main }) ?? seen.first).map(land) ?? false
  }
  /// On a series that's what starts you reading, and not its cover.
  private func first(_ some: [NSView]) -> NSView? { some.first { $0.accessibilityIdentifier() == "begin" } ?? some.first }
  private func size(_ view: NSView) -> CGFloat { view.enclosingScrollView.map { $0.bounds.width * $0.bounds.height } ?? 0 }

  private func move(_ way: String, tries: Int) -> Bool {
    guard let on else { return enter() }
    let from = rect(on)
    let to = places().filter { $0 !== on && !$0.isDescendant(of: on) }
      .compactMap { view in Self.far(from, rect(view), way).map { (view, $0) } }.min { $0.1 < $1.1 }?.0
    if let to { return land(to) }
    // A long list only makes the rows near the screen. Bring some more, then look again.
    guard tries > 0, way == "up" || way == "down", let list = on.enclosingScrollView, scroll(list, by: (way == "down" ? 1 : -1) * list.contentView.bounds.height / 2) else { return false }
    soon { _ = self.move(way, tries: tries - 1) }
    return true
  }
  /// How far it is that way, or nothing if it isn't. Being off to one side counts for more than being further on, and along a
  /// row anything that's in it comes before what's above or below.
  nonisolated static func far(_ a: CGRect, _ b: CGRect, _ way: String) -> CGFloat? {
    let upright = way == "up" || way == "down"
    let (a, b) = upright ? (a, b) : (CGRect(x: a.minY, y: a.minX, width: a.height, height: a.width), CGRect(x: b.minY, y: b.minX, width: b.height, height: b.width))
    let on = way == "down" || way == "right"
    let gap = on ? b.minY - a.maxY : a.minY - b.maxY, slack = min(a.height, b.height) / 3
    guard gap > -slack, on ? b.midY > a.midY : b.midY < a.midY else { return nil }
    let aside = max(0, max(b.minX - a.maxX, a.minX - b.maxX))
    return (upright || aside == 0 ? 0 : 4000) + max(0, gap) + aside * 3 + abs(b.minX - a.minX) / 4
  }
  private func turn(_ way: CGFloat) -> Bool {
    guard let on, let list = on.enclosingScrollView else { return enter() }
    let was = rect(on), at = CGPoint(x: was.midX, y: was.midY)
    guard scroll(list, by: way * list.contentView.bounds.height * 0.85) else { return end(first: way < 0) }
    soon {
      let near = self.places().filter { $0.enclosingScrollView === list && self.shown($0) }
        .min { self.apart(at, self.rect($0)) < self.apart(at, self.rect($1)) }
      _ = near.map(self.land)
    }
    return true
  }
  private func apart(_ p: CGPoint, _ r: CGRect) -> CGFloat { hypot(p.x - r.midX, p.y - r.midY) }
  private func end(first: Bool) -> Bool {
    let from = on.map(rect)?.minX ?? 0
    let list = on?.enclosingScrollView ?? places().max { size($0) < size($1) }?.enclosingScrollView
    guard let list else { return enter() }
    _ = scroll(list, by: first ? -1e7 : 1e7)
    // The end of a long list is a guess until its rows are made, so it goes there twice.
    soon {
      _ = self.scroll(list, by: first ? -1e7 : 1e7)
      self.soon {
        // In the column you were in, or as near to it as that row goes.
        let all = self.places().filter { $0.enclosingScrollView === list }.map { (view: $0, at: self.rect($0)) }
        guard let far = first ? all.map(\.at.midY).min() : all.map(\.at.midY).max() else { return }
        _ = all.filter { abs($0.at.midY - far) < 24 }.min { abs($0.at.minX - from) < abs($1.at.minX - from) }.map { self.land($0.view) }
      }
    }
    return true
  }
  /// The same as pressing it with the other button.
  private func act() -> Bool {
    guard let on, let window = on.window else { return enter() }
    let at = on.convert(CGPoint(x: min(on.bounds.midX, 40), y: min(on.bounds.midY, 40)), to: nil)
    guard let press = NSEvent.mouseEvent(with: .rightMouseDown, location: at, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
      windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1) else { return false }
    pointed = at
    on.rightMouseDown(with: press)
    return true
  }
  /// Where a menu opened with a key hangs, until something is pressed with a pointer.
  private var pointed: CGPoint?
  var place: CGPoint? { keyed ? pointed : nil }

  private func soon(_ then: @escaping @MainActor @Sendable () -> Void) {
    Task {
      try? await Task.sleep(for: .milliseconds(70))
      then()
    }
  }
  private func scroll(_ list: NSScrollView, by far: CGFloat) -> Bool {
    let clip = list.contentView, was = clip.bounds.origin
    let to = clip.constrainBoundsRect(CGRect(origin: CGPoint(x: was.x, y: was.y + far), size: clip.bounds.size)).origin
    guard abs(to.y - was.y) > 1 else { return false }
    clip.scroll(to: to)
    list.reflectScrolledClipView(clip)
    return true
  }

  /* What can be reached. */
  private func rect(_ view: NSView) -> CGRect {
    // Down the page is up in number, like everything else here.
    let all = view.convert((view as? any Ringed)?.ring ?? view.bounds, to: nil), tall = view.window?.frame.height ?? 0
    return CGRect(x: all.minX, y: tall - all.maxY, width: all.width, height: all.height)
  }
  private func shown(_ view: NSView) -> Bool {
    let seen = view.visibleRect
    return seen.width * seen.height > view.bounds.width * view.bounds.height / 2
  }
  /// Exact works out its order when somebody presses Tab, so this does, and then puts the focus back. The buttons in the title
  /// bar aren't in it. Those have keys of their own.
  private func places() -> [NSView] {
    guard let window, let page = root(window) else { return [] }
    // Words being typed are in an editor the window lends out, so it's the box they're for that gets them back.
    let was = (window.firstResponder as? NSText).flatMap { $0.delegate as? NSView } ?? window.firstResponder
    looking = true
    window.selectKeyView(following: page)
    var all: [NSView] = [], met: Set<ObjectIdentifier> = [], next = page.nextKeyView
    while let view = next, view !== page, met.insert(ObjectIdentifier(view)).inserted {
      all.append(view)
      next = view.nextKeyView
    }
    window.makeFirstResponder(was)
    looking = false
    if let flow = FlowStage.front, flow.window === window, !flow.ring.isEmpty, !all.contains(flow) { all.append(flow) }
    return all.filter { !fills($0) && $0.window === window && !$0.isHiddenOrHasHiddenAncestor && $0.bounds.width > 2 && !($0 is Stage) }
  }
}

/// Two lines, so it's there on paper, on the night and over somebody's picture. It moves with whatever it's drawn on.
@MainActor private final class Halo: NSView {
  private let line = CAShapeLayer(), edge = CAShapeLayer()
  private var worn = (paint: Steer.Coat(), dark: false)
  init() {
    super.init(frame: .zero)
    wantsLayer = true
    clipsToBounds = false
    for one in [edge, line] {
      one.fillColor = nil
      layer?.addSublayer(one)
    }
    (line.lineWidth, edge.lineWidth) = (3, 6)
    layer?.zPosition = 1e6
    setAccessibilityElement(false)
  }
  required init?(coder: NSCoder) { nil }
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }

  func show(round what: NSRect, on place: NSView, _ paint: Steer.Coat) {
    let dark = place.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
    // The page puts its own things in order after it's drawn, which can leave this underneath.
    let top = superview === place && place.subviews.last === self
    guard !top || frame != what || worn != (paint, dark) else { return }
    worn = (paint, dark)
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    if !top { place.addSubview(self) }
    frame = what
    let round = min(paint.round, min(what.width, what.height) / 2)
    let path = CGPath(roundedRect: CGRect(origin: .zero, size: what.size), cornerWidth: round, cornerHeight: round, transform: nil)
    for (one, colour) in [(line, paint.line), (edge, paint.edge)] { (one.path, one.strokeColor) = (path, Paint.read(colour, dark: dark)) }
    CATransaction.commit()
  }
  func leave() { if superview != nil { removeFromSuperview() } }
}

/// Wears the theme's colours. It draws nothing itself.
final class FocusRing: LocalFerry_FocusRing {
  private let spot = ExactNativeView()
  override var view: ExactNativeView { spot }
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    Steer.shared.felt = { [weak self] in try? self?.emitFelt($0) }
  }
  override func update(_ props: Props) {
    Steer.shared.paint = Steer.Coat(line: props.line, edge: props.edge, round: CGFloat(Double(props.round.dropLast(2)) ?? 0))
  }
}
