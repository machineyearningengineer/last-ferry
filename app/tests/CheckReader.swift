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
  @MainActor static func checkReader() -> Stage {
    _ = NSApplication.shared
    let stage = Stage(frame: NSRect(x: 0, y: 0, width: 375, height: 470))
    var on = 0, menu = 0, controls = 0, next = 0
    stage.turned = { page, _ in on = page }
    stage.held = { menu = $0 }
    stage.middle = { controls += 1 }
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
      stage.show(look, taps: true, go: (1, 0))
      stage.layoutSubtreeIfNeeded()
    }
    func key(_ text: String, _ flags: NSEvent.ModifierFlags = [], repeated: Bool = false) {
      let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0,
        windowNumber: 0, context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: repeated, keyCode: 0)!
      stage.keyDown(with: event)
    }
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
    precondition(shortcuts == (0...9).map(String.init) + ["contents", "page", "return"])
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
    print("Reader keys, controls and accessible page menus passed")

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
      stage.show(look, taps: true, go: (1, 1))
      key(" ")
      stage.show(look, taps: true, go: (1, 2))
      key(" ")
      RunLoop.main.run(until: Date().addingTimeInterval(0.6))
      precondition(on == 2, "A jump during a turn must not block the next page")
    }
    print("Enlarged chapter endings fit horizontally and scroll before leaving the chapter")

    return stage
  }

  @MainActor static func main() async {
    let stage = checkReader()
    precondition(URLProtocol.registerClass(TrimProbe.self))
    defer { URLProtocol.unregisterClass(TrimProbe.self) }
    let unsupported = Stage.Look(rows: """
      [[{"at":1,"print":"unavailable","wide":400,"tall":600,"opens":false}]]
      """, base: "trim-test://book", trim: true)
    stage.show(unsupported, taps: true, go: (1, 1))
    precondition(stage.spread?.slots.first?.page?.opens == false)
    precondition(stage.zone(1) == -1 && stage.zone(stage.bounds.midX) == 0 && stage.zone(stage.bounds.maxX) == 1)
    await stage.known()
    precondition(!TrimProbe.fetched.withLock { $0 })
    print("Trimming leaves unsupported pages alone and tap zones follow the stage width")
  }
}
