import AppKit
import QuartzCore

/// Looks closer at a strip, or from further away, with your fingers, Command and a wheel, two clicks or a key. Further away the
/// pages are laid out narrower, so more of them are on the screen. Closer, the list itself is drawn bigger.
@MainActor final class Closer {
  private let strip: Strip
  /// How close it is out of a hundred, and whether to say so. The pages are laid out from this.
  var neared: (Double, Bool) -> Void = { _, _ in }
  var shown: (NSWindow) -> Bool = { $0.occlusionState.contains(.visible) }
  private(set) var near: CGFloat = 1
  private var told = 0.0
  /// What has to stay where it is on the screen: a part of a page, how far down and across it, and where that is now.
  /// `y` is how far down the whole strip it was, when the pages took up that share of the width.
  private struct Mark { weak var row: NSView?; var name = "", down: CGFloat, across: CGFloat, at: NSPoint, y: CGFloat, share: CGFloat }
  private var mark: Mark?, until = 0.0
  private nonisolated(unsafe) var watch: CFRunLoopObserver?
  private var link: CADisplayLink?, way: (from: CGFloat, to: CGFloat, began: Double)?
  private var resting: Task<Void, Never>?, holding: Task<Void, Never>?, rolling = false
  /// The list it made bigger. Exact uses its lists again, so it gets this one back as it was.
  private weak var drawn: NSScrollView?

