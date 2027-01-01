import AppKit

/// Where the window goes when it's only as big as the page. Worked out from what it's given, so it can be checked by itself.
nonisolated struct Fit {
  /// As tall as you like to read, as wide as that makes the page, and never off the screen. It stays centred where it was.
  static func frame(around was: CGRect, shape: CGFloat, tall: CGFloat, room: CGRect, least: CGSize) -> CGRect {
    guard shape > 0, room.width > 0, room.height > 0 else { return was }
    var high = min(max(tall, least.height), room.height), wide = high * shape
    // One thin page in a short window is a little taller instead, so there's nothing beside it.
    if wide < least.width { (wide, high) = (least.width, min(least.width / shape, room.height)) }
    if wide > room.width { (wide, high) = (room.width, room.width / shape) }
    wide = min(max(wide, least.width), room.width)
    high = min(max(high, least.height), room.height)
    let x = min(max(was.midX - wide / 2, room.minX), room.maxX - wide), y = min(max(was.midY - high / 2, room.minY), room.maxY - high)
    return CGRect(x: x.rounded(), y: y.rounded(), width: wide.rounded(), height: high.rounded())
  }
}

/// Just the page, on a Mac. The window takes the shape of what you're reading and your desktop goes quiet behind it. The shelf
/// gets its own size and place back when you leave, and they're the ones that are remembered if Ferry closes first.
/// Nothing here runs as the page turns: the shape only changes when the layout does.
@MainActor final class Hug {
  static let shared = Hug()
  /// How dark it gets round the page, in a window and when it fills the screen.
  private static let soft: CGFloat = 0.35, deep: CGFloat = 0.92
  private static let height = "reading-tall"

  private weak var window: NSWindow?
  private var shape: CGFloat = 0, full = false, name = ""
  /// The shelf's own frame, while the window isn't using it.
  private var shelf: CGRect?
  private var dusk: NSWindow?, shade: CGFloat = 0
  private var watching: [any NSObjectProtocol] = []
  private var green: (target: AnyObject?, action: Selector?)?
  /// Waiting for the Mac's own full screen to end, when that's where you opened the book.
  private var later: (any NSObjectProtocol)?

