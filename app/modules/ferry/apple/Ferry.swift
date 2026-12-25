import ExactAppModules
import FerryDoor
import Foundation
import UniformTypeIdentifiers
import os

import struct ExactModules.CallContext

/// What the screens can ask the device for. `Device` is the part that's different on a phone and a Mac.
final class FerryModule: ExactModule {
  override class var views: [String: ExactNativeFactory] {
    [
      Book.tag: Book.factory { _, events in Book(events: events) }, Sea.tag: Sea.factory { _, events in Sea(events: events) },
      CoverPlace.tag: CoverPlace.factory { _, events in CoverPlace(events: events) },
      StripPlace.tag: StripPlace.factory { _, events in StripPlace(events: events) },
    ]
  }
  private let device = Device()

  func open(context: CallContext, args: LocalFerry_OpenArgs) async throws -> String {
    let called = device.called
    device.clear()
    guard let comics = Device.comics else { return Device.lost }
    return try await Self.say {
      ferry_open(comics.path(percentEncoded: false), Device.home.path(percentEncoded: false), called)
    }
  }
  func ask(context: CallContext, args: LocalFerry_AskArgs) async throws -> String {
    try await Self.say { ferry_ask(args.name, args.told) }
  }
  /// The engine reads files while you wait, so it never does that on the thread that draws.
  private static func say(_ ask: @escaping @Sendable () -> UnsafeMutablePointer<CChar>?) async throws -> String {
    await Task.detached(priority: .userInitiated) {
      guard let answer = ask() else { return "null" }
      defer { ferry_free(answer) }
      return String(cString: answer)
    }.value
  }

  func woke(context: CallContext) -> AsyncStream<Int64> {
    AsyncStream { out in
      let task = Task { @MainActor in
        var times: Int64 = 0
        for await _ in NotificationCenter.default.notifications(named: Device.woke) {
          times += 1
          out.yield(times)
        }
      }
      out.onTermination = { _ in task.cancel() }
    }
  }

  func bare(context: CallContext, args: LocalFerry_BareArgs) async throws -> Bool {
    device.bare(args.yes)
    return args.yes
  }
  func hung(context: CallContext, args: LocalFerry_HungArgs) async throws -> Bool { await device.hung() }
  func take(context: CallContext, args: LocalFerry_TakeArgs) async throws -> Bool { await Taken.take(args.cover) }
  func put(context: CallContext, args: LocalFerry_PutArgs) async throws -> Bool { await Taken.put(args.cover) }
  func add(context: CallContext, args: LocalFerry_AddArgs) async throws -> Int64 {
    await device.add(["cbz", "zip"].compactMap { UTType(filenameExtension: $0) })
  }
  /// The engine decides whether it's a theme. This only makes sure it's small enough to be one.
  func pick(context: CallContext, args: LocalFerry_PickArgs) async throws -> String {
    await device.choose([.json, .plainText], many: false) { files in
      guard let file = files.first, let bytes = try? FileHandle(forReadingFrom: file).read(upToCount: 9000) else { return "" }
      // Anything that isn't written like one is still sent, so the engine can say why not.
      let words = String(decoding: bytes, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
      return words.hasPrefix("{") ? words : "{\(words)"
    }
  }
  /// A folder that iCloud or anything else carries between your devices. A phone lets an app keep one you chose, so this needs
  /// no account with anybody.
  func folder(context: CallContext, args: LocalFerry_FolderArgs) async throws -> String {
    await device.choose([.folder], many: false, copy: false) { folders in
      guard let folder = folders.first else { return "" }
      guard Device.reach(folder) else { return "/" }
      defer { folder.stopAccessingSecurityScopedResource() }
      guard let kept = try? folder.bookmarkData(), (try? kept.write(to: Self.kept, options: .atomic)) != nil else { return "/" }
      return folder.lastPathComponent
    }
  }
  /// Where that folder is now, with what's in it brought here first. Nothing, if there isn't one.
  func carried(context: CallContext, args: LocalFerry_CarriedArgs) async throws -> String {
    await Task.detached(priority: .utility) { Self.carry() }.value
  }
  /// Stops using the folder. What's in it stays, because your other devices may use it.
  func uncarry(context: CallContext, args: LocalFerry_UncarryArgs) async throws -> Bool {
    (try? FileManager.default.removeItem(at: Self.kept)) != nil
  }
  private nonisolated static let kept = Device.home.appending(path: "folder")
  private nonisolated static let using = OSAllocatedUnfairLock<URL?>(initialState: nil)
  private nonisolated static func carry() -> String {
    var old = false
    guard let raw = try? Data(contentsOf: kept), let folder = try? URL(resolvingBookmarkData: raw, bookmarkDataIsStale: &old) else { return "" }
    // Once for as long as the app runs, because every start needs a stop.
    let mine = using.withLock { now in
      if now == folder { return true }
      now?.stopAccessingSecurityScopedResource()
      now = Device.reach(folder) ? folder : nil
      return now != nil
    }
    guard mine else { return "" }
    if old, let fresh = try? folder.bookmarkData() { try? fresh.write(to: kept, options: .atomic) }
    for place in ["by", "f"] {
      let inside = try? FileManager.default.contentsOfDirectory(at: folder.appending(path: place), includingPropertiesForKeys: nil)
      for file in inside ?? [] { NSFileCoordinator().coordinate(readingItemAt: file, error: nil) { _ in } }
    }
    return folder.path(percentEncoded: false)
  }
}
