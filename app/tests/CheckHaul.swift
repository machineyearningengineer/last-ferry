import AppKit

enum Table { static let calm = false }
@MainActor final class Strip {
  let slip = Slip()
  var list = "strip"
  var there: Bool { true }
}
final class Slip: NSView {
  weak var pages: NSScrollView?
  func list(_ name: String) -> NSScrollView? { pages }
}
/// Its own check is CheckPace.
@MainActor final class Stride {
  var repeating = false, stops = 0
  func stop() { stops += 1 }
}
/// Its own check is CheckShore.
@MainActor final class ShoreView {
  static var there: ShoreView?
  static func under(_ event: NSEvent, list: String) -> ShoreView? { there }
  var felt = ""
  func press(_ event: NSEvent) { felt += "press " }
  func pull(_ event: NSEvent) { felt += "pull " }
  func free() { felt += "free" }
}
final class Long: NSView { override var isFlipped: Bool { true } }

/// A strip follows the mouse, and a press is still a press.
@main @MainActor struct CheckHaul {
  static func main() {
    NSApplication.shared.setActivationPolicy(.prohibited)
    let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 400, height: 600), styleMask: [.borderless], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    let all = window.contentView!, pages = NSScrollView(frame: all.bounds), strip = Strip()
    pages.documentView = Long(frame: CGRect(x: 0, y: 0, width: 400, height: 5000))
    let bar = NSView(frame: CGRect(x: 0, y: 0, width: 400, height: 60))
    [pages, bar, strip.slip].forEach(all.addSubview)
    strip.slip.pages = pages
    let stride = Stride(), haul = Haul(strip, stride)
    var clock = 1.0
    func felt(_ type: NSEvent.EventType, _ y: CGFloat, after: Double = 0.02) -> NSEvent? {
      clock += after
      return haul.felt(NSEvent.mouseEvent(with: type, location: NSPoint(x: 200, y: y), modifierFlags: [], timestamp: clock, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!)
    }
    var top: CGFloat { pages.contentView.bounds.minY }

    _ = felt(.leftMouseDown, 300)
    _ = felt(.leftMouseDragged, 303)
    precondition(top == 0 && felt(.leftMouseUp, 303)?.locationInWindow.y == 303, "a hand that shakes still presses")

    _ = felt(.leftMouseDown, 300)
    _ = felt(.leftMouseDragged, 400)
    precondition(top == 100, "the page goes where your hand goes: \(top)")
    _ = felt(.leftMouseDragged, 360)
    precondition(top == 60, "and back: \(top)")
    _ = felt(.leftMouseDragged, 100)
    precondition(top == 0, "never past the start: \(top)")
    _ = felt(.leftMouseDragged, 150, after: 1)
    precondition(top == 50 && (felt(.leftMouseUp, 150, after: 1)?.locationInWindow.y ?? 0) < 0, "letting go presses nothing")

    // Closer up, it still goes as far as your hand.
    pages.allowsMagnification = true
    pages.magnification = 2
    pages.contentView.scroll(to: NSPoint(x: 50, y: 50))
    _ = felt(.leftMouseDown, 300)
    _ = felt(.leftMouseDragged, 340)
    precondition(abs(top - 70) < 1, "twice as close, half as much of the page: \(top)")
    _ = felt(.leftMouseUp, 340, after: 1)
    pages.magnification = 1
    pages.contentView.scroll(to: NSPoint(x: 0, y: 50))

    _ = felt(.leftMouseDown, 30)
    _ = felt(.leftMouseDragged, 200)
    precondition(top == 50 && felt(.leftMouseUp, 200)?.locationInWindow.y == 200, "the controls over it are left alone")

    func key(_ type: NSEvent.EventType, _ code: UInt16, again: Bool = false) {
      _ = haul.felt(NSEvent.keyEvent(with: type, location: .zero, modifierFlags: [], timestamp: clock, windowNumber: window.windowNumber, context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: again, keyCode: code)!)
    }
    key(.keyDown, 125)
    precondition(!stride.repeating, "one press is one press")
    let stops = stride.stops
    key(.keyDown, 125, again: true)
    precondition(stride.repeating && stride.stops == stops, "holding a key keeps it going")
    key(.keyUp, 126)
    precondition(stride.repeating, "another key coming up changes nothing")
    key(.keyUp, 125)
    precondition(!stride.repeating, "letting go lets it run down")
    key(.keyDown, 126)
    precondition(stride.stops == stops + 1, "another key starts again")

    let side = ShoreView()
    ShoreView.there = side
    precondition(felt(.leftMouseDown, 300) == nil && felt(.leftMouseDragged, 400) == nil && felt(.leftMouseUp, 400) == nil)
    precondition(side.felt == "press pull free" && top == 50, "its scroll bar is taken, and the page isn't")
    print("ok   a strip follows the mouse")
  }
}
