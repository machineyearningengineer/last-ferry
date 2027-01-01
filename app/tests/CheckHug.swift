import AppKit

/// No book is on its way off a shelf here.
enum Taken {
  static func hold() async {}
  static func go() async {}
}

/// Where the window goes when it's just the page, and that the shelf gets its own back.
@main @MainActor struct CheckHug {
  static func main() async {
    let room = CGRect(x: 0, y: 40, width: 1440, height: 830), least = CGSize(width: 480, height: 400)
    let shelf = CGRect(x: 100, y: 80, width: 1120, height: 760)
    func fit(_ shape: CGFloat, _ was: CGRect, tall: CGFloat = 760) -> CGRect { Fit.frame(around: was, shape: shape, tall: tall, room: room, least: least) }
    let two = fit(1.4, shelf), one = fit(0.7, two)
    precondition(two.height == 760 && two.width == 1064 && abs(two.midX - shelf.midX) <= 1, "two pages, as tall as it was, where it was: \(two)")
    precondition(one.height == 760 && one.width == 532 && abs(one.midX - two.midX) <= 1, "one page is half of it, in the same place: \(one)")
    precondition(fit(0.7, one) == one, "it settles")
    precondition(room.contains(fit(1.4, CGRect(x: 1300, y: 700, width: 600, height: 760), tall: 2000)), "never off the screen")
    let wide = fit(4, shelf)
    precondition(wide.width == room.width && wide.height == least.height, "a very wide page is as wide as the screen: \(wide)")
    precondition(fit(0.2, shelf).width == least.width, "never too thin for its buttons")
    precondition(fit(0.6, shelf, tall: 640).size == CGSize(width: 480, height: 800), "a thin page in a short window gets taller, not barer")
    precondition(fit(0, shelf) == shelf, "no shape, no change")

    // The real thing, in a window that's never shown.
    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)
    let window = NSWindow(contentRect: shelf, styleMask: [.titled, .closable, .resizable, .miniaturizable, .fullSizeContentView], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentMinSize = least
    let name = "check-hug-\(ProcessInfo.processInfo.processIdentifier)"
    window.setFrameAutosaveName(name)
    defer { NSWindow.removeFrame(usingName: name) }
    window.setFrame(CGRect(x: 60, y: 90, width: 1000, height: 700), display: false)
    let was = window.frame, green = window.standardWindowButton(.zoomButton)!, usual = green.action
    func kept() -> String { UserDefaults.standard.string(forKey: "NSWindow Frame \(name)") ?? "" }

    // The first window waits out of sight for what you left, then opens once.
    let curtain = Curtain.shared, box = CGRect(x: 0, y: 0, width: 1000, height: 700)
    precondition(Curtain.shape(box, 0).boundingBox == CGRect(x: 452, y: 347, width: 96, height: 6) && Curtain.shape(box, 1).boundingBox == box, "from a line in the middle to all of it")
    var opened = 0
    curtain.opened = { opened += 1 }
    curtain.hang(window)
    precondition(curtain.closed && window.alphaValue == 0)
    let began = CACurrentMediaTime()
    await curtain.open(reading: true)
    precondition(!curtain.closed && window.alphaValue == 1 && opened == 1 && CACurrentMediaTime() - began < 0.8, "a page that never comes doesn't keep it shut")
    curtain.hang(window)
    await curtain.open(reading: false)
    precondition(!curtain.closed && window.alphaValue == 1 && opened == 1, "only once")

    let hug = Hug.shared
    UserDefaults.standard.removeObject(forKey: "reading-tall")
    defer { UserDefaults.standard.removeObject(forKey: "reading-tall") }
    let high = window.screen!.visibleFrame.height
    let roomy = await hug.hold(0.7, in: window)
    precondition(roomy, "the shelf has room for two")
    let page = window.frame
    precondition(abs(page.width / page.height - 0.7) < 0.01 && page.height == high, "the page's shape, top to bottom: \(page)")
    precondition(window.contentAspectRatio != .zero && green.action != usual)
    precondition(window.frameAutosaveName == "" && kept().hasPrefix("60 90 1000 700 "), "what's remembered is the shelf's: \(kept())")
    _ = await hug.hold(0.71, in: window)
    precondition(window.frame == page, "a page that's a hair wider moves nothing")
    _ = await hug.hold(1.4, in: window)
    precondition(window.frame.width > page.width, "two pages are wider")
    window.setFrame(CGRect(x: 60, y: 90, width: 910, height: 650), display: false)
    NotificationCenter.default.post(name: NSWindow.didEndLiveResizeNotification, object: window)
    _ = await hug.hold(0.8, in: window)
    precondition(window.frame.size == CGSize(width: 520, height: 650), "pulled shorter, it stays that tall: \(window.frame)")
    _ = await hug.hold(0, in: window)
    precondition(window.frame == was, "the shelf has its place back: \(window.frame)")
    precondition(window.frameAutosaveName == name && green.action == usual && window.contentAspectRatio == .zero, "and nothing of the page's is left on it")
    window.setFrame(CGRect(x: 60, y: 90, width: 1000, height: 640), display: false)
    precondition(window.frame.height == 640 && window.frame.width == 1000, "it's any shape you like again")
    print("the window takes the page's shape, and the shelf gets its own back")
  }
}
