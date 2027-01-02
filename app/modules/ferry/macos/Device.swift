import AppKit
import FerryDoor
import os
import UniformTypeIdentifiers

/// Comics stay in a folder you can see. It's `Comics` in your home folder until you choose your own, which is read where it
/// is. Nothing you choose is ever moved.
///
/// Keep existing bookmarks here. The engine resolves this path to the shared Mac data folder when safe.
@MainActor final class Device {
  /// Made before there's a window, and before anything of yours is opened.
  init() { Renewal.begin() }
  let imports = AsyncStream<String>.makeStream(bufferingPolicy: .bufferingNewest(1))
  var progress: @Sendable (String) -> Void { { [out = imports.continuation] text in out.yield(text) } }
  nonisolated static let home = URL.applicationSupportDirectory.appending(path: "page.lastferry.app/ferry")
  nonisolated static let lost = #"{"error":"I can’t find the folder your comics are in. If it’s on another disk, plug it in and open Ferry again."}"#
  static let woke = NSApplication.didBecomeActiveNotification
  /// Somebody can see a page of ours and is using Ferry, and whether the screen only went dark.
  static var dark: Bool { CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
  static var shown: Bool { NSApp.isActive && !dark && NSApp.windows.contains { $0.isVisible && !($0 is NSPanel) && $0.level == .normal && $0.occlusionState.contains(.visible) } }
  /// When either may have changed.
  static var changes: [(NotificationCenter, Notification.Name)] {
    let (here, work) = (NotificationCenter.default, NSWorkspace.shared.notificationCenter)
    return [(here, NSApplication.didBecomeActiveNotification), (here, NSApplication.didResignActiveNotification), (here, NSWindow.didChangeOcclusionStateNotification),
      (work, NSWorkspace.screensDidSleepNotification), (work, NSWorkspace.screensDidWakeNotification), (work, NSWorkspace.willSleepNotification)]
  }
  static let leaving = NSApplication.willTerminateNotification
  var called: String { Host.current().localizedName ?? "Mac" }
  private var open = false
  /// The window's name isn't written across the top. It's still in the Window menu.
  func clear() {
    for window in NSApp.windows where window.styleMask.contains(.titled) && window.sheetParent == nil {
      (window.titleVisibility, window.titlebarSeparatorStyle) = (.hidden, .none)
      settle(window)
      if tops[ObjectIdentifier(window)] == nil { tops[ObjectIdentifier(window)] = TopBar.hide(in: window) { [weak self] in self?.settle($0) } }
      ComicDrop.install(in: window) { [weak self] files, pile in self?.drop(files, pile: pile) ?? false }
    }
    Feel.shared.start()
    Steer.shared.start()
    guard bars.isEmpty else { return }
    // Pressing outside a sheet closes it, the same as its own Close. It only closes: whatever was pressed isn't pressed too.
    outside = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { event in
      guard let window = event.window, let sheet = window.attachedSheet, sheet.attachedSheet == nil,
            Self.closes(sheet), !sheet.frame.contains(window.convertPoint(toScreen: event.locationInWindow)) else { return event }
      sheet.cancelOperation(nil)
      return nil
    }
    // AppKit puts the buttons back where it likes them whenever it lays the window out.
    bars = [NSWindow.didResizeNotification, NSWindow.didExitFullScreenNotification, NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification, NSWindow.didEndSheetNotification].map {
      NotificationCenter.default.addObserver(forName: $0, object: nil, queue: .main) { [weak self] _ in
        MainActor.assumeIsolated { NSApp.windows.forEach { self?.settle($0) } }
      }
    }
    // A Mac won't quit, or turn off, while a sheet is open. Nothing on ours is worth waiting for.
    sheets = NotificationCenter.default.addObserver(forName: NSWindow.willBeginSheetNotification, object: nil, queue: .main) { _ in
      Task { @MainActor in NSApp.windows.forEach { $0.attachedSheet?.preventsApplicationTerminationWhenModal = false } }
    }
  }
  private var tops: [ObjectIdentifier: NSKeyValueObservation] = [:]
  private var bars: [any NSObjectProtocol] = [], sheets: (any NSObjectProtocol)?, outside: Any?
  /// Only a sheet of ours. One that asks a question, or picks a file, waits for an answer.
  private static func closes(_ sheet: NSWindow) -> Bool {
    !(sheet is NSPanel) && String(describing: type(of: sheet)) == "MacRouteSheet"
  }

  /// The bar across the top is drawn on the page, 52 high, and the window's three buttons sit in the middle of it. The strip
  /// they're in is made as tall as the bar, or the part of them past its foot couldn't be pressed.
  private func settle(_ window: NSWindow) {
    guard window.styleMask.contains(.titled), window.sheetParent == nil, window.titleVisibility == .hidden, window.toolbar?.isVisible != true,
          !window.styleMask.contains(.fullScreen),
          let first = window.standardWindowButton(.closeButton), let strip = first.superview, let holder = strip.superview, let all = holder.superview else { return }
    let tall: CGFloat = 52
    holder.frame = NSRect(x: 0, y: all.bounds.height - tall, width: all.bounds.width, height: tall)
    strip.frame = holder.bounds
    for (n, kind) in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].enumerated() {
      guard let one = window.standardWindowButton(kind) else { continue }
      one.setFrameOrigin(NSPoint(x: 20 + CGFloat(n) * 20, y: (tall - one.frame.height) / 2))
    }
  }

