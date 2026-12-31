import AppKit

/// Every button of ours answers the pointer the same way: it gives a little when you're over it, and more when you press.
/// Exact draws neither on a Mac yet, so it's done once here and no screen has to ask for it. The system's own buttons,
/// in the toolbar and in menus, already have theirs.
@MainActor final class Feel {
  static let shared = Feel()
  enum Touch { case over, down
    var shows: Float { self == .over ? 0.72 : 0.5 }
  }
  /// Taller than this it's a picture. One of those only answers a press, or a shelf would flicker as you cross it.
  nonisolated static let picture: CGFloat = 100, page: CGFloat = 480
  nonisolated static func shows(_ touch: Touch, height: CGFloat) -> Float? {
    height > page || (touch == .over && height > picture) ? nil : height > picture ? 0.8 : touch.shows
  }

  private static let key = "ferry.feel"
  private weak var held: NSView?
  private var how: Touch?, watch: Any?, keyed: (any NSObjectProtocol)?

  func start() {
    NSApp.windows.forEach { $0.acceptsMouseMovedEvents = true }
    guard watch == nil else { return }
    // Sheets and menus are windows of their own.
    keyed = NotificationCenter.default.addObserver(forName: NSWindow.didBecomeKeyNotification, object: nil, queue: .main) { _ in
      MainActor.assumeIsolated { NSApp.windows.forEach { $0.acceptsMouseMovedEvents = true } }
    }
    watch = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved, .leftMouseDown, .leftMouseUp, .leftMouseDragged, .scrollWheel, .mouseExited]) { [weak self] event in
      self?.follow(event)
      return event
    }
  }
  private func follow(_ event: NSEvent) {
    switch event.type {
    case .mouseMoved: show(button(event), .over)
    case .leftMouseDown: show(button(event), .down)
    // Off the button while it's held means it won't happen, so it lets go.
    case .leftMouseDragged: if how == .down, button(event) !== held { show(nil, .over) }
    // What you pressed may be gone by now, and its view used for something else. It answers again once you move.
    default: show(nil, .over)
    }
  }
  private func button(_ event: NSEvent) -> NSView? {
    guard let all = event.window?.contentView, let above = all.superview else { return nil }
    var view = all.hitTest(above.convert(event.locationInWindow, from: nil))
    while let here = view, here !== all {
      if here is NSControl { return nil }
      if let role = here.accessibilityRole(), role == .button || role == .link || role == .radioButton || role == .checkBox {
        return here.isAccessibilityEnabled() ? here : nil
      }
      view = here.superview
    }
    return nil
  }
  private func show(_ view: NSView?, _ touch: Touch) {
    if view === held, view == nil || how == touch { return }
    if let old = held, old !== view, let layer = old.layer { fade(layer, to: nil) }
    (held, how) = (view, view == nil ? nil : touch)
    if let view, let layer = view.layer { fade(layer, to: Self.shows(touch, height: view.bounds.height)) }
  }
  /// The layer keeps its own opacity, so whatever Exact sets still holds.
  private func fade(_ layer: CALayer, to part: Float?) {
    let from = layer.presentation()?.opacity ?? layer.opacity
    layer.removeAnimation(forKey: Self.key)
    guard part != nil || from != layer.opacity else { return }
    let fade = CABasicAnimation(keyPath: "opacity")
    (fade.fromValue, fade.toValue) = (from, layer.opacity * (part ?? 1))
    (fade.duration, fade.timingFunction) = (Move.give.time, Move.give.curve)
    if part != nil { (fade.fillMode, fade.isRemovedOnCompletion) = (.forwards, false) }
    layer.add(fade, forKey: Self.key)
  }
}
