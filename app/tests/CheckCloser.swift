import AppKit

enum Table { @MainActor static var calm = false }
@MainActor final class Strip {
  let slip = Slip()
  var list = "strip", share: CGFloat = 0.7
}
final class Slip: NSView {
  weak var pages: NSScrollView?
  func list(_ name: String) -> NSScrollView? { pages }
}
final class Long: NSView { override var isFlipped: Bool { true } }
extension NSScrollView {
  func all(named start: String) -> [NSView] { documentView!.subviews.filter { $0.accessibilityIdentifier().hasPrefix(start) } }
}

/// The part of a strip under your fingers stays under them, whether its pages are laid out smaller or the list is drawn bigger.
@main @MainActor struct CheckCloser {
  static let pages = NSScrollView(frame: CGRect(x: 0, y: 0, width: 1000, height: 800)), strip = Strip(), fit: CGFloat = 0.7
  static var rows: [Long] = []
  /// Like the real list, it only has the pages near you, and lets go of the rest.
  static func mount() {
    let near = pages.contentView.bounds.insetBy(dx: 0, dy: -400)
    for row in rows {
      if !row.frame.intersects(near) { row.removeFromSuperview() } else if row.superview == nil { pages.documentView!.addSubview(row) }
    }
  }
  /// Lays the pages out the way the screen does: as wide as their share, and as tall as that makes them, with a gap that
  /// doesn't change.
  static func lay() {
    let all = pages.documentView!, wide = 1000 * strip.share
    var y: CGFloat = 0
    for (i, row) in rows.enumerated() {
      let tall = wide * [1.4, 2.2, 0.7][i % 3]
      row.frame = CGRect(x: 0, y: y, width: 1000, height: tall)
      y += tall + 12
    }
    all.setFrameSize(CGSize(width: 1000, height: y))
    mount()
  }
  static func wait(_ long: Double = 0.02) { RunLoop.main.run(until: Date(timeIntervalSinceNow: long)) }
  static func main() {
    // It watches every frame of a zoom, and a screen that's off draws none.
    guard CGDisplayIsAsleep(CGMainDisplayID()) == 0 else { return print("NOT CHECKED: zooming a strip. Wake the screen and run this again.") }
    NSApplication.shared.setActivationPolicy(.prohibited)
    let window = NSWindow(contentRect: pages.frame, styleMask: [.borderless], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView!.addSubview(pages)
    // A screen only ticks for a window that's on it. Nobody sees this one or can press it.
    (window.alphaValue, window.ignoresMouseEvents) = (0, true)
    window.orderFrontRegardless()
    pages.documentView = Long()
    pages.allowsMagnification = true
    (pages.minMagnification, pages.maxMagnification) = (1, 4)
    for i in 1...30 {
      let row = Long()
      row.setAccessibilityIdentifier("page-\(i)")
      rows.append(row)
    }
    strip.slip.pages = pages
    strip.share = fit
    lay()
    let closer = Closer(strip)
    var said: [(Double, Bool)] = []
    closer.neared = { now, aloud in
      said.append((now, aloud))
      // A moment later, the way the screen does it.
      let share = fit * min(100, now) / 100
      if share != strip.share { DispatchQueue.main.async {
        strip.share = share
        lay()
      } }
    }
    // This window is see-through, and still moves.
    closer.shown = { _ in true }
    closer.begin()
    closer.begin()
    precondition(said.count == 1 && said[0] == (100, false), "it starts as it fits, quietly")
    said = []
    closer.act("fit")
    wait(0.3)
    precondition(said.isEmpty, "at the fit there's nothing to fit")

    /// Which page is at a point of the window, and how far down and across it.
    func under(_ at: NSPoint) -> (name: String, down: CGFloat, across: CGFloat) {
      let to = pages.contentView.convert(at, from: pages)
      let row = pages.documentView!.subviews.first { $0.frame.minY <= to.y && $0.frame.maxY >= to.y }!
      return (row.accessibilityIdentifier(), (to.y - row.frame.minY) / row.frame.height, (to.x - 500) / (1000 * strip.share))
    }
    func same(_ a: (name: String, down: CGFloat, across: CGFloat), _ at: NSPoint, _ what: String, across: Bool = true) {
      let b = under(at)
      precondition(a.name == b.name && abs(a.down - b.down) < 0.004 && (!across || abs(a.across - b.across) < 0.004), "\(what): \(a) became \(b) at \(closer.near)")
    }
    let middle = NSPoint(x: 500, y: 400)
    let earlier = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 1_800_000) { _, _ in MainActor.assumeIsolated { mount() } }
    CFRunLoopAddObserver(CFRunLoopGetMain(), earlier, .commonModes)
    // Only what's drawn counts, and that's after everything else in a turn of the loop.
    var drawn: () -> Void = {}, seen = 0
    let after = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 1_950_000) { _, _ in MainActor.assumeIsolated {
      seen += 1
      drawn()
    } }
    CFRunLoopAddObserver(CFRunLoopGetMain(), after, .commonModes)
    // The real list also hears when it's scrolled. On a slow Mac one step of a zoom can go past every page it has.
    pages.contentView.postsBoundsChangedNotifications = true
    NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification, object: pages.contentView, queue: nil) { _ in MainActor.assumeIsolated { mount() } }
    pages.contentView.scroll(to: NSPoint(x: 0, y: 9000))
    mount()
    let first = under(middle)
    for (act, to) in [("closer", 1.25), ("closer", 1.5), ("further", 1.25), ("fit", 1), ("further", 0.75), ("further", 0.5), ("further", 0.5), ("closer", 0.75), ("zoom", 1), ("zoom", 2), ("zoom", 1)] {
      drawn = { same(first, middle, "on the way to \(to)") }
      closer.act(act)
      wait(0.4)
      // A busy Mac takes longer.
      for _ in 0..<50 where abs(closer.near - to) >= 0.001 { wait(0.1) }
      drawn = {}
      precondition(abs(closer.near - to) < 0.001, "\(act) goes to \(to), not \(closer.near)")
      precondition(abs(pages.magnification - max(1, to)) < 0.001 && abs(strip.share - fit * min(1, to)) < 0.001)
      wait(0.5)
    }
    precondition(seen > 50 && said.allSatisfy(\.1), "it says so while you do it")
    closer.act("closer")
    closer.act("closer")
    wait(0.5)
    precondition(closer.near == 1.5, "quick presses add up")
    closer.act("fit")
    wait(1)

    // Off to one side, the spot you point at stays there.
    let spot = NSPoint(x: 640, y: 250), there = under(spot)
    closer.twice(spot)
    wait(0.5)
    precondition(closer.near == 2)
    same(there, spot, "two clicks")
    closer.twice(spot)
    wait(1)

    // Command and a wheel.
    func wheel(_ by: Int32, _ flags: CGEventFlags = .maskCommand) -> Bool {
      let event = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: by, wheel2: 0, wheel3: 0)!
      event.flags = flags
      // It has no window of its own, so it's taken to be over the one it's given.
      return closer.felt(Felt.on(event, window, spot))
    }
    let before = under(spot)
    for _ in 0..<10 {
      precondition(wheel(8))
      wait()
    }
    precondition(closer.near > 1.1)
    // A page that's only just wider than the window never shows more at one side than the other for it.
    same(before, spot, "a wheel", across: false)
    precondition(!wheel(8, []), "without Command it's only a scroll")
    wait(0.5)
    closer.act("fit")
    wait(0.5)
    for _ in 0..<6 {
      precondition(wheel(-8))
      wait()
    }
    precondition(closer.near < 0.95 && strip.share < fit, "and further away: \(closer.near)")
    wait(0.5)

    // With less movement asked for it goes there at once.
    Table.calm = true
    closer.act("fit")
    precondition(closer.near == 1)
    closer.act("closer")
    precondition(closer.near == 1.25)
    wait(0.1)
    // One big step is so far that the list has let go of the page you were on.
    closer.act("fit")
    wait(1)
    pages.contentView.scroll(to: NSPoint(x: 0, y: 20000))
    wait(0.1)
    let far = under(middle)
    for act in ["further", "further", "fit"] {
      closer.act(act)
      wait(0.6)
      same(far, middle, "one big step")
    }
    closer.end()
    precondition(pages.magnification == 1, "the list is given back as it was")
    print("ok   the same part of a strip stays where it is, however close you are")
  }
}
/// An event that says which window it's in.
final class Felt: NSEvent {
  private nonisolated(unsafe) var inner: NSEvent!, home: NSWindow!, place = NSPoint.zero
  @MainActor static func on(_ event: CGEvent, _ window: NSWindow, _ at: NSPoint) -> NSEvent {
    let it = Felt()
    (it.inner, it.home, it.place) = (NSEvent(cgEvent: event), window, CheckCloser.pages.convert(at, to: nil))
    return it
  }
  override var type: NSEvent.EventType { inner.type }
  override var window: NSWindow? { home }
  override var locationInWindow: NSPoint { place }
  override var modifierFlags: NSEvent.ModifierFlags { inner.modifierFlags }
  override var scrollingDeltaY: CGFloat { inner.scrollingDeltaY }
  override var hasPreciseScrollingDeltas: Bool { inner.hasPreciseScrollingDeltas }
  override var momentumPhase: NSEvent.Phase { [] }
  override var phase: NSEvent.Phase { [] }
}