  private var native: Bool { window?.styleMask.contains(.fullScreen) == true }
  private static var calm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }

  /// Nothing for `shape` gives the shelf its window back. Says whether that window has room for two things side by side.
  func hold(_ next: CGFloat, in front: NSWindow?) async -> Bool {
    guard next > 0 else {
      await back()
      return false
    }
    // Pages are never all the same size. A hair's difference isn't worth moving a window for.
    guard shelf == nil || abs(next - shape) > 0.02 else { return roomy }
    shape = next
    if shelf == nil {
      guard let front else { return false }
      // A book that's off the shelf and still shut waits while the window goes round it, and opens onto the page where it stays.
      await Taken.hold()
      guard shape == next, shelf == nil else {
        await Taken.go()
        return roomy
      }
      guard !front.styleMask.contains(.fullScreen) else {
        wait(front)
        await Taken.go()
        return false
      }
      begin(front)
    }
    if Curtain.shared.closed { Curtain.shared.opened = { [weak self] in self?.dim() } }
    await fit()
    await Taken.go()
    return roomy
  }
  private func wait(_ front: NSWindow) {
    guard later == nil else { return }
    later = NotificationCenter.default.addObserver(forName: NSWindow.didExitFullScreenNotification, object: front, queue: .main) { [weak self, weak front] _ in
      MainActor.assumeIsolated {
        guard let self else { return }
        self.later.map(NotificationCenter.default.removeObserver)
        self.later = nil
        guard self.shape > 0, self.shelf == nil, let front else { return }
        self.begin(front)
        Task { await self.fit() }
      }
    }
  }
  private var roomy: Bool { shelf.map { $0.width >= 900 && $0.width > $0.height } ?? false }

  private func begin(_ front: NSWindow) {
    window = front
    (shelf, name) = (front.frame, front.frameAutosaveName)
    if name != "" {
      front.saveFrame(usingName: name)
      front.setFrameAutosaveName("")
    }
    if let button = front.standardWindowButton(.zoomButton) {
      green = (button.target, button.action)
      (button.target, button.action) = (self, #selector(filled))
    }
    func hear(_ name: Notification.Name, _ from: AnyObject?, _ then: @escaping @MainActor (Hug) -> Void) {
      watching.append(NotificationCenter.default.addObserver(forName: name, object: from, queue: .main) { [weak self] _ in
        MainActor.assumeIsolated { if let self { then(self) } }
      })
    }
    hear(NSWindow.didEndLiveResizeNotification, front) { $0.resized() }
    // The Mac's own full screen is a place of its own, with nothing behind it.
    hear(NSWindow.willEnterFullScreenNotification, front) { $0.free(); $0.lift() }
    hear(NSWindow.didExitFullScreenNotification, front) { hug in Task { if hug.shape > 0 { await hug.fit() } else { await hug.back() } } }
    hear(NSWindow.willMiniaturizeNotification, front) { $0.lift() }
    hear(NSWindow.didDeminiaturizeNotification, front) { $0.dim() }
    hear(NSWindow.willCloseNotification, front) { $0.end() }
    hear(NSWindow.didChangeScreenNotification, front) { $0.dim() }
    hear(NSApplication.didResignActiveNotification, NSApp) { $0.lift() }
    hear(NSApplication.didBecomeActiveNotification, NSApp) { $0.dim() }
    hear(NSApplication.didChangeScreenParametersNotification, NSApp) { hug in Task { await hug.fit() } }
  }

  /// Gives the shelf its window back, and answers once it has it.
  func back() async {
    shape = 0
    // Coming out of the Mac's own full screen is its own move. The shelf has its window back after that.
    guard let window, let shelf, !native else { return }
    let was = name
    lift()
    end()
    await move(window, to: shelf)
    if was != "" { window.setFrameAutosaveName(was) }
  }
  /// Forgets all of it but where the window is.
  private func end() {
    free()
    full = false
    NSApp.presentationOptions = []
    watching.forEach(NotificationCenter.default.removeObserver)
    watching = []
    if let green, let button = window?.standardWindowButton(.zoomButton) { (button.target, button.action) = (green.target, green.action) }
    (green, shelf, window, dusk) = (nil, nil, nil, nil)
  }

  /// The green button, or a key. It's Ferry's own way of filling the screen: no other space to slide to, and the page in the middle.
  @objc private func filled() { fill(window) }
  func fill(_ front: NSWindow?) {
    guard shelf != nil, !native else { front?.toggleFullScreen(nil); return }
    full.toggle()
    Task { await fit() }
  }

  private func fit() async {
    guard let window, shelf != nil, shape > 0, !native else { return }
    NSApp.presentationOptions = full && NSApp.isActive ? [.autoHideDock, .autoHideMenuBar] : []
    dim()
    guard let screen = window.screen ?? .main else { return }
    var room = screen.visibleFrame
    if full {
      room = screen.frame
      room.size.height -= screen.safeAreaInsets.top
    }
    let liked = UserDefaults.standard.double(forKey: Self.height), tall = full || liked <= 0 ? room.height : liked
    free()
    await move(window, to: Fit.frame(around: full ? room : window.frame, shape: shape, tall: tall, room: room, least: window.contentMinSize))
    // Pulled by a corner, it keeps its shape.
    guard self.window === window, shape > 0, !native else { return }
    window.contentAspectRatio = window.contentRect(forFrameRect: window.frame).size
  }
  /// Setting steps is how a window forgets the shape it had to keep.
  private func free() { window?.contentResizeIncrements = NSSize(width: 1, height: 1) }
  private func resized() {
    guard !full, !native, let window, let screen = window.screen else { return }
    // Pulled right to the top and bottom, it's that on any screen.
    let high = window.frame.height
    UserDefaults.standard.set(high < screen.visibleFrame.height - 8 ? Double(high) : 0, forKey: Self.height)
  }
  private func move(_ window: NSWindow, to frame: CGRect) async {
    guard window.frame != frame else { return }
    guard window.isVisible, !Self.calm, !Curtain.shared.closed else { return window.setFrame(frame, display: true) }
    await withCheckedContinuation { done in
      NSAnimationContext.runAnimationGroup { how in
        (how.duration, how.timingFunction) = (Move.cross.time, Move.cross.curve)
        window.animator().setFrame(frame, display: true)
      } completionHandler: { done.resume() }
    }
  }

  /// Only while you're here. It's the same screen's dark, just under the page, and everything else is as you left it.
  private func dim() {
    guard let window, shape > 0, window.isVisible, !Curtain.shared.closed, !window.isMiniaturized, !native, NSApp.isActive, let screen = window.screen else { return }
    let night = dusk ?? Self.night()
    dusk = night
    // In a window it's only shade, and a click goes to whatever is under it. Filling the screen, there's nothing else to click.
    night.ignoresMouseEvents = !full
    night.setFrame(screen.frame, display: false)
    night.order(.below, relativeTo: window.windowNumber)
    if full { NSApp.presentationOptions = [.autoHideDock, .autoHideMenuBar] }
    fade(night, to: full ? Self.deep : Self.soft)
  }
  private func lift() {
    if NSApp.presentationOptions != [] { NSApp.presentationOptions = [] }
    guard let dusk, dusk.isVisible else { return }
    dusk.ignoresMouseEvents = true
    fade(dusk, to: 0)
  }
  private func fade(_ night: NSWindow, to part: CGFloat) {
    shade = part
    NSAnimationContext.runAnimationGroup { how in
      let move = part == 0 ? Move.cast : .cross
      (how.duration, how.timingFunction) = (Self.calm ? 0 : move.time, move.curve)
      night.animator().alphaValue = part
    } completionHandler: { [weak self] in
      // It may have been wanted again since.
      MainActor.assumeIsolated { if part == 0, self?.shade == 0 || self?.dusk !== night { night.orderOut(nil) } }
    }
  }
  private static func night() -> NSWindow {
    let night = Dusk(contentRect: .zero, styleMask: .borderless, backing: .buffered, defer: false)
    (night.isOpaque, night.hasShadow, night.isReleasedWhenClosed, night.animationBehavior) = (false, false, false, .none)
    // `dusk` in DESIGN.md: night over your own desktop.
    night.backgroundColor = NSColor(cgColor: Shade.dusk.cg())
    night.collectionBehavior = [.transient, .ignoresCycle, .fullScreenNone]
    (night.alphaValue, night.isExcludedFromWindowsMenu) = (0, true)
    night.setAccessibilityElement(false)
    return night
  }
}
/// The page keeps the keys, whatever is clicked.
private final class Dusk: NSWindow {
  override var canBecomeKey: Bool { false }
  override var canBecomeMain: Bool { false }
}
