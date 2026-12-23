import ExactAppModules
import FerryDoor
import Foundation
import UIKit
import UniformTypeIdentifiers

import struct ExactModules.CallContext

/// Comics live in the app's own Documents folder. The key and the index are kept where nobody tidies them away.
final class FerryModule: ExactModule {
  override class var views: [String: ExactNativeFactory] { [Book.tag: Book.factory { _, events in Book(events: events) }] }
  private nonisolated static let comics = URL.documentsDirectory
  private nonisolated static let home = URL.applicationSupportDirectory.appending(path: "ferry")
  private var picker: Picker?

  func open(context: CallContext, args: LocalFerry_OpenArgs) async throws -> String {
    try await Self.say { ferry_open(Self.comics.path(percentEncoded: false), Self.home.path(percentEncoded: false)) }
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
    try await choose(context, ["cbz", "zip"].compactMap { UTType(filenameExtension: $0) }, many: true) { files in
      Int64(files.filter { keep($0, in: Self.comics) }.count)
    }
  }
  /// The engine decides whether it's a theme. This only makes sure it's small enough to be one.
  func pick(context: CallContext, args: LocalFerry_PickArgs) async throws -> String {
    try await choose(context, [.json, .plainText], many: false) { files in
      guard let file = files.first, let bytes = try? FileHandle(forReadingFrom: file).read(upToCount: 9000) else { return "" }
      // Anything that isn't written like one is still sent, so the engine can say why not.
      let words = String(decoding: bytes, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
      return words.hasPrefix("{") ? words : "{\(words)"
    }
  }
  /// The device's own file chooser. Changing your mind is the same as choosing nothing.
  private func choose<T: Sendable>(_ context: CallContext, _ kinds: [UTType], many: Bool, _ use: @escaping ([URL]) -> T) async throws -> T {
    let chosen: T = try await self.context.present(context) { presenter, reply in
      let chooser = UIDocumentPickerViewController(forOpeningContentTypes: kinds, asCopy: true)
      let picker = Picker { reply.send(use($0)) }
      self.picker = picker
      chooser.allowsMultipleSelection = many
      chooser.delegate = picker
      presenter.present(chooser, animated: true)
      return { [weak chooser] in chooser?.dismiss(animated: false) }
    }
    picker = nil
    return chosen
  }
}

private final class Picker: NSObject, UIDocumentPickerDelegate {
  let done: ([URL]) -> Void
  init(done: @escaping ([URL]) -> Void) { self.done = done }
  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { done(urls) }
  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) { done([]) }
}
/// Moves what was chosen in with the rest. A name that's taken gets a number, so nothing is ever replaced.
private func keep(_ file: URL, in folder: URL) -> Bool {
  let (name, kind) = (file.deletingPathExtension().lastPathComponent, file.pathExtension)
  let names = ["\(name).\(kind)"] + (2...99).map { "\(name) \($0).\(kind)" }
  return names.contains { (try? FileManager.default.moveItem(at: file, to: folder.appending(path: $0))) != nil }
}
