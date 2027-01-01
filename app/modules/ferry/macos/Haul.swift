import AppKit
import QuartzCore

/// Pulls a strip along with the mouse, the way a finger does on a phone, and lets it run on when you let go. Its scroll bar is
/// pulled from here too, so one press never does both.
@MainActor final class Haul {
  private let strip: Strip, stride: Stride
  private nonisolated(unsafe) var hand: Any?
  private weak var held: NSScrollView?
  private weak var side: ShoreView?
  private var from = NSPoint.zero, pulling = false
  /// Where the hand was lately, to know how fast it let go.
  private var trail: [(at: Double, y: CGFloat)] = []
  private var link: CADisplayLink?
  private weak var gliding: NSScrollView?
  private var speed = 0.0, last = 0.0
  /// How fast it was still going when you took hold of it. A second push the same way adds to that.
  private var before = 0.0, key: UInt16?

  init(_ strip: Strip, _ stride: Stride) {
    (self.strip, self.stride) = (strip, stride)
    hand = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp, .scrollWheel, .keyDown, .keyUp]) { [weak self] event in
      self.map { $0.felt(event) } ?? event
    }
  }
  deinit { hand.map(NSEvent.removeMonitor) }

  func felt(_ event: NSEvent) -> NSEvent? {
    switch event.type {
    case .leftMouseDown:
      // A press on a strip that's still running only stops it.
      let ran = stop()
      before = ran ? speed : 0
      stride.repeating = false
      stride.stop()
      held = nil
      if let bar = ShoreView.under(event, list: strip.list) {
        side = bar
        bar.press(event)
        return nil
      }
      guard !event.modifierFlags.contains(.control), let list = under(event) else { return event }
      (held, from, pulling, trail) = (list, event.locationInWindow, ran, [(event.timestamp, event.locationInWindow.y)])
    case .leftMouseDragged:
      if let side {
        side.pull(event)
        return nil
      }
      guard let held, held.window === event.window else { return event }
      let at = event.locationInWindow
      if !pulling {
        guard hypot(at.x - from.x, at.y - from.y) >= 5 else { return event }
        pulling = true
      }
      NSCursor.closedHand.set()
      _ = held.slide(by: at.y - (trail.last?.y ?? at.y))
      trail = trail.filter { event.timestamp - $0.at < 0.08 } + [(event.timestamp, at.y)]
    case .leftMouseUp:
      if let bar = side {
        side = nil
        bar.free()
        return nil
      }
      guard let list = held else { return event }
      held = nil
      guard pulling else { return event }
      NSCursor.arrow.set()
      if let first = trail.first(where: { event.timestamp - $0.at < 0.08 }), event.timestamp - first.at > 0.005 {
        let new = (event.locationInWindow.y - first.y) / (event.timestamp - first.at)
        glide(list, new * before > 0 ? new + before : new)
      }
      // It ends off the page, so what's under your hand isn't pressed.
      return NSEvent.mouseEvent(with: .leftMouseUp, location: NSPoint(x: -99999, y: -99999), modifierFlags: event.modifierFlags, timestamp: event.timestamp,
        windowNumber: event.windowNumber, context: nil, eventNumber: event.eventNumber, clickCount: 0, pressure: 0)
    case .keyDown:
      _ = stop()
      // The same key again adds to what it's doing. Any other is a new start.
      if key != event.keyCode { stride.stop() }
      key = event.keyCode
      stride.repeating = event.isARepeat
    case .keyUp: if event.keyCode == key { stride.repeating = false }
    default:
      _ = stop()
      stride.stop()
    }
    return event
  }
  /// The strip, if that's what you'd press there and not the controls over it.
  private func under(_ event: NSEvent) -> NSScrollView? {
    guard strip.list != "", strip.there, let all = event.window?.contentView, event.window === strip.slip.window, let list = strip.slip.list(strip.list),
      let hit = all.hitTest((all.superview ?? all).convert(event.locationInWindow, from: nil)), hit.isDescendant(of: list) else { return nil }
    return list
  }
  private func glide(_ list: NSScrollView, _ speed: Double) {
    guard abs(speed) > 80, !Table.calm else { return }
    (gliding, self.speed, last) = (list, max(-12000, min(12000, speed)), CACurrentMediaTime())
    link = list.displayLink(target: self, selector: #selector(step))
    link?.add(to: .main, forMode: .common)
  }
  @objc private func step() {
    let now = CACurrentMediaTime(), gone = min(now - last, 0.05)
    last = now
    guard let gliding, gliding.window != nil, abs(speed) > 15, gliding.slide(by: speed * gone) else { _ = stop(); return }
    // A phone's own slowing down: a little less every thousandth of a second.
    speed *= pow(0.998, gone * 1000)
  }
  private func stop() -> Bool {
    guard let link else { return false }
    link.invalidate()
    self.link = nil
    return true
  }
}

extension NSScrollView {
  /// No, once it's at an end.
  func slide(by y: CGFloat) -> Bool {
    let at = contentView.bounds.origin
    let to = contentView.constrainBoundsRect(CGRect(origin: NSPoint(x: at.x, y: at.y + y), size: contentView.bounds.size)).origin
    guard to.y != at.y else { return abs(y) < 0.5 }
    contentView.scroll(to: to)
    reflectScrolledClipView(contentView)
    return true
  }
}
