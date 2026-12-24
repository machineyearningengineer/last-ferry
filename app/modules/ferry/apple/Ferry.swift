import ExactAppModules
import FerryDoor
import Foundation
import UIKit
import UniformTypeIdentifiers
import os

import struct ExactModules.CallContext

/// Comics live in the app's own Documents folder. The key and the index are kept where nobody tidies them away.
final class FerryModule: ExactModule {
  override class var views: [String: ExactNativeFactory] {
    [Book.tag: Book.factory { _, events in Book(events: events) }, Sea.tag: Sea.factory { _, events in Sea(events: events) }]
  }
  private nonisolated static let comics = URL.documentsDirectory
  private nonisolated static let home = URL.applicationSupportDirectory.appending(path: "ferry")
  private var picker: Picker?

  func open(context: CallContext, args: LocalFerry_OpenArgs) async throws -> String {
    let called = await UIDevice.current.name
    return try await Self.say {
      ferry_open(Self.comics.path(percentEncoded: false), Self.home.path(percentEncoded: false), called)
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
        for await _ in NotificationCenter.default.notifications(named: UIApplication.willEnterForegroundNotification) {
          times += 1
          out.yield(times)
        }
      }
      out.onTermination = { _ in task.cancel() }
    }
  }

  func add(context: CallContext, args: LocalFerry_AddArgs) async throws -> Int64 {
    await choose(["cbz", "zip"].compactMap { UTType(filenameExtension: $0) }, many: true) { files in
      Int64(files.filter { keep($0, in: Self.comics) }.count)
    }
  }
  /// The engine decides whether it's a theme. This only makes sure it's small enough to be one.
  func pick(context: CallContext, args: LocalFerry_PickArgs) async throws -> String {
    await choose([.json, .plainText], many: false) { files in
      guard let file = files.first, let bytes = try? FileHandle(forReadingFrom: file).read(upToCount: 9000) else { return "" }
      // Anything that isn't written like one is still sent, so the engine can say why not.
      let words = String(decoding: bytes, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
      return words.hasPrefix("{") ? words : "{\(words)"
    }
  }
  /// A folder that iCloud or anything else carries between your devices. iOS lets an app keep one you chose, so this needs
  /// no account with anybody.
  func folder(context: CallContext, args: LocalFerry_FolderArgs) async throws -> String {
    await choose([.folder], many: false, copy: false) { folders in
      guard let folder = folders.first else { return "" }
      guard folder.startAccessingSecurityScopedResource() else { return "/" }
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
  private nonisolated static let kept = home.appending(path: "folder")
  private nonisolated static let using = OSAllocatedUnfairLock<URL?>(initialState: nil)
  private nonisolated static func carry() -> String {
    var old = false
    guard let raw = try? Data(contentsOf: kept), let folder = try? URL(resolvingBookmarkData: raw, bookmarkDataIsStale: &old) else { return "" }
    // Once for as long as the app runs, because every start needs a stop.
    let mine = using.withLock { now in
      if now == folder { return true }
      now?.stopAccessingSecurityScopedResource()
      now = folder.startAccessingSecurityScopedResource() ? folder : nil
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
  /// The device's own file chooser. Changing your mind is the same as choosing nothing.
  ///
  /// It opens above whatever's in front. Exact's own `present` only opens above the main screen, so it's refused from a
  /// sheet, and that's where the theme button is.
  ///
  /// The device can refuse without saying so, and it can also take seconds to open the first one. They look the same, so
  /// nothing here gives up by itself. One that never opened ends when somebody asks again.
  private func choose<T: Sendable>(_ kinds: [UTType], many: Bool, copy: Bool = true, _ use: @escaping ([URL]) -> T) async -> T {
    if let last = picker {
      guard last.lost else { return use([]) }
      last.say([])
      picker = nil
    }
    guard let front = await inFront(), picker == nil else { return use([]) }
    let chooser = UIDocumentPickerViewController(forOpeningContentTypes: kinds, asCopy: copy)
    chooser.allowsMultipleSelection = many
    var mine: Picker?
    let chosen = await withCheckedContinuation { answer in
      let picker = Picker(chooser) { answer.resume(returning: $0) }
      (mine, self.picker) = (picker, picker)
      chooser.delegate = picker
      front.present(chooser, animated: true)
    }
    if picker === mine { picker = nil }
    return use(chosen)
  }
  /// The screen, or the sheet on top of it. A menu that was just pressed is still closing and takes whatever's opened
  /// above it along, so this waits for it to go.
  private func inFront() async -> UIViewController? {
    for _ in 0..<40 {
      let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
      guard var front = scene?.keyWindow?.rootViewController else { return nil }
      while let sheet = front.presentedViewController, sheet.presentationController is UISheetPresentationController, !sheet.isBeingDismissed { front = sheet }
      if front.presentedViewController == nil { return front }
      try? await Task.sleep(for: .milliseconds(50))
    }
    return nil
  }
}

private final class Picker: NSObject, UIDocumentPickerDelegate {
  private var done: (([URL]) -> Void)?
  private weak var chooser: UIViewController?
  private let asked = ContinuousClock.now
  init(_ chooser: UIViewController, done: @escaping ([URL]) -> Void) { (self.chooser, self.done) = (chooser, done) }
  /// It isn't on the screen, and has had long enough to get there.
  var lost: Bool { chooser?.presentingViewController == nil && asked.duration(to: .now) > .seconds(8) }
  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { say(urls) }
  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) { say([]) }
  /// Once, whatever the device calls and however often.
  func say(_ urls: [URL]) {
    done?(urls)
    done = nil
  }
}
/// Moves what was chosen in with the rest. A name that's taken gets a number, so nothing is ever replaced.
private func keep(_ file: URL, in folder: URL) -> Bool {
  let (name, kind) = (file.deletingPathExtension().lastPathComponent, file.pathExtension)
  let names = ["\(name).\(kind)"] + (2...99).map { "\(name) \($0).\(kind)" }
  return names.contains { (try? FileManager.default.moveItem(at: file, to: folder.appending(path: $0))) != nil }
}
