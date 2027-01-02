import AppKit
import os

private final class TrimProbe: URLProtocol, @unchecked Sendable {
  static let fetched = OSAllocatedUnfairLock(initialState: false)
  override class func canInit(with request: URLRequest) -> Bool { request.url?.scheme == "trim-test" }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func stopLoading() {}
  override func startLoading() {
    Self.fetched.withLock { $0 = true }
    client?.urlProtocol(self, didFailWithError: URLError(.fileDoesNotExist))
  }
}

// Exercise the real AppKit page stage, offscreen. No engine, real library, or app window.
@main struct CheckReader {
  // What the screen gives it, in the same words as `screens/keys.contract`.
  private static let keys = ["ArrowLeft\tturn-left", "ArrowRight\tturn-right", "Space\tread-on", "PageDown\tread-on", "Shift+Space\tread-back", "Enter\tbars", "Meta+f\tfind", "Meta+g\tpage", "Meta+Enter\treturn", "Shift+ArrowLeft\tchapter-left", "Shift+ArrowRight\tchapter-right", "l\tturn-right", "h\tturn-left", "L\tchapter-right", "KeyA\tturn-left", "KeyD\tturn-right", "KeyQ\tchapter-left", "KeyE\tchapter-right", "z\tzoom", "Escape\tleave", "+\tcloser", "-\tfurther", "Meta+0\tfit"]
    + (0...9).map { "\($0)\ttenth" }
  static let told = keys.map { $0 + "\tSays" }.joined(separator: "\n")
  @MainActor static func checkReader() -> Stage {
    _ = NSApplication.shared
    let stage = Stage(frame: NSRect(x: 0, y: 0, width: 375, height: 470))
    var on = 0, menu = 0, controls = 0, next = 0, presses: [String] = []
    stage.turned = { page, _ in on = page }
    stage.held = { menu = $0 }
    stage.middle = { how in controls += 1; presses.append(how) }
    stage.beyond = { next = $0 }
    var shortcuts: [String] = []
    stage.shortcut = { shortcuts.append($0) }
    func tree(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap { tree($0) } }
    var look = Stage.Look(rows: """
      [[{"at":1,"print":"cover","alt":"A moonlit pier.","wide":400,"tall":600,"opens":true}],
       [{"at":2,"print":"a","wide":400,"tall":600,"opens":false},
        {"at":3,"print":"b","alt":"A dark harbour.","wide":400,"tall":600,"opens":false}]]
      """, base: "http://[", wide: true, turn: "none", end: "Done", after: true)
    func show() {
      stage.show(look, keys: Self.told, taps: true, go: (1, 0))
      stage.layoutSubtreeIfNeeded()
    }
    func key(_ text: String, _ flags: NSEvent.ModifierFlags = [], repeated: Bool = false, at place: UInt16 = 127) {
      let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0,
        windowNumber: 0, context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: repeated, keyCode: place)!
      stage.keyDown(with: event)
    }
    func chord(_ text: String, _ flags: NSEvent.ModifierFlags) -> String {
      NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: false, keyCode: 5)!.chord
    }
    precondition(chord("G", .capsLock) == "g" && chord("G", .shift) == "G" && chord("G", [.shift, .capsLock]) == "G", "Caps Lock isn't Shift")
    show()
    precondition(stage.accessibilityRole() == .group && stage.accessibilityLabel() == "Comic reader")
    let cover = tree(stage).first { $0.accessibilityIdentifier() == "page-1" }!
    precondition(cover.accessibilityRole() == .image && cover.accessibilityLabel() == "Page 1. A moonlit pier.")
    precondition(on == 1 && stage.accessibilityPerformShowMenu() && menu == 1, "The cover is on the right")
    for digit in 0...9 { key(String(digit)) }
    key("4", repeated: true)
    key("f", .command)
    key("g", .command)
    key("\r", .command)
    precondition(shortcuts == (0...9).map(String.init) + ["find", "page", "return"])
    precondition(on == 1 && controls == 0)
    // A chapter shortcut must never turn a page, even at either end of a series.
    key("\u{f703}", [.shift, .function])
    precondition(next == 1 && on == 1, "Shift-Right should request the next chapter")
    next = 0
    key("\u{f703}", [.shift, .function], repeated: true)
    key("\u{f702}", [.shift, .function])
    precondition(next == 0 && on == 1, "Ignore a held key and a missing previous chapter")
    look.rtl = true
    look.before = true
    show()
    key("\u{f703}", [.shift, .function])
    precondition(next == -2 && on == 1, "Previous chapter should open normally, not at its end")
    key("\u{f702}", [.shift, .function])
    precondition(next == 1 && on == 1, "Shift-Left goes forward in a right-to-left book")
    look.after = false
    show()
    next = 0
    key("\u{f702}", [.shift, .function])
    precondition(next == 0 && on == 1, "No next chapter")
    look.rtl = false
    look.before = false
    look.after = true
    show()
    key(" ")
    precondition(on == 2 && !stage.accessibilityPerformShowMenu(), "Unavailable pages have no menu")
    key(" ", .shift)
    precondition(on == 1)
    key("\r")
    precondition(controls == 1)
    precondition(stage.accessibilityPerformPress() && controls == 2)
    look.rtl = true
    show()
    key("\u{f702}", .function)
    precondition(on == 2, "Left turns forward in a right-to-left book")
    key("\u{f703}", .function)
    precondition(on == 1)
    look.rtl = false
    look.wide = false
    show()
    key("\u{f703}", .function)
    precondition(on == 2)
    key("\u{f72d}", .function)
    precondition(on == 3)
    let unavailable = tree(stage).first { $0.accessibilityIdentifier() == "page-3" }!
    precondition(unavailable.accessibilityLabel() == "Page 3. \(Page.cant). A dark harbour.")
    // The other hand's keys do the same, and a key nobody listed is left alone.
    look.after = true
    show()
    next = 0
    key("L", .shift)
    precondition(next == 1)
    key("h")
    precondition(on == 2)
    key("q")
    precondition(on == 2 && shortcuts.count == 13)
    // The left hand's go by where they are, whatever they type. Here that's Russian.
    key("\u{432}", at: 2)
    precondition(on == 3, "The key where D is turns to the right")
    key("\u{444}", at: 0)
    precondition(on == 2, "The key where A is turns to the left")
    next = 0
    key("\u{443}", at: 14)
    precondition(next == 1 && on == 2, "The key where E is goes a chapter to the right")
    key("l")
    // Close up, an arrow moves around the page, and Escape steps back before it leaves.
    key("+")
    key("\u{1B}")
    precondition(BookKey(chord: "Meta+Shift++", act: "", says: "").parts == ("+", ["Meta", "Shift"]))
    precondition(BookKey(chord: "+", act: "", says: "").parts.key == "+")
    show()
    // How close it is, and what it says about it.
    var said: [(Int, Bool)] = []
    stage.neared = { said.append(($0, $1)) }
    let scroll = tree(stage).compactMap { $0 as? NSScrollView }.first { $0.allowsMagnification }!
    func wait() { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.5)) }
    // A busy computer takes longer to get there. What comes after is checked either way.
    func wait(for done: () -> Bool) {
      for _ in 0..<200 where !done() { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05)) }
    }
    // What you see. The number beside it can be a frame behind.
    var whole: Bool { scroll.contentView.bounds == scroll.bounds && scroll.magnification < 1.01 }
    wait()
    said = []
    key("0", .command)
    precondition(said.isEmpty && scroll.magnification == 1, "At the fit there's nothing to fit: \(said) \(scroll.magnification)")
    key("-")
    precondition(said.isEmpty, "A page is never smaller than it fits")
    key("+")
    key("+")
    precondition(said.map(\.0) == [125, 150] && said.allSatisfy(\.1), "Quick presses add up: \(said)")
    wait { abs(scroll.magnification - 1.5) < 0.01 }
    precondition(abs(scroll.magnification - 1.5) < 0.01, "It gets there: \(scroll.magnification)")
    key("-")
    wait { abs(scroll.magnification - 1.25) < 0.01 }
    key("0", .command)
    wait { whole }
    precondition(said.map(\.0) == [125, 150, 125, 100] && whole)
    key("+")
    wait { abs(scroll.magnification - 1.25) < 0.01 }
    stage.step(1)
    wait { whole && said.last! == (100, false) }
    precondition(whole && said.last! == (100, false), "The next page is as it fits, and doesn't say so")
    // So is one you turn to while it's still on its way closer, or on its way to a part of a page.
    for late in [0, 0.08] {
      for look in [false, true] {
        if look { _ = stage.look(at: on, CGRect(x: 0.5, y: 0.5, width: 0.4, height: 0.3), animated: true) } else { key("+") }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: late))
        stage.step(look ? 1 : -1)
        // Long enough for a zoom that wasn't stopped to show, then as long as it needs.
        wait()
        wait { whole }
        precondition(whole, "\(late) \(look): \(scroll.magnification) \(scroll.contentView.bounds)")
      }
    }
    stage.step(-1)
    wait()
    // A part of a page fills the screen, and it's the part you asked for.
    precondition(!stage.look(at: 99, CGRect(x: 0, y: 0, width: 1, height: 1), animated: false), "A page that isn't here")
    precondition(stage.look(at: on, CGRect(x: 0.5, y: 0.5, width: 0.4, height: 0.3), animated: false))
    // Two by three, as tall as the window.
    let seen = scroll.contentView.bounds, tall = 470.0, wide = tall * 2 / 3
    precondition(scroll.magnification > 1.5 && abs(seen.midX - (375 - wide) / 2 - wide * 0.7) < 1 && abs(seen.midY - tall * 0.65) < 1, "\(seen) isn't round that part")
    // Dragged past its edge it gives a little, and comes back.
    func mouse(_ type: CGEventType, _ x: CGFloat = 0) {
      let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: CGPoint(x: 100, y: CGDisplayBounds(CGMainDisplayID()).height - 100), mouseButton: .left)!
      event.setDoubleValueField(.mouseEventDeltaX, value: x)
      let it = NSEvent(cgEvent: event)!
      if type == .leftMouseDown { stage.mouseDown(with: it) } else if type == .leftMouseUp { stage.mouseUp(with: it) } else { stage.mouseDragged(with: it) }
    }
    mouse(.leftMouseDown)
    mouse(.leftMouseDragged, 4000)
    let past = scroll.contentView.bounds.minX
    mouse(.leftMouseUp)
    wait { abs(scroll.contentView.bounds.minX) < 1 }
    precondition(past < -1 && abs(scroll.contentView.bounds.minX) < 1, "past the edge \(past), then \(scroll.contentView.bounds.minX)")
    stage.step(1)
    stage.step(-1)
    wait()
    stage.neared = { _, _ in }
    print("Reader keys, controls and accessible page menus passed")

    next = 0
    look.end = String(repeating: "The next chapter has a long title. ", count: 9)
    show()
    key(" ")
    let ending = tree(stage).compactMap { $0 as? LeafView }.first!
    let label = tree(ending).compactMap { $0 as? NSTextField }.first!
    label.font = .systemFont(ofSize: 36)
    for width in [820, 375, 300] {
      stage.frame.size = CGSize(width: width, height: 260)
      stage.needsLayout = true
      stage.layoutSubtreeIfNeeded()
      let scroller = label.enclosingScrollView!
      precondition(label.frame.width > 0 && label.frame.width <= scroller.contentSize.width)
      precondition(label.frame.minY >= 0 && label.frame.maxY <= scroller.documentView!.frame.height)
      precondition(label.frame.height > scroller.contentSize.height)
      precondition(label.stringValue == look.end)
    }
    let clip = label.enclosingScrollView!.contentView
    key(" ")
    precondition(next == 0 && clip.bounds.minY > 0)
    key(" ", .shift)
    precondition(next == 0 && clip.bounds.minY == 0)
    for _ in 0..<40 where next == 0 { key("\u{f72d}", .function) }
    precondition(next == 1)
    for transition in ["slide", "fade"] {
      look.turn = transition
      stage.show(look, keys: Self.told, taps: true, go: (1, 1))
      key(" ")
      stage.show(look, keys: Self.told, taps: true, go: (1, 2))
      key(" ")
      RunLoop.main.run(until: Date().addingTimeInterval(0.6))
      precondition(on == 2, "A jump during a turn must not block the next page")
    }
    print("Enlarged chapter endings fit horizontally and scroll before leaving the chapter")

    // A click in the middle acts at once. A second straight after it takes that back and looks closer, and one at the side only
    // ever turns the page.
    func click(_ x: CGFloat, _ count: Int) {
      for kind in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
        let event = NSEvent.mouseEvent(with: kind, location: NSPoint(x: x, y: 200), modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0, clickCount: count, pressure: 1)!
        if kind == .leftMouseDown { stage.mouseDown(with: event) } else { stage.mouseUp(with: event) }
      }
    }
    presses = []
    click(188, 1)
    precondition(presses == [""], "The controls wait for nothing")
    click(10, 2)
    precondition(presses == [""], "A press at the side isn't the second half of anything")
    RunLoop.main.run(until: Date().addingTimeInterval(0.6))
    click(188, 1)
    click(188, 2)
    precondition(presses == ["", "", "twice"])
    return stage
  }

  /// Pages of an online chapter come one by one, and only then is it known how big they are.
  @MainActor static func checkPairs() {
    let stage = Stage(frame: NSRect(x: 0, y: 0, width: 900, height: 600))
    var on = (0, 0), kept: [[Int]] = [], rows = "", asked = 0
    stage.turned = { on = ($0, $1) }
    stage.pairing.ask = { told in
      let told = try! JSONSerialization.jsonObject(with: Data(told.utf8)) as! [String: Any]
      kept = (told["kept"] as! [[Int]]).sorted { $0[0] < $1[0] }
      asked += 1
      return rows.isEmpty ? nil : "{\"rows\":\(rows)}"
    }
    let all = (1...8).map { "{\"at\":\($0),\"print\":\"online/pairs/b/\($0)\",\"wide\":2,\"tall\":3,\"opens\":false}" }
    func pairs(_ counts: [Int]) -> String {
      var from = 0
      return "[" + counts.map { count in defer { from += count }; return "[\(all[from..<from + count].joined(separator: ","))]" }.joined(separator: ",") + "]"
    }
    func leaf() -> LeafView { stage.subviews[0].subviews.flatMap(\.subviews).flatMap(\.subviews).compactMap { $0 as? LeafView }.first! }
    func came(_ page: Int, _ wide: Int, _ tall: Int) {
      precondition(Shapes.shared.add("online/pairs/b/\(page)", wide: wide, tall: tall))
      stage.pages.shaped()
    }
    for rtl in [false, true] {
      var look = Stage.Look(rows: pairs([2, 2, 2, 2]), base: "http://[", rtl: rtl, wide: true, turn: "none", end: "Done")
      rows = ""
      stage.show(look, keys: Self.told, taps: true, go: (1, rtl ? 10 : 1))
      precondition(on == (1, 2) && kept.isEmpty)
      stage.turn(to: 1, animated: false)
      precondition(on == (3, 4))
      // A wide page further on pairs up what's between, and what you're looking at isn't even drawn again.
      let before = leaf()
      rows = "[2,2,1,1,2]"
      came(6, 1200, 900 + (rtl ? 1 : 0))
      precondition(kept == [[0, 2], [2, 2]] && leaf() === before && on == (3, 4))
      stage.turn(to: before.index + 1, animated: false)
      precondition(on == (5, 5))
      stage.turn(to: 0, animated: false)
      // Two pages in front of you that can't share: the one you're on stays.
      rows = "[1,1,2,1,1,2]"
      came(2, 1200, 900 + (rtl ? 1 : 0))
      precondition(on == (1, 1) && leaf() !== before)
      // The ending stays the ending, however many leaves come before it.
      stage.turn(to: 99, animated: false)
      let end = leaf(), last = end.index
      rows = "[1,1,1,1,1,1,2]"
      came(3, 1200, 900 + (rtl ? 1 : 0))
      precondition(leaf() === end && end.index == last + 1)
      // Another theme keeps what you saw. Moving the pairs yourself starts again, on the page you're on.
      stage.turn(to: 6, animated: false)
      precondition(on == (7, 8))
      look.paper = "white"
      stage.show(look, keys: Self.told, taps: true, go: (1, rtl ? 10 : 1))
      precondition(on == (7, 8) && !kept.isEmpty)
      (look.shift, look.rows, rows) = ("drawn", pairs([1, 1, 1, 1, 1, 1, 1, 1]), "[1,1,1,1,1,1,1,1]")
      stage.show(look, keys: Self.told, taps: true, go: (1, rtl ? 10 : 1))
      precondition(on == (7, 7) && kept.isEmpty, "\(on) \(kept)")
    }
    // A chapter on the shelf has its shapes already. Moving its pairs keeps your page too.
    asked = 0
    let shelf = { (counts: [Int]) in Stage.Look(rows: pairs(counts).replacingOccurrences(of: "online/", with: ""), base: "http://[", wide: true, turn: "none") }
    stage.show(shelf([2, 2, 2, 2]), keys: Self.told, taps: true, go: (5, 20))
    precondition(on == (5, 6))
    stage.show(shelf([1, 2, 2, 2, 1]), keys: Self.told, taps: true, go: (5, 20))
    precondition(on == (4, 5) && asked == 0)
    print("Pages pair up as they come, and what you've seen stays where it is")
  }

  static func checkBlank() {
    func page(_ draw: (CGContext) -> Void) -> CGRect {
      let paper = CGContext(data: nil, width: 600, height: 900, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue)!
      paper.setFillColor(gray: 1, alpha: 1)
      paper.fill(CGRect(x: 0, y: 0, width: 600, height: 900))
      paper.setFillColor(gray: 0, alpha: 1)
      draw(paper)
      return Trim.look(paper.makeImage()!)
    }
    precondition(page { _ in } == Trim.whole, "A blank page keeps its size")
    precondition(page { $0.fill(CGRect(x: 0, y: 0, width: 600, height: 900)) } == Trim.whole, "So does a black one")
    precondition(page { $0.fill(CGRect(x: 300, y: 450, width: 2, height: 2)) } == Trim.whole, "Dust isn't a drawing")
    precondition(page { $0.fill(CGRect(x: 0, y: 0, width: 8, height: 900)) } == Trim.whole, "Nor is the shadow of a scan")
    let drawn = page { $0.fill(CGRect(x: 60, y: 60, width: 480, height: 780)) }
    precondition(drawn.width < 0.85 && drawn.height < 0.95, "\(drawn)")
    let words = page { $0.fill(CGRect(x: 250, y: 440, width: 100, height: 20)) }
    precondition(words.width < 0.8, "A few words in the middle are still a page to trim")
    print("Trimming leaves blank pages as they are")
  }

  /// Ordinary pages are all got ready. Enormous scans only as far as they fit, and the ones on the screen whatever their size.
  static func checkNear() {
    func near(_ wide: Double, _ tall: Double, _ here: Range<Int>) -> [String] {
      let rows = (1...20).map { [Page(at: $0, print: "\($0)", wide: wide, tall: tall, opens: true, alt: nil)] }
      return Pages.near(Leaf.all(rows, wide: false, sides: false, rtl: false, before: false, after: false), here)
    }
    precondition(near(2000, 3000, 4..<5) == ["5", "6", "7", "3", "4", "8", "9", "10"])
    precondition(near(5000, 6400, 4..<5) == ["5", "6", "7"])
    precondition(near(10_000, 10_000, 4..<9) == ["5", "6", "7", "8", "9"])
    precondition(near(2000, 3000, 19..<20) == ["20", "18", "19"])
    // More on the screen than are ever got ready.
    precondition(near(2000, 3000, 2..<12) == (3...12).map(String.init) + ["1", "2"])
    print("Pages near you are got ready, as many as fit")
  }
  @MainActor static func main() async {
    checkBlank()
    let stage = checkReader()
    checkPairs()
    checkNear()
    await checkPanels()
    precondition(URLProtocol.registerClass(TrimProbe.self))
    defer { URLProtocol.unregisterClass(TrimProbe.self) }
    let unsupported = Stage.Look(rows: """
      [[{"at":1,"print":"unavailable","wide":400,"tall":600,"opens":false}]]
      """, base: "trim-test://book", trim: true)
    stage.show(unsupported, keys: Self.told, taps: true, go: (1, 1))
    precondition(stage.spread?.slots.first?.page?.opens == false)
    precondition(stage.zone(1) == -1 && stage.zone(stage.bounds.midX) == 0 && stage.zone(stage.bounds.maxX) == 1)
    await stage.known()
    precondition(!TrimProbe.fetched.withLock { $0 })
    print("Trimming leaves unsupported pages alone and tap zones follow the stage width")
  }
}
