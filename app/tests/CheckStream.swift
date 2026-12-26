import Foundation

// Exercise the real cache and ImageIO. Only the engine response is simulated, entirely offline.
private struct Fixture: Sendable {
  let root: URL
  let image: Data
  var folder: URL { root.appending(path: "ferry-stream") }
  var other: URL { root.appending(path: "untouched.jpg") }

  enum Reply: CaseIterable {
    case success, failed, cancelled, message, malformed, wrongPage, outside, noExtension
    case missing, empty, symlink, directory, tooLarge, notAnImage
  }

  func request(_ cache: StreamPages, _ page: UInt32, _ reply: Reply = .success) async throws -> String {
    try await cache.fetch(at: "catalogue", book: "chapter", page: Double(page)) { told in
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
      var result: [String: Any] = ["file": file.path, "page": page]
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
        case .cancelled: withUnsafeCurrentTask { $0?.cancel() }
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

  // Check the exact files as well as the count. Even an empty temporary slot left over is a failure.
  func check(_ expected: [String]) throws {
    let files = FileManager.default
    let slots = try files.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
    precondition(slots.count == expected.count && slots.count <= 3)
    for slot in slots {
      let contents = try files.contentsOfDirectory(atPath: slot.path)
      precondition(contents == ["page.jpg"])
      precondition(expected.contains("app:/tmp/ferry-stream/\(slot.lastPathComponent)/page.jpg"))
      let data = try Data(contentsOf: slot.appending(path: "page.jpg"))
      precondition(data == image)
    }
    let original = try Data(contentsOf: other)
    precondition(original == image)
  }
}

@main struct CheckStream {
  static func main() async throws {
    let root = URL(filePath: CommandLine.arguments[1]).resolvingSymlinksInPath().appending(path: UUID().uuidString)
    let fixture = Fixture(root: root, image: try Data(contentsOf: URL(filePath: "../ferry/page.jpg")))
    let cache = StreamPages(root: root)
    for n: Double in [-1, 0, 0.5, .nan, .infinity, Double(UInt32.max) + 1] {
      do {
        _ = try await cache.fetch(at: "catalogue", book: "chapter", page: n) { _ in fatalError("Invalid page sent") }
        fatalError("Invalid page accepted")
      } catch URLError.badURL {}
    }
    let cancelled = Task {
      withUnsafeCurrentTask { $0?.cancel() }
      return try await cache.fetch(at: "catalogue", book: "chapter", page: 1) { _ in fatalError("Already cancelled") }
    }
    do {
      _ = try await cancelled.value
      fatalError("Cancellation ignored")
    } catch is CancellationError {}
    precondition(!FileManager.default.fileExists(atPath: root.path))
    try await cache.prepare()
    try fixture.image.write(to: fixture.other)
    var recent = [String]()
    for page: UInt32 in [1, 2, 3, 4, 4, .max] {
      let link = try await fixture.request(cache, page)
      precondition(!recent.contains(link))
      recent = Array((recent + [link]).suffix(3))
      try await cache.prepare()
      try fixture.check(recent)
    }
    print("Only three page files survive repeated requests and wake-ups.")
    for reply in Fixture.Reply.allCases where reply != .success {
      do {
        _ = try await Task { try await fixture.request(cache, 7, reply) }.value
        fatalError("Accepted \(reply)")
      } catch {
        if reply == .cancelled { precondition(error is CancellationError) }
        if reply == .failed { precondition((error as? URLError)?.code == .timedOut) }
      }
      try fixture.check(recent)
    }
    print("Bad requests, invalid replies, engine errors and cancellation leave the last three pages intact.")
    let next = try await fixture.request(cache, 8)
    try fixture.check(Array(recent.suffix(2)) + [next])
    try await StreamPages(root: root).prepare()
    try fixture.check([])
    print("A retry succeeds. A cold start removes only the stream cache.")
  }
}
