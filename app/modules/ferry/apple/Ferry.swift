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
    let added: Int64 = try await self.context.present(context) { presenter, reply in
      let kinds = ["cbz", "zip"].compactMap { UTType(filenameExtension: $0) }
      let chooser = UIDocumentPickerViewController(forOpeningContentTypes: kinds, asCopy: true)
      let picker = Picker(into: Self.comics) { reply.send($0) }
      self.picker = picker
      chooser.allowsMultipleSelection = true
      chooser.delegate = picker
      presenter.present(chooser, animated: true)
      return { [weak chooser] in chooser?.dismiss(animated: false) }
    }
    picker = nil
    return added
  }
}

/// Moves what was chosen in with the rest. A name that's taken gets a number, so nothing is ever replaced.
private final class Picker: NSObject, UIDocumentPickerDelegate {
  let into: URL
  let done: (Int64) -> Void
  init(into: URL, done: @escaping (Int64) -> Void) {
    self.into = into
    self.done = done
  }
  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    done(Int64(urls.filter(keep).count))
  }
  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) { done(0) }
  private func keep(_ file: URL) -> Bool {
    let (name, kind) = (file.deletingPathExtension().lastPathComponent, file.pathExtension)
    let names = ["\(name).\(kind)"] + (2...99).map { "\(name) \($0).\(kind)" }
    return names.contains { (try? FileManager.default.moveItem(at: file, to: into.appending(path: $0))) != nil }
  }
}
