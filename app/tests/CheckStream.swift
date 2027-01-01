import Foundation
import os

// Exercise the real cache and ImageIO. Only the engine response is simulated, entirely offline.
private struct Fixture: Sendable {
  let root: URL
  let image: Data
  var folder: URL { root.appending(path: "ferry-stream") }
  var other: URL { root.appending(path: "untouched.jpg") }

  enum Reply: CaseIterable {
    case success, failed, message, malformed, wrongPage, outside, noExtension
    case missing, empty, symlink, directory, tooLarge, notAnImage
  }

  func request(_ cache: StreamPages, _ page: UInt32, _ reply: Reply = .success) async throws -> Data {
    try await cache.bytes("online/catalogue/chapter/\(page)") { told in
      let input = try JSONSerialization.jsonObject(with: Data(told.utf8)) as! [String: Any]
      precondition(Set(input.keys) == ["at", "book", "page", "to"])
      precondition(input["at"] as? String == "catalogue" && input["book"] as? String == "chapter")
      precondition(input["page"] as? UInt32 == page)
      let base = URL(filePath: input["to"] as! String)
      let slot = base.deletingLastPathComponent().resolvingSymlinksInPath()
      precondition(slot.deletingLastPathComponent().path == folder.path && base.lastPathComponent == "page")
      precondition(UUID(uuidString: slot.lastPathComponent) != nil)
      let file = slot.appending(path: "page.jpg")
      let files = FileManager.default
      var result: [String: Any] = ["file": file.path, "page": page, "pages": Int(UInt32.max)]
      switch reply {
      case .missing: break
      case .empty: try Data().write(to: file)
      case .symlink: try files.createSymbolicLink(at: file, withDestinationURL: other)
      case .directory: try files.createDirectory(at: file, withIntermediateDirectories: false)
      case .notAnImage: try Data("<html>Sign in</html>".utf8).write(to: file)
      default:
        try image.write(to: file)
        switch reply {
        case .failed: throw URLError(.timedOut)
        case .message: result["error"] = "Unavailable"
        case .malformed: return "{"
        case .wrongPage: result["page"] = page + 1
        case .outside: result["file"] = other.path
        case .noExtension:
          try files.moveItem(at: file, to: base)
          result["file"] = base.path
        case .tooLarge:
          let handle = try FileHandle(forWritingTo: file)
          defer { try? handle.close() }
          try handle.truncate(atOffset: 16 * 1024 * 1024 + 1)
        default: break
        }
      }
      return String(decoding: try JSONSerialization.data(withJSONObject: result), as: UTF8.self)
    }
  }

  // Even an empty temporary slot left over is a failure.
  func check() throws {
    let left = try FileManager.default.contentsOfDirectory(atPath: folder.path)
    precondition(left.isEmpty, "Left behind: \(left)")
    let original = try Data(contentsOf: other)
    precondition(original == image)
  }
}

private final class Ahead: Sendable {
  private let all = OSAllocatedUnfairLock(initialState: [Int]())
  func note(_ page: Int) { all.withLock { $0.append(page) } }
  var pages: [Int] { all.withLock { $0.sorted() } }
}

private actor Count {
  private(set) var asked = 0
  func one() { asked += 1 }
}

