import AppKit

final class Pad: NSView {
  var role: NSAccessibility.Role = .button, on = true
  override var isFlipped: Bool { true }
  override func accessibilityRole() -> NSAccessibility.Role? { role }
  override func isAccessibilityEnabled() -> Bool { on }
}
@main @MainActor struct CheckFeel {
  static func main() {
    let app = NSApplication.shared; app.setActivationPolicy(.prohibited)
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 900), styleMask: [.titled], backing: .buffered, defer: false)
    let all = NSView(); all.wantsLayer = true; window.contentView = all
    func pad(_ y: CGFloat, _ tall: CGFloat, _ on: Bool = true, _ role: NSAccessibility.Role = .button) -> Pad {
      let it = Pad(frame: NSRect(x: 0, y: y, width: 100, height: tall)); (it.on, it.role) = (on, role); it.wantsLayer = true; all.addSubview(it)
      let word = Pad(frame: NSRect(x: 0, y: 0, width: 50, height: min(tall, 20))); word.role = .staticText; it.addSubview(word); return it
    }
    let small = pad(0, 48), other = pad(60, 48), off = pad(120, 48, false), cover = pad(180, 200), row = pad(400, 48, true, .group)
    Feel.shared.start(); Feel.shared.start()
    func send(_ type: NSEvent.EventType, _ y: CGFloat) {
      app.postEvent(NSEvent.mouseEvent(with: type, location: NSPoint(x: 10, y: y), modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!, atStart: false)
      while let event = app.nextEvent(matching: .any, until: .now + 1, inMode: .default, dequeue: true) {
        app.sendEvent(event)
        if event.type == type { return }
      }
      preconditionFailure("\(type) never came")
    }
    func shows(_ view: NSView) -> Float? { ((view.layer?.animation(forKey: "ferry.feel") as? CABasicAnimation).flatMap { $0.isRemovedOnCompletion ? nil : $0.toValue as? Float }) }
    send(.mouseMoved, 10); precondition(shows(small) == 0.72)
    send(.leftMouseDown, 10); precondition(shows(small) == 0.5)
    send(.leftMouseDragged, 75); precondition(shows(small) == nil && shows(other) == nil, "leaving lets go")
    send(.mouseMoved, 75); precondition(shows(other) == 0.72 && shows(small) == nil)
    send(.leftMouseDown, 75); send(.leftMouseUp, 75); precondition(shows(other) == nil, "a view that's used again isn't left dim")
    send(.mouseMoved, 130); precondition(shows(off) == nil, "one that's off doesn't answer")
    send(.mouseMoved, 200); precondition(shows(cover) == nil, "a cover only answers a press")
    send(.leftMouseDown, 200); precondition(shows(cover) == 0.8)
    send(.leftMouseUp, 200); send(.mouseMoved, 410); precondition(shows(row) == nil)
    print("buttons answer the pointer")
  }
}