  init(_ strip: Strip) {
    self.strip = strip
    // After Exact has laid the pages out again, and before the screen is drawn with them.
    watch = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 1_900_000) { [weak self] _, _ in
      MainActor.assumeIsolated { self?.keep() }
    }
    CFRunLoopAddObserver(CFRunLoopGetMain(), watch, .commonModes)
  }
  deinit { watch.map { CFRunLoopObserverInvalidate($0) } }

  private var list: NSScrollView? { strip.list == "" ? nil : strip.slip.list(strip.list) }

  /// A pinch, two fingers tapping, or Command and a wheel. Says whether it was one.
  func felt(_ event: NSEvent) -> Bool {
    // Ordinary scrolling, which comes many times a second, so nothing is looked for.
    if event.type == .scrollWheel, !event.modifierFlags.contains(.command), !rolling, mark == nil { return false }
    guard let list, event.window === list.window, !list.isHiddenOrHasHiddenAncestor else { return false }
    let at = list.convert(event.locationInWindow, from: nil)
    guard list.bounds.contains(at) else { return false }
    switch event.type {
    case .magnify:
      if event.phase == .began || mark == nil { hold(at, list) }
      go(Near.held(near * (1 + event.magnification), Near.strip))
      if event.phase == .ended || event.phase == .cancelled { rest() }
    case .smartMagnify: twice(at)
    default:
      guard event.modifierFlags.contains(.command) || rolling && !event.momentumPhase.isEmpty else {
        // You're reading on, so nothing has to stay where it was.
        (rolling, mark) = (false, nil)
        return false
      }
      rolling = true
      // What's left of a push after the fingers have gone isn't somebody looking closer.
      guard event.momentumPhase.isEmpty else { return true }
      if resting == nil || mark == nil { hold(at, list) }
      go(Near.rolled(near, by: event.scrollingDeltaY, fine: event.hasPreciseScrollingDeltas, Near.strip))
      // A wheel never says it has stopped.
      resting?.cancel()
      resting = Task { [weak self] in
        try? await Task.sleep(for: .milliseconds(200))
        if !Task.isCancelled, let self { resting = nil; rest() }
      }
    }
    return true
  }
  /// In on that spot, and out again. Without one it's the middle.
  func twice(_ at: NSPoint? = nil) { glide(to: Near.off(goal) ? 1 : Near.twice, at) }
  func act(_ what: String) {
    switch what {
    case "zoom": twice()
    case "fit": if Near.off(goal) { glide(to: 1) }
    case "closer", "further": glide(to: Near.stop(goal, closer: what == "closer", Near.strip))
    default: break
    }
  }
  /// Something else is moving the strip.
  func free() { mark = nil }

  /// Where it's going, so quick presses add up.
  private var goal: CGFloat { way?.to ?? near }
  private func rest() {
    let to = Near.rest(near)
    if to != near { glide(to: to, mark?.at) }
  }
  private func glide(to: CGFloat, _ at: NSPoint? = nil) {
    guard let list else { return }
    hold(at ?? NSPoint(x: list.bounds.midX, y: list.bounds.midY), list)
    // A window nobody can see is never drawn, so nothing in it would move.
    guard to != near, !Table.calm, let window = list.window, shown(window) else { return go(to) }
    way = (near, to, CACurrentMediaTime())
    guard link == nil else { return }
    link = list.displayLink(target: self, selector: #selector(step))
    link?.add(to: .main, forMode: .common)
  }
  @objc private func step() {
    guard let way, list?.window != nil else { return stop() }
    let part = min(1, (CACurrentMediaTime() - way.began) / Move.cross.time)
    if part >= 1 { stop() }
    // Evenly, so halfway looks like halfway.
    set(part >= 1 ? way.to : way.from * pow(way.to / way.from, CGFloat(Move.cross.at(Float(part)))))
  }
  private func stop() {
    link?.invalidate()
    (link, way) = (nil, nil)
  }
  private func go(_ to: CGFloat) {
    stop()
    set(to)
  }
  private func set(_ to: CGFloat) {
    near = to
    until = CACurrentMediaTime() + 0.4
    hold()
    // A thousandth of the width is less than you can see.
    say((to * 1000).rounded() / 10, aloud: true)
    keep()
  }
  /// It starts as it fits, and whoever lays the pages out is told so.
  func begin() { if told == 0 { say(100, aloud: false) } }
  func end() {
    stop()
    resting?.cancel()
    mark = nil
    drawn?.magnification = 1
  }
  private func say(_ now: Double, aloud: Bool) {
    guard now != told else { return }
    told = now
    neared(now, aloud)
  }

  /// The pages can change size without anything else happening after, so it looks again until they're done.
  private func hold() {
    guard holding == nil else { return }
    holding = Task { [weak self] in
      while self?.mark != nil {
        try? await Task.sleep(for: .milliseconds(16))
        self?.keep()
      }
      self?.holding = nil
    }
  }
  /// Remembers what's at a point of the list, and that it's to stay there.
  private func hold(_ at: NSPoint, _ list: NSScrollView) {
    let y = list.contentView.convert(at, from: list)
    func far(_ row: NSView) -> CGFloat {
      let its = place(row, list)
      return max(0, max(its.minY - y.y, y.y - its.maxY))
    }
    let rows = ["page-", "near-", "end"].flatMap { list.all(named: $0) }.filter { $0.bounds.height > 1 }
    guard let row = rows.min(by: { far($0) < far($1) }) else { return mark = nil }
    let its = place(row, list), wide = list.bounds.width * strip.share
    mark = Mark(row: row, name: row.accessibilityIdentifier(), down: (y.y - its.minY) / its.height, across: (y.x - (list.bounds.width - wide) / 2) / max(1, wide), at: at, y: y.y, share: strip.share)
    until = CACurrentMediaTime() + 0.4
  }
  private func place(_ row: NSView, _ list: NSScrollView) -> CGRect { row.convert(row.bounds, to: list.contentView) }
  /// Puts that back where it was. The pages change size a moment after they're asked to, and this is called until they have.
  private func keep() {
    guard let mark, let list else { return }
    guard CACurrentMediaTime() < until || way != nil || resting != nil else { return self.mark = nil }
    let by = max(1, near)
    if abs(list.magnification - by) > 0.0001 { (list.magnification, drawn) = (by, list) }
    if mark.row?.window == nil || mark.row?.accessibilityIdentifier() != mark.name {
      self.mark?.row = find(mark.name, list)
    }
    // One big step can leave its page so far off the screen that the list has let go of it. About where it went brings it back.
    let y = self.mark?.row.map { place($0, list) }.map { $0.minY + mark.down * $0.height } ?? mark.y * strip.share / max(0.01, mark.share)
    let all = list.bounds.width, wide = all * strip.share, seen = all / by, left = (all - wide) / 2
    // Never past the side of a page that fills the screen.
    let x = wide <= seen ? (all - seen) / 2 : min(max(left, left + mark.across * wide - mark.at.x / by), left + wide - seen)
    let clip = list.contentView, to = clip.constrainBoundsRect(CGRect(x: x, y: y - mark.at.y / by, width: clip.bounds.width, height: clip.bounds.height)).origin
    guard abs(to.x - clip.bounds.minX) > 0.25 || abs(to.y - clip.bounds.minY) > 0.25 else { return }
    clip.scroll(to: to)
    list.reflectScrolledClipView(clip)
    // Its page came back with that, so now it can go exactly where it was, before anything is drawn.
    if self.mark?.row == nil, find(mark.name, list) != nil { keep() }
  }
  private func find(_ name: String, _ list: NSScrollView) -> NSView? {
    list.all(named: name).first { $0.accessibilityIdentifier() == name && $0.bounds.height > 1 }
  }
}