@main struct CheckStream {
  static func main() async throws {
    let root = URL(filePath: CommandLine.arguments[1]).resolvingSymlinksInPath().appending(path: UUID().uuidString)
    let fixture = Fixture(root: root, image: try Data(contentsOf: URL(filePath: "../ferry/page.jpg")))
    let cache = StreamPages(root: root)
    for page in ["-1", "0", "0.5", "nan", "4294967296", "x"] {
      do {
        _ = try await cache.bytes("online/catalogue/chapter/\(page)") { _ in fatalError("Invalid page sent") }
        fatalError("Invalid page accepted")
      } catch URLError.badURL {}
    }
    let cancelled = Task {
      withUnsafeCurrentTask { $0?.cancel() }
      return try await cache.bytes("online/catalogue/chapter/1") { _ in fatalError("Already cancelled") }
    }
    do {
      _ = try await cancelled.value
      fatalError("Cancellation ignored")
    } catch is CancellationError {}
    precondition(!FileManager.default.fileExists(atPath: root.path))
    try await cache.prepare()
    try fixture.image.write(to: fixture.other)

    for reply in Fixture.Reply.allCases where reply != .success {
      do {
        _ = try await fixture.request(cache, 7, reply)
        fatalError("Accepted \(reply)")
      } catch { if reply == .failed { precondition((error as? URLError)?.code == .timedOut) } }
      try fixture.check()
    }
    print("Engine errors and invalid replies leave nothing behind, and a retry is asked again.")

    for page: UInt32 in [7, .max] {
      let data = try await fixture.request(cache, page)
      precondition(data == fixture.image)
    }
    // It answers from memory, so turning back never asks the server.
    let again = try await cache.bytes("online/catalogue/chapter/7") { _ in fatalError("Asked twice") }
    precondition(again == fixture.image)
    try fixture.check()
    for page: UInt32 in 1000..<1200 { _ = try await fixture.request(cache, page) }
    let old = Task { try await cache.bytes("online/catalogue/chapter/7") { _ in throw URLError(.notConnectedToInternet) } }
    do {
      _ = try await old.value
      fatalError("Memory never lets go")
    } catch URLError.notConnectedToInternet {}
    print("Recent pages stay in memory, old ones go, and no page file is kept.")

    // The bug this replaces: one slow download held up every other page, and opening the shelf.
    let gate = DispatchSemaphore(value: 0), count = Count()
    let slow = (0..<2).map { _ in
      Task { try await cache.bytes("online/catalogue/chapter/200") { _ in
        Task { await count.one() }
        gate.wait()
        throw URLError(.timedOut)
      } }
    }
    try await Task.sleep(for: .milliseconds(50))
    let started = ContinuousClock.now
    _ = try await fixture.request(cache, 201)
    try await cache.prepare()
    precondition(ContinuousClock.now - started < .seconds(1), "A slow page held up another one")
    gate.signal()
    for task in slow { if case .success = await task.result { fatalError("Expected a timeout") } }
    let asked = await count.asked
    precondition(asked == 1, "The same page was asked for \(asked) times")
    print("A slow page holds up nothing, and is only asked for once.")

    // Two pages either way in a strip, and none past an end.
    let ahead = Ahead()
    StreamPages.server = { told in
      let input = try JSONSerialization.jsonObject(with: Data(told.utf8)) as! [String: Any]
      ahead.note(input["page"] as! Int)
      let file = input["to"] as! String + ".jpg"
      try fixture.image.write(to: URL(filePath: file))
      // The engine names the same folder by where it really is.
      let real = file.hasPrefix("/var/") ? "/private" + file : file
      return String(decoding: try JSONSerialization.data(withJSONObject: ["file": real, "page": input["page"]!, "pages": 8]), as: UTF8.self)
    }
    let shapes = Ahead()
    for (page, all) in [(5, [3, 4, 5, 6, 7]), (7, [3, 4, 5, 6, 7, 8]), (2, [1, 2, 3, 4, 5, 6, 7, 8]), (8, [1, 2, 3, 4, 5, 6, 7, 8])] {
      _ = try await cache.bytes("online/catalogue/strip/\(page)")
      await cache.around("online/catalogue/strip/\(page)") { key, wide, tall in
        precondition(wide > 0 && tall > 0)
        shapes.note(Int(key.split(separator: "/")[3])!)
      }
      for _ in 0..<200 where ahead.pages.count < all.count { try await Task.sleep(for: .milliseconds(5)) }
      try await Task.sleep(for: .milliseconds(20))
      precondition(ahead.pages == all, "Asked for \(ahead.pages)")
    }
    try fixture.check()
    precondition(shapes.pages == [1, 3, 4, 6, 7, 8], "Said the shapes of \(shapes.pages)")
    print("A strip asks two pages either way, each once, stops at the ends and says their shapes.")

    try Data().write(to: fixture.folder.appending(path: "left-by-a-crash"))
    try await StreamPages(root: root).prepare()
    try fixture.check()
    print("A cold start removes only the stream cache.")
  }
}