  /// `every-stop` only asks whether this Mac is set to stop at every button with Tab.
  func steer(_ way: String) -> Bool { way == "every-stop" ? NSApp.isFullKeyboardAccessEnabled : Steer.shared.go(way) }
  func letters() -> String { NSEvent.letters }
  /// Where the pointer is, or what the keyboard is on if a key asked.
  func pointed() -> String {
    guard let window = front, let page = window.contentView else { return "" }
    let at = Steer.shared.place ?? window.mouseLocationOutsideOfEventStream
    return page.bounds.contains(at) ? "\(at.x) \(page.bounds.height - at.y)" : ""
  }

  /// While you read, the window's own buttons fade with everything else. Moving to the top of the window brings them back.
  func bare(_ yes: Bool) {
    reading = yes
    shade()
    guard yes, near == nil else { return }
    front?.acceptsMouseMovedEvents = true
    for name in [NSWindow.didEnterFullScreenNotification, NSWindow.didExitFullScreenNotification] {
      NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.shade() } }
    }
    near = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved, .leftMouseDown]) { [weak self] event in
      self?.shade()
      return event
    }
  }
  /// Just the page: the window takes its shape while you read, and gives the shelf its own back after.
  @discardableResult func hug(_ shape: Double) async -> Bool { await Hug.shared.hold(shape, in: front) }
  func unveil(reading: Bool) async {
    await Curtain.shared.open(reading: reading)
    Renewal.ready()
  }
  func renewed() -> AsyncStream<Bool> { Renewal.shared.stream() }
  func renew() async throws -> Bool { try await Renewal.shared.restart() }
  func fill() { Hug.shared.fill(front) }
  private var reading = false, near: Any?
  private var front: NSWindow? { NSApp.windows.first { $0.styleMask.contains(.titled) && $0.sheetParent == nil && $0.titleVisibility == .hidden } }
  private func atTop(_ window: NSWindow) -> Bool {
    window.frame.contains(NSEvent.mouseLocation) && window.frame.maxY - NSEvent.mouseLocation.y < 64
  }
  func lingers(reading: Bool) -> Bool {
    NSWorkspace.shared.isVoiceOverEnabled || NSWorkspace.shared.isSwitchControlEnabled
      || !reading && (Steer.shared.ringed || (NSApp.isActive && front.map(atTop) == true))
  }
  private func shade() {
    // The buttons and the bar are all inside one view. Full screen has its own way of hiding it, and VoiceOver needs it.
    guard let window = front, let bar = window.standardWindowButton(.closeButton)?.superview?.superview else { return }
    let to: CGFloat = reading && !atTop(window) && !window.styleMask.contains(.fullScreen) && !NSWorkspace.shared.isVoiceOverEnabled ? 0 : 1
    guard bar.animator().alphaValue != to else { return }
    NSAnimationContext.runAnimationGroup { how in
      let move = to == 0 ? Move.cast : .dock
      (how.duration, how.timingFunction) = (move.time, move.curve)
      bar.animator().alphaValue = to
    }
  }
  private nonisolated static let kept = home.appending(path: "comics")
  /// Nothing, if you chose a folder and it's gone.
  nonisolated static var comics: URL? {
    guard let raw = try? Data(contentsOf: kept) else { return URL.homeDirectory.appending(path: "Comics") }
    var old = false
    guard let folder = try? URL(resolvingBookmarkData: raw, bookmarkDataIsStale: &old) else { return nil }
    if old { _ = keep(folder) }
    return folder
  }
  private nonisolated static func keep(_ folder: URL) -> Bool {
    try? FileManager.default.createDirectory(at: home, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    return (try? folder.bookmarkData().write(to: kept, options: .atomic)) != nil
  }
  /// Only a phone has to ask for a folder again.
  nonisolated static func reach(_ folder: URL) -> Bool { true }

  private var copying = false
  private func drop(_ files: [URL], pile: String?) -> Bool {
    guard !open, !copying, let folder = Self.comics else { return false }
    copying = true
    Task {
      defer {
        copying = false
        NotificationCenter.default.post(name: .ferryImported, object: nil)
      }
      let destinations = OSAllocatedUnfairLock(initialState: [String]())
      let record: @Sendable (String) -> Void = { name in destinations.withLock { $0.append(name) } }
      var problem: Error?
      do {
        _ = try await addComics(files, into: folder, copies: false, progress: progress, saved: record) { file, root in
          guard let name = copiedName(file, into: root) else { return false }
          record(name)
          return true
        }
      } catch { problem = error }
      let names = destinations.withLock { $0 }
      if let pile, !names.isEmpty {
        let filed = await Task.detached {
          let body: [Any] = [folder.path(percentEncoded: false), pile, names]
          guard let data = try? JSONSerialization.data(withJSONObject: body),
                let answer = ferry_ask("finder-drop", String(decoding: data, as: UTF8.self)) else { return false }
          defer { ferry_free(answer) }
          return String(cString: answer) == "true"
        }.value
        if !filed {
          let why = problem?.localizedDescription ?? ""
          problem = NSError(domain: "Ferry", code: 1, userInfo: [NSLocalizedDescriptionKey:
            "The files copied to your shelf couldn’t be added to that pile. Check the shelf and drag their covers onto a pile. " + why])
        }
      }
      if let problem, let front {
        NSAlert(error: problem).beginSheetModal(for: front, completionHandler: nil)
      }
    }
    return true
  }

  /// The first folder you choose is your shelf, if there's nothing on it yet. Anything after that is copied in beside the rest.
  func add(_ kinds: [UTType]) async throws -> Int64 {
    guard !copying, let comics = Self.comics else { return 0 }
    copying = true
    defer { copying = false }
    let bare = ((try? FileManager.default.contentsOfDirectory(at: comics, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)) ?? []).isEmpty
    let says = bare ? "Choose the folder your comics are in, or choose comics to copy into “\(comics.lastPathComponent)”." : "What you choose is copied into “\(comics.lastPathComponent)”."
    let chosen = await panel(kinds + [.folder], many: true, says: says) ?? []
    if bare, chosen.count == 1, let folder = chosen.first, folder.hasDirectoryPath { return Self.keep(folder) ? 1 : 0 }
    // A big folder takes a while on another disk.
    return try await addComics(chosen, into: comics, copies: false, progress: progress, other: bring)
  }
  func choose<T: Sendable>(_ kinds: [UTType], many: Bool, copy: Bool = true, _ use: ([URL]) -> T) async throws -> T {
    guard let chosen = await panel(kinds, many: many, says: "") else { throw Unasked() }
    return use(chosen)
  }
  /// Puts a copy where somebody chooses, and says whether they did. The panel asks before it replaces anything. A full disk
  /// mustn't look like changing your mind.
  func save(_ file: URL) async throws -> Bool {
    guard let to = try await saveDestination(file.lastPathComponent) else { return false }
    try Data(contentsOf: file).write(to: to, options: .atomic)
    return true
  }
  func saveDestination(_ name: String) async throws -> URL? {
    guard !open, let front else { throw Unasked() }
    open = true
    defer { open = false }
    let panel = NSSavePanel()
    panel.nameFieldStringValue = name
    guard await panel.beginSheetModal(for: Self.top(front)) == .OK else { return nil }
    guard let destination = panel.url else { throw Unasked() }
    return destination
  }
  /// A menu where the pointer is, like any other picture on a Mac has.
  func give(_ file: URL) async throws -> Bool {
    let menu = NSMenu(), picker = NSSharingServicePicker(items: [file])
    let copy = menu.addItem(withTitle: "Copy", action: #selector(Picked.pick), keyEquivalent: "")
    let save = menu.addItem(withTitle: "Save…", action: #selector(Picked.pick), keyEquivalent: "")
    menu.addItem(picker.standardShareMenuItem)
    let picked = Picked()
    (copy.target, save.target, sharing) = (picked, picked, picker)
    menu.popUp(positioning: nil, at: NSEvent.mouseLocation, in: nil)
    if picked.item === save { return try await self.save(file) }
    guard picked.item === copy, let image = NSImage(contentsOf: file) else { return false }
    NSPasteboard.general.clearContents()
    return NSPasteboard.general.writeObjects([image])
  }
  /// Kept while somebody chooses where it goes.
  private var sharing: NSSharingServicePicker?
  /// A window can only show one sheet, and a settings screen may already be one.
  private static func top(_ window: NSWindow) -> NSWindow {
    var front = window
    while let sheet = front.attachedSheet { front = sheet }
    return front
  }
  /// Changing your mind is the same as choosing nothing. Not being able to ask is nothing at all.
  private func panel(_ kinds: [UTType], many: Bool, says: String) async -> [URL]? {
    guard !open else { return nil }
    open = true
    defer { open = false }
    let panel = NSOpenPanel()
    (panel.canChooseDirectories, panel.canChooseFiles) = (kinds.contains(.folder), kinds != [.folder])
    (panel.allowedContentTypes, panel.allowsMultipleSelection, panel.message) = (kinds, many, says)
    guard let window = NSApp.mainWindow ?? NSApp.windows.first(where: { $0.isVisible }) else { return nil }
    return await panel.beginSheetModal(for: Self.top(window)) == .OK ? panel.urls : []
  }
}

/// Remembers which line of a menu was chosen.
private final class Picked: NSObject {
  var item: NSMenuItem?
  @objc func pick(_ item: NSMenuItem) { self.item = item }
}

/// A name that's taken gets a number, so nothing is ever replaced.
private nonisolated func bring(_ file: URL, into folder: URL) -> Bool {
  copiedName(file, into: folder) != nil
}
private nonisolated func copiedName(_ file: URL, into folder: URL) -> String? {
  let (name, kind) = (file.deletingPathExtension().lastPathComponent, file.pathExtension.isEmpty ? "" : ".\(file.pathExtension)")
  try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
  // A folder can't be copied into itself.
  if folder.standardizedFileURL.path.hasPrefix(file.standardizedFileURL.path + "/") || folder.standardizedFileURL == file.standardizedFileURL { return nil }
  let names = ["\(name)\(kind)"] + (2...99).map { "\(name) \($0)\(kind)" }
  guard let free = names.lazy.map({ folder.appending(path: $0) }).first(where: { !FileManager.default.fileExists(atPath: $0.path) }) else { return nil }
  guard (try? FileManager.default.copyItem(at: file, to: free)) != nil else { return nil }
  return free.lastPathComponent
}
