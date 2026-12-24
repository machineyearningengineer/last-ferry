import AppKit
import UniformTypeIdentifiers

/// Comics stay in a folder you can see. It's `Comics` in your home folder until you choose your own, which is read where it
/// is. Nothing you choose is ever moved.
///
/// The key and the index are this app's own. The `ferry` command keeps its own too, so on one Mac they're two devices.
@MainActor final class Device {
  nonisolated static let home = URL.applicationSupportDirectory.appending(path: "page.lastferry.app/ferry")
  nonisolated static let lost = #"{"error":"I can’t find the folder your comics are in. If it’s on another disk, plug it in and open Ferry again."}"#
  static let woke = NSApplication.didBecomeActiveNotification
  var called: String { Host.current().localizedName ?? "Mac" }
  private var open = false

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

  /// The first folder you choose is your shelf, if there's nothing on it yet. Anything after that is copied in beside the rest.
  func add(_ kinds: [UTType]) async -> Int64 {
    guard let comics = Self.comics else { return 0 }
    let bare = ((try? FileManager.default.contentsOfDirectory(at: comics, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)) ?? []).isEmpty
    let says = bare ? "Choose the folder your comics are in, or choose comics to copy into “\(comics.lastPathComponent)”." : "What you choose is copied into “\(comics.lastPathComponent)”."
    let chosen = await panel(kinds + [.folder], many: true, says: says)
    if bare, chosen.count == 1, let folder = chosen.first, folder.hasDirectoryPath { return Self.keep(folder) ? 1 : 0 }
    // A big folder takes a while on another disk.
    return await Task.detached { Int64(chosen.filter { bring($0, into: comics) }.count) }.value
  }
  func choose<T: Sendable>(_ kinds: [UTType], many: Bool, copy: Bool = true, _ use: ([URL]) -> T) async -> T {
    use(await panel(kinds, many: many, says: ""))
  }
  /// Changing your mind is the same as choosing nothing.
  private func panel(_ kinds: [UTType], many: Bool, says: String) async -> [URL] {
    guard !open else { return [] }
    open = true
    defer { open = false }
    let panel = NSOpenPanel()
    (panel.canChooseDirectories, panel.canChooseFiles) = (kinds.contains(.folder), kinds != [.folder])
    (panel.allowedContentTypes, panel.allowsMultipleSelection, panel.message) = (kinds, many, says)
    guard let window = NSApp.mainWindow ?? NSApp.windows.first(where: { $0.isVisible }) else { return [] }
    // A window can only show one sheet, and a settings screen may already be one.
    var front = window
    while let sheet = front.attachedSheet { front = sheet }
    return await panel.beginSheetModal(for: front) == .OK ? panel.urls : []
  }
}

/// A name that's taken gets a number, so nothing is ever replaced.
private nonisolated func bring(_ file: URL, into folder: URL) -> Bool {
  let (name, kind) = (file.deletingPathExtension().lastPathComponent, file.pathExtension.isEmpty ? "" : ".\(file.pathExtension)")
  try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
  // A folder can't be copied into itself.
  if folder.standardizedFileURL.path.hasPrefix(file.standardizedFileURL.path + "/") || folder.standardizedFileURL == file.standardizedFileURL { return false }
  let names = ["\(name)\(kind)"] + (2...99).map { "\(name) \($0)\(kind)" }
  guard let free = names.lazy.map({ folder.appending(path: $0) }).first(where: { !FileManager.default.fileExists(atPath: $0.path) }) else { return false }
  return (try? FileManager.default.copyItem(at: file, to: free)) != nil
}
