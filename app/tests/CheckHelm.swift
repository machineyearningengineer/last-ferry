import AppKit

/// The real route under a page, in a window that's never shown. It checks where the handle is, and what it says.
@main @MainActor struct CheckHelm {
  final class Book: NSView { override var acceptsFirstResponder: Bool { true } }
  static let wide: CGFloat = 300
  static func main() {
    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    let all = Book(), route = HelmView(frame: NSRect(x: 50, y: 20, width: wide, height: 48)), helm = route.helm
    window.contentView = all
    all.addSubview(route)
    helm.calm = { true }
    var said: [String] = [], number = 0
    helm.dragged = { said.append("over \($0)") }
    helm.dropped = { said.append("go \($0)") }
    func heard() -> [String] { defer { said = [] }; return said }
    func show(_ from: Int, _ to: Int, of total: Int = 18, rtl: Bool = false) {
      route.show(Helm.Place(from: from, to: to, total: total, rtl: rtl), pale: "pale", lamp: "lamp")
      route.layoutSubtreeIfNeeded()
    }
    func send(_ type: NSEvent.EventType, _ x: CGFloat) {
      number += 1
      app.postEvent(NSEvent.mouseEvent(with: type, location: NSPoint(x: 50 + x, y: 44), modifierFlags: [], timestamp: 0,
        windowNumber: window.windowNumber, context: nil, eventNumber: number, clickCount: 1, pressure: 1)!, atStart: false)
      while let event = app.nextEvent(matching: .any, until: .now + 1, inMode: .default, dequeue: true) {
        guard event.type == type else { continue }
        // A window that isn't shown is never sent a pointer, so this hands it over the way the window would.
        switch type {
        case .leftMouseDown:
          guard all.hitTest(NSPoint(x: 50 + x, y: 44)) === route else { preconditionFailure("the pointer missed it at \(x)") }
          if route.acceptsFirstResponder { window.makeFirstResponder(route) }
          route.mouseDown(with: event)
        case .leftMouseDragged: route.mouseDragged(with: event)
        default: route.mouseUp(with: event)
        }
        return
      }
      preconditionFailure("\(type) never came")
    }
    /// Where the handle is drawn, not where the sums say it is.
    func drawn() -> CGFloat { helm.root.sublayers!.last!.position.x }
    func near(_ a: CGFloat, _ b: CGFloat) -> Bool { abs(a - b) < 0.01 }

    // The outline is round all of what you can see, and round the handle when that's less.
    func glass() -> CGRect { helm.root.sublayers!.dropLast().last!.frame }
    show(3, 4)
    precondition(glass().minX < helm.x(of: 3) - 7 && glass().maxX > helm.x(of: 4) + 7, "two pages: \(glass())")
    helm.list = "strip"
    Helm.saw(4.0...9.0, of: "strip")
    show(7, 7)
    precondition(near(glass().midX, helm.x(of: 7)) && near(glass().width, helm.x(of: 7) - helm.x(of: 2)), "five pages: \(glass())")
    show(5, 5)
    precondition(near(glass().minX, drawn() - Helm.glass / 2), "it cuts the handle: \(glass())")
    Helm.saw(4.0...4.3, of: "strip")
    precondition(near(glass().midX, drawn()) && near(glass().width, Helm.glass), "part of one: \(glass())")
    helm.list = ""

    for rtl in [false, true] {
      let first = rtl ? wide - 15 : 15, end = wide - first
      show(1, 1, rtl: rtl)
      precondition(near(drawn(), first) && near(helm.x(of: 18), end), "both ends are where the line ends")
      window.makeFirstResponder(all)

      // The handle, taken off its middle, is under the pointer at every point and not only at every page.
      let grip: CGFloat = 6
      send(.leftMouseDown, first + grip)
      precondition(near(drawn(), first) && heard().isEmpty, "taking it moves nothing")
      for along in stride(from: CGFloat(20), through: 280, by: 1) {
        let x = rtl ? wide - along : along
        send(.leftMouseDragged, x + grip)
        precondition(near(drawn(), x), "under the pointer at \(x)")
      }
      send(.leftMouseDragged, end + grip)
      let over = heard()
      precondition(over.last == "over 18" && Set(over).count == over.count, "each page once: \(over)")
      send(.leftMouseDragged, rtl ? -40 : wide + 40)
      precondition(near(drawn(), end), "it stops at the end")
      send(.leftMouseUp, rtl ? -40 : wide + 40)
      precondition(heard() == ["go 18"] && near(drawn(), end))
      precondition(window.firstResponder === all, "the book keeps the keys")
      show(18, 18, rtl: rtl)
      precondition(near(drawn(), end))

      // A press on the line goes there, and a press on the handle does nothing.
      let there = helm.x(of: 7)
      send(.leftMouseDown, there + 3); send(.leftMouseUp, there + 3)
      precondition(heard() == ["go 7"] && near(drawn(), there), "it rests on the page")
      send(.leftMouseDown, there + 3); send(.leftMouseUp, there + 3)
      precondition(heard().isEmpty)

      // Changing your mind still ends what was started.
      send(.leftMouseDown, there); send(.leftMouseDragged, helm.x(of: 9)); send(.leftMouseDragged, there); send(.leftMouseUp, there)
      precondition(said.first == "over 9" && said.last == "go 7" && said.filter { $0.hasPrefix("go") }.count == 1, "\(said)")
      _ = heard()

      // On an open book it stays on the page you let go of, and a step leaves the pair.
      show(5, 6, rtl: rtl)
      precondition(helm.stop == 5)
      let six = helm.x(of: 6)
      send(.leftMouseDown, helm.x(of: 5)); send(.leftMouseDragged, six); send(.leftMouseUp, six)
      precondition(heard() == ["over 6", "go 6"])
      show(6, 6, rtl: rtl); show(5, 6, rtl: rtl)
      precondition(helm.stop == 6 && near(drawn(), six), "it stays where you let go")
      helm.step(1)
      precondition(heard() == ["go 7"])
      show(7, 7, rtl: rtl); show(7, 8, rtl: rtl)
      helm.step(-1)
      precondition(heard() == ["go 6"])
      _ = heard()
      show(5, 6, rtl: rtl); show(4, 4, rtl: rtl); show(3, 4, rtl: rtl)
      precondition(helm.stop == 4, "a key or a page number stays put too")
      show(5, 6, rtl: rtl)
      precondition(helm.stop == 5)
      show(17, 18, rtl: rtl)
      precondition(helm.stop == 18 && near(drawn(), end), "seeing the last page is the end")
      helm.step(1); helm.step(-1)
      precondition(heard() == ["go 16"], "nothing past the end")

      // A page that turns while it's held doesn't take it away.
      show(1, 1, rtl: rtl)
      send(.leftMouseDown, first); send(.leftMouseDragged, 150); show(2, 2, rtl: rtl)
      precondition(near(drawn(), 150))
      helm.cancel()
      precondition(said.last == "go 2" && near(drawn(), helm.x(of: 2)) && !helm.holding, "\(said)")
      _ = heard()
      send(.leftMouseUp, 150)
      precondition(heard().isEmpty)
      send(.leftMouseDown, helm.x(of: 2)); send(.leftMouseDragged, 150)
      _ = heard()
      route.removeFromSuperview()
      precondition(heard().isEmpty && !helm.holding, "gone, it turns nothing")
      all.addSubview(route)
      send(.leftMouseUp, 150)

      // What VoiceOver does.
      show(5, 6, rtl: rtl)
      precondition(route.accessibilityRole() == .slider && route.accessibilityLabel() == "Page" && route.accessibilityValueDescription() == "5–6 of 18")
      precondition(route.accessibilityPerformIncrement() && heard() == ["go 7"])
      precondition(route.accessibilityPerformDecrement() && heard() == ["go 6"])
      route.setAccessibilityValue(NSNumber(value: 12))
      precondition(heard() == ["go 12"] && (route.accessibilityValue() as? NSNumber) == 12)
    }
    // Turning the comic around turns the line around, at the same size.
    func dashes() -> CGFloat { (helm.root.sublayers!.first as! CAShapeLayer).path!.currentPoint.x }
    show(1, 1); let from = dashes(); show(1, 1, rtl: true)
    precondition(near(from, 4) && near(dashes(), wide - 4) && near(drawn(), wide - 15))

    // Pointing looks ahead, and turns nothing.
    var over: [Int] = []
    helm.hovered = { over.append($0) }
    show(5, 6)
    helm.hover(helm.x(of: 12)); helm.hover(helm.x(of: 12) + 1); helm.hover(helm.x(of: 13))
    precondition(over == [12, 13] && heard().isEmpty && near(drawn(), helm.x(of: 5)), "each page once: \(over)")
    helm.hover(helm.x); helm.hover(helm.x(of: 9)); helm.hover(nil); helm.hover(nil)
    helm.hover(helm.x); helm.hover(nil)
    precondition(over == [12, 13, 5, 9, 0], "still looking on the way past the handle, nothing if you start there, and nothing once you've gone: \(over)")
    // The pages over it can be reached. They hear how far along the pointer is all the way, a press goes there, and off them they go at once.
    let first = helm.x(of: 12), shown = CGRect(x: first - 60, y: -30, width: 120, height: 20), gap = CGRect(x: first - 60, y: -10, width: 120, height: 10)
    helm.above = { shown.contains($0) ? .page($0.x < first ? 11 : 12) : gap.contains($0) ? .between : .away }
    var along: [CGFloat] = []
    helm.along = { along.append($0); return $0 < first ? 11 : 12 }
    func moved(_ x: CGFloat, _ y: CGFloat) -> NSEvent {
      NSEvent.mouseEvent(with: .mouseMoved, location: route.convert(NSPoint(x: x, y: y), to: nil), modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 0, pressure: 0)!
    }
    func ledge() -> Ledge? { all.subviews.last as? Ledge }
    over = []
    route.mouseMoved(with: moved(first, 24))
    precondition(over == [12] && ledge() != nil)
    route.mouseExited(with: moved(first, -5))
    precondition(over == [12] && ledge() != nil, "on the way up they stay")
    let on = all.convert(NSPoint(x: first - 30, y: -20), from: route)
    precondition(all.hitTest(all.superview!.convert(on, from: all)) === ledge(), "the page behind doesn't get the press")
    precondition(all.hitTest(all.superview!.convert(all.convert(NSPoint(x: first, y: 24), from: route), from: all)) === route, "the route still gets its own")
    ledge()!.mouseMoved(with: moved(first - 30, -20))
    precondition(over == [12, 11] && along == [first, first - 30] && heard().isEmpty)
    ledge()!.mouseMoved(with: moved(first - 31, -20))
    precondition(over == [12, 11] && along.last == first - 31, "a little further is heard too")
    let over11 = ledge()!
    over11.mouseDown(with: moved(first - 30, -20)); over11.mouseUp(with: moved(first - 30, -20))
    precondition(heard() == ["go 11"] && over.last == 0 && ledge() == nil, "it goes there: \(over)")
    show(5, 6); route.mouseMoved(with: moved(first, 24)); ledge()!.mouseMoved(with: moved(first, -200))
    precondition(over.last == 0 && ledge() == nil && heard().isEmpty, "off them they go")
    (helm.above, helm.along) = ({ _ in .away }, { _ in nil })
    // Starred pages are lights on it, where those pages are.
    helm.mark([3, 18, 40])
    let lights = helm.root.sublayers![2] as! CAShapeLayer
    precondition(near(lights.path!.boundingBox.minX, helm.x(of: 3) - 3) && near(lights.path!.boundingBox.maxX, helm.x(of: 18) + 3), "a page it hasn't got has no light")
    show(5, 6, rtl: true)
    precondition(near(lights.path!.boundingBox.minX, helm.x(of: 18) - 3), "they turn around with it")
    helm.mark([])

    show(1, 1, of: 1)
    send(.leftMouseDown, 200); send(.leftMouseUp, 200); helm.step(1)
    precondition(heard().isEmpty && !route.isAccessibilityEnabled(), "one page has nowhere to go")

    // One still gliding doesn't trail behind a finger.
    show(1, 1); helm.calm = { false }
    helm.press(200, reach: 11)
    precondition(near(helm.x, 200))
    helm.move(230)
    precondition(near(drawn(), 230) && (helm.root.sublayers!.last!.animationKeys() ?? []).isEmpty)
    helm.release()
    print("the handle is under the pointer, and stays where you let go")
  }
}
