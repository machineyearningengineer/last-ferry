import AppKit

/// Draws a page for every print asked for. How wide the picture is says which page it is.
private final class Drawn: URLProtocol, @unchecked Sendable {
  override class func canInit(with request: URLRequest) -> Bool { request.url?.scheme == "panel-test" }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func stopLoading() {}
  override func startLoading() {
    let (wide, tall) = (800 + Int(request.url!.lastPathComponent)!, 1200)
    let paper = CGContext(data: nil, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    paper.fill(CGRect(x: 0, y: 0, width: wide, height: tall))
    let data = NSBitmapImageRep(cgImage: paper.makeImage()!).representation(using: .png, properties: [:])!
    client?.urlProtocol(self, didReceive: HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: ["Content-Type": "image/png"])!, cacheStoragePolicy: .notAllowed)
    client?.urlProtocol(self, didLoad: data)
    client?.urlProtocolDidFinishLoading(self)
  }
}

extension CheckReader {
  /// Going from one panel to the next, on the real stage with pictures it really fetched.
  @MainActor static func checkPanels() async {
    precondition(URLProtocol.registerClass(Drawn.self))
    defer { URLProtocol.unregisterClass(Drawn.self) }
    // One across the top and two under it, a page it isn't sure about, and two across.
    let top = CGRect(x: 0.05, y: 0.05, width: 0.9, height: 0.4), left = CGRect(x: 0.05, y: 0.5, width: 0.43, height: 0.45), right = CGRect(x: 0.52, y: 0.5, width: 0.43, height: 0.45)
    let first = CGRect(x: 0.05, y: 0.05, width: 0.43, height: 0.3), second = CGRect(x: 0.52, y: 0.05, width: 0.43, height: 0.3)
    let all: @Sendable (CGImage, Bool) -> [CGRect] = { image, rtl in
      switch image.width {
      case 801: rtl ? [top, right, left] : [top, left, right]
      case 803: rtl ? [second, first] : [first, second]
      default: []
      }
    }
    var on = 0, said: [(Int, Bool)] = [], beyond: [Int] = []
    func made(_ wide: CGFloat) -> (Stage, NSScrollView) {
      let stage = Stage(frame: NSRect(x: 0, y: 0, width: wide, height: 600))
      stage.turned = { page, _ in on = page }
      stage.neared = { said.append(($0, $1)) }
      stage.beyond = { beyond.append($0) }
      func tree(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap { tree($0) } }
      return (stage, tree(stage).compactMap { $0 as? NSScrollView }.first { $0.allowsMagnification }!)
    }
    let pages = (1...3).map { "{\"at\":\($0),\"print\":\"\($0)\",\"wide\":800,\"tall\":1200,\"opens\":true}" }
    func look(_ rows: [[Int]], rtl: Bool = false, wide: Bool = false, turn: String = "none", after: Bool = false) -> Stage.Look {
      .init(rows: "[" + rows.map { "[" + $0.map { pages[$0 - 1] }.joined(separator: ",") + "]" }.joined(separator: ",") + "]", base: "panel-test://book", rtl: rtl, wide: wide, turn: turn, end: "Done", after: after)
    }
    // Long enough for a Mac that's busy with something else.
    func wait(_ line: UInt = #line, _ until: () -> Bool) async {
      for _ in 0..<2000 where !until() { try? await Task.sleep(for: .milliseconds(10)) }
      precondition(until(), "It never came", line: line)
    }
    func key(_ stage: Stage, _ text: String, _ flags: NSEvent.ModifierFlags = []) {
      stage.keyDown(with: NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: false, keyCode: 127)!)
    }
    func click(_ stage: Stage, _ x: CGFloat, _ y: CGFloat, _ count: Int) {
      for kind in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
        let event = NSEvent.mouseEvent(with: kind, location: NSPoint(x: x, y: 600 - y), modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0, clickCount: count, pressure: 1)!
        if kind == .leftMouseDown { stage.mouseDown(with: event) } else { stage.mouseUp(with: event) }
      }
    }

    for rtl in [false, true] {
      let (stage, scroll) = made(400)
      // `part` is where you should be: all of it in sight, and as big as the window lets it be.
      func at(_ page: Int, _ part: CGRect?, _ line: UInt = #line) {
        precondition(on == page, "On page \(on), not \(page)", line: line)
        precondition((stage.panels.stop?.part ?? Trim.whole) == (part ?? Trim.whole), "At \(String(describing: stage.panels.stop))", line: line)
        let seen = scroll.contentView.bounds
        guard let part else { return precondition(scroll.magnification < 1.01 && seen == scroll.bounds, "All of it, not \(seen)", line: line) }
        let place = CGRect(x: part.minX * 400, y: part.minY * 600, width: part.width * 400, height: part.height * 600)
        precondition(seen.insetBy(dx: -0.5, dy: -0.5).contains(place), "\(seen) cuts \(place)", line: line)
        let full = max(place.width / seen.width, place.height / seen.height)
        precondition(full > 0.9 && full < 0.96, "It fills \(full) of the window", line: line)
      }
      // The same, once it has got there.
      func gets(_ page: Int, _ part: CGRect?, _ line: UInt = #line) async {
        let room = CGRect(x: 0, y: 0, width: 400, height: 600)
        let goal = part.map { Near.look(at: CGRect(x: $0.minX * 400, y: $0.minY * 600, width: $0.width * 400, height: $0.height * 600), in: room.size).seen } ?? room
        await wait(line) {
          let seen = scroll.contentView.bounds
          if part == nil { return on == page && seen == goal && scroll.magnification < 1.01 }
          return on == page && abs(seen.minX - goal.minX) < 0.01 && abs(seen.minY - goal.minY) < 0.01 && abs(seen.width - goal.width) < 0.01
        }
        at(page, part, line)
      }
      let (near, far) = rtl ? (right, left) : (left, right), (one, two) = rtl ? (second, first) : (first, second)
      // Before it's been found, and with nothing to find it, a page is as it always was.
      stage.show(look([[1], [2], [3]], rtl: rtl), keys: told, taps: true, go: (1, 1))
      stage.layoutSubtreeIfNeeded()
      precondition(!stage.enter(at: nil))
      stage.pages.finds = all
      stage.turn(to: 1, animated: false)
      stage.turn(to: 0, animated: false)
      await wait { (1...3).allSatisfy { stage.pages.panels["\($0)"] != nil } }
      key(stage, "z")
      await gets(1, top)
      precondition(said.last!.0 > 100 && said.contains { $0.0 > 100 && $0.1 }, "It says how close once")
      for (press, page, part) in [(" ", 1, near), (" ", 1, far), (" ", 2, nil), (" ", 3, one), (" ", 3, two)] as [(String, Int, CGRect?)] {
        said = []
        key(stage, press)
        await gets(page, part)
        precondition(!said.contains { $0.1 }, "It doesn't say so at each panel")
      }
      // Back the same way, and a page you go back to starts at its last one.
      for (page, part) in [(3, one), (2, nil), (1, far), (1, near), (1, top), (1, top)] as [(Int, CGRect?)] {
        key(stage, " ", .shift)
        await gets(page, part)
      }
      // The arrows follow the book.
      key(stage, rtl ? "\u{f702}" : "\u{f703}", .function)
      await gets(1, near)
      // The sides of the window are still for turning, and the middle for the controls.
      click(stage, rtl ? 10 : 390, 300, 1)
      await gets(1, far)
      // Another size of window, still the same panel.
      stage.frame.size = CGSize(width: 400, height: 500)
      stage.layoutSubtreeIfNeeded()
      precondition(stage.panels.stop?.number == 3 && scroll.magnification > 1.1)
      stage.frame.size = CGSize(width: 400, height: 600)
      stage.layoutSubtreeIfNeeded()
      at(1, far)
      // Escape puts the page back, and only then leaves the book.
      key(stage, "\u{1B}")
      await gets(1, nil)
      precondition(!stage.panels.on && !stage.unzoom())
      key(stage, " ")
      await gets(2, nil)
      precondition(!stage.panels.on)
      // Twice in the middle of a page it isn't sure about looks closer, as it always did.
      click(stage, 200, 300, 1)
      click(stage, 200, 300, 2)
      await wait { abs(scroll.magnification - 2) < 0.01 }
      precondition(!stage.panels.on)
      key(stage, "z")
      await gets(2, nil)
      // And on one it is sure about, goes to the panel under it. Twice again is the way out.
      stage.turn(to: 0, animated: false)
      click(stage, 210, 420, 1)
      click(stage, 210, 420, 2)
      await gets(1, right)
      click(stage, 210, 300, 1)
      click(stage, 210, 300, 2)
      await gets(1, nil)
      precondition(!stage.panels.on)
      // Going to another page keeps it, and starts at that page's first.
      key(stage, "z")
      stage.turn(to: 2, animated: false)
      at(3, one)
      // Closer still moves the page about, and the next press goes on.
      stage.closer(true)
      await wait { abs(scroll.magnification * 100 - CGFloat(stage.told)) < 1 }
      precondition(stage.loose)
      key(stage, " ")
      await gets(3, two)
      // Further away is a way out.
      key(stage, "-")
      await gets(3, nil)
      precondition(!stage.panels.on)
    }

    // Presses that come while a page is turning each count, and none of them skips a panel.
    for turn in ["slide", "fade"] {
      let (stage, _) = made(400)
      stage.pages.finds = all
      stage.show(look([[1], [3], [2]], turn: turn, after: true), keys: told, taps: true, go: (1, 1))
      stage.layoutSubtreeIfNeeded()
      await wait { stage.pages.panels["1"] != nil && stage.pages.panels["3"] != nil }
      key(stage, "z")
      for _ in 0..<2 { key(stage, " ") }
      precondition(stage.panels.stop?.number == 3)
      for _ in 0..<2 { key(stage, " ") }
      await wait { stage.still && on == 3 }
      precondition(stage.panels.stop?.number == 2, "\(turn): \(String(describing: stage.panels.stop))")
      // Three more: the whole page, the ending, and the next chapter once.
      beyond = []
      key(stage, " ")
      await wait { stage.still && on == 2 }
      precondition(stage.panels.stop?.number == 0)
      for _ in 0..<3 { key(stage, " ") }
      await wait { !beyond.isEmpty }
      precondition(beyond.count == 1 && beyond[0] == 1, "\(turn): \(beyond)")
    }

    // Two pages side by side are read one at a time. The one it isn't sure about is a stop of its own.
    for rtl in [false, true] {
      let (stage, scroll) = made(900)
      stage.pages.finds = all
      stage.show(look([[1, 2], [3]], rtl: rtl, wide: true), keys: told, taps: true, go: (1, 1))
      stage.layoutSubtreeIfNeeded()
      await wait { (1...3).allSatisfy { stage.pages.panels["\($0)"] != nil } }
      key(stage, "z")
      var seen: [String] = []
      for _ in 0..<4 {
        let stop = stage.panels.stop!
        seen.append("\(stop.page).\(stop.number)")
        // A whole page is as tall as the window already, so you see both.
        await wait {
          let middle = scroll.contentView.bounds.midX
          return stop.number == 0 ? middle == 450 : middle != 450 && (middle < 450) == !rtl
        }
        key(stage, " ")
      }
      precondition(seen == ["1.1", "1.2", "1.3", "2.0"], "\(seen)")
      await wait { stage.still && on == 3 }
      precondition(stage.panels.stop?.number == 1)
    }

    // Found only after you got there. The page shows at once, and goes to its first panel, or its last if you were going back.
    for back in [false, true] {
      let gate = DispatchSemaphore(value: 0)
      let slow: @Sendable (CGImage, Bool) -> [CGRect] = { image, rtl in
        if image.width == 803 { gate.wait() }
        return all(image, rtl)
      }
      let (stage, _) = made(400)
      stage.pages.finds = slow
      // By itself first. They're found one at a time, and the other could be first in line.
      stage.show(look([[1]]), keys: told, taps: true, go: (1, 1))
      stage.layoutSubtreeIfNeeded()
      await wait { stage.pages.panels["1"] != nil }
      stage.show(look(back ? [[3], [2], [1]] : [[1], [3]]), keys: told, taps: true, go: (1, 1))
      stage.layoutSubtreeIfNeeded()
      key(stage, "z")
      // Back past the page it isn't sure about, or on past the other two panels.
      for _ in 0..<(back ? 2 : 3) { key(stage, " ", back ? .shift : []) }
      precondition(on == 3 && stage.panels.stop?.number == 0, "The page doesn't wait")
      gate.signal()
      await wait { stage.pages.panels["3"] != nil }
      await wait { stage.panels.stop?.number != 0 }
      precondition(stage.panels.stop?.number == (back ? 2 : 1), "\(back) \(String(describing: stage.panels.stop))")
    }
    print("Panels are read in order, across pages, and none is skipped")
  }
}
