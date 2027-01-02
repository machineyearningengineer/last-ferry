import Foundation
#if !STREAM_TEST
  import FerryDoor
#endif
import ImageIO
import os

/// Work that waits for a disk or a server. Swift's own threads are few and shared by everything, so nothing may wait on one.
enum Waiting {
  private static let queue = DispatchQueue(label: "page.lastferry.waiting", qos: .userInitiated, attributes: .concurrent)
  static func run<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async throws -> T {
    try await withCheckedThrowingContinuation { done in queue.async { done.resume(with: Result(catching: work)) } }
  }
  static func run<T: Sendable>(_ work: @escaping @Sendable () -> T) async -> T {
    await withCheckedContinuation { done in queue.async { done.resume(returning: work()) } }
  }
  /// The answer, or nothing once it's late. Late work carries on by itself and nobody hears from it. A task group wouldn't do,
  /// because it waits for everything it started.
  static func within<T: Sendable>(_ limit: Duration, _ work: @escaping @Sendable () async -> T) async -> T? {
    await withCheckedContinuation { done in
      let waiting = OSAllocatedUnfairLock(initialState: true)
      let say: @Sendable (T?) -> Void = { answer in
        let first = waiting.withLock { yes in
          defer { yes = false }
          return yes
        }
        if first { done.resume(returning: answer) }
      }
      let clock = Task {
        try? await Task.sleep(for: limit)
        say(nil)
      }
      Task {
        say(await work())
        clock.cancel()
      }
    }
  }
}

/// Fetches the pages of an online chapter. The actor only keeps count. Every download happens outside it, so a slow page
/// never holds up another page, your place, or the shelf.
actor StreamPages {
  typealias Ask = @Sendable (String) throws -> String
  static let shared = StreamPages()
  /// Whether a page is known by where it is on a server, `online/AT/BOOK/PAGE`, and not by its fingerprint.
  nonisolated static func online(_ print: String) -> Bool { print.hasPrefix("online/") }
  private let root: URL
  private var ready = false

  /// Pages stay in memory for turning back. Oldest use goes first.
  private static let most = 200, room = 96 * 1024 * 1024
  private var recent = [String: Data](), order = [String](), held = 0
  private var coming = [String: Task<Data, Error>]()
  /// How many pages each chapter has, so nobody asks for one after the last.
  private var lengths = [String: Int]()
  /// How many downloads run at once. The newest request goes first, because that's the page on the screen.
  private static let lanes = 6
  private var running = 0, line = [CheckedContinuation<Void, Never>]()

  #if STREAM_TEST
    nonisolated(unsafe) static var server: Ask = { _ in throw URLError(.unsupportedURL) }
  #endif
  private static let engine: Ask = { told in
    #if STREAM_TEST
      return try server(told)
    #else
      guard let answer = ferry_ask("server-page", told) else { throw URLError(.badServerResponse) }
      defer { ferry_free(answer) }
      return String(cString: answer)
    #endif
  }

  func bytes(_ key: String, ask: Ask? = nil) async throws -> Data {
    try Task.checkCancellation()
    if let data = recent[key] {
      order.removeAll { $0 == key }
      order.append(key)
      return data
    }
    let parts = key.split(separator: "/")
    guard parts.count == 4, parts[0] == "online", let n = UInt32(parts[3]), n > 0 else { throw URLError(.badURL) }
    // Everybody who wants the same page waits for the same download.
    if let task = coming[key] { return try await task.value }
    let (at, book, ask) = (String(parts[1]), String(parts[2]), ask ?? Self.engine)
    let task = Task { try await self.load(at: at, book: book, page: n, ask: ask) }
    coming[key] = task
    defer { coming[key] = nil }
    let data = try await task.value
    keep(data, as: key)
    return data
  }
  /// A page that's still here. Nobody is asked for it.
  func had(_ key: String) -> Data? { recent[key] }
  /// The next two pages of a strip and the two before, so scrolling doesn't meet an empty one either way. `came` hears each
  /// one's shape, so there's room for it before it's on the screen.
  func around(_ key: String, came: @escaping @Sendable (String, _ wide: Int, _ tall: Int) -> Void) {
    let parts = key.split(separator: "/")
    guard parts.count == 4, let n = Int(parts[3]), let last = lengths["\(parts[1])/\(parts[2])"] else { return }
    for page in [n - 2, n - 1, n + 2, n + 1] where page >= 1 && page <= last {
      let next = (parts.dropLast() + ["\(page)"]).joined(separator: "/")
      guard recent[next] == nil, coming[next] == nil else { continue }
      Task { if let size = try? Self.size(await bytes(next)) { came(next, size.wide, size.tall) } }
    }
  }
  func shape(_ key: String) async throws -> String {
    let size = try Self.size(await bytes(key))
    return "{\"wide\":\(size.wide),\"tall\":\(size.tall)}"
  }
  private static func size(_ data: Data) throws -> (wide: Int, tall: Int) {
    guard let source = CGImageSourceCreateWithData(data as CFData, nil),
          let info = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let wide = info[kCGImagePropertyPixelWidth] as? Int, let tall = info[kCGImagePropertyPixelHeight] as? Int
    else { throw URLError(.cannotDecodeContentData) }
    return (wide, tall)
  }
  private func keep(_ data: Data, as key: String) {
    guard recent[key] == nil else { return }
    recent[key] = data
    order.append(key)
    held += data.count
    while order.count > 1, order.count > Self.most || held > Self.room {
      held -= recent.removeValue(forKey: order.removeFirst())?.count ?? 0
    }
  }
  private func load(at: String, book: String, page: UInt32, ask: @escaping Ask) async throws -> Data {
    if running >= Self.lanes { await withCheckedContinuation { line.append($0) } } else { running += 1 }
    // The turn passes straight to whoever is next, so the count stays the same.
    defer { if let next = line.popLast() { next.resume() } else { running -= 1 } }
    try prepare()
    let folder = folder
    let (data, pages) = try await Waiting.run { try Self.fetch(at: at, book: book, page: page, into: folder, ask: ask) }
    lengths["\(at)/\(book)"] = pages
    return data
  }

  init() {
    #if os(macOS)
      root = URL(filePath: NSTemporaryDirectory()).appending(path: Bundle.main.bundleIdentifier ?? "page.lastferry.app")
    #else
      root = URL(filePath: NSHomeDirectory()).appending(path: "tmp")
    #endif
  }

  #if STREAM_TEST
    init(root: URL) { self.root = root }
  #endif

  private var folder: URL { root.appending(path: "ferry-stream") }

  /// Only on the first open in a run. An ordinary wake must leave the displayed image alone.
  func prepare() throws {
    guard !ready else { return }
    let files = FileManager.default
    try files.createDirectory(at: root, withIntermediateDirectories: true)
    guard try root.resourceValues(forKeys: [.isSymbolicLinkKey]).isSymbolicLink != true else {
      throw CocoaError(.fileWriteNoPermission)
    }
    if files.fileExists(atPath: folder.path) { try files.removeItem(at: folder) }
    try files.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    ready = true
  }

  private static func fetch(at: String, book: String, page: UInt32, into folder: URL, ask: Ask) throws -> (Data, Int) {
    let files = FileManager.default
    let slot = folder.appending(path: UUID().uuidString)
    try files.createDirectory(at: slot, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    // Nothing of a page that was only read online stays on disk.
    defer { try? files.removeItem(at: slot) }

    // The engine chooses the extension from the bytes. No server-supplied title becomes a path.
    let request: [String: Any] = ["at": at, "book": book, "page": page, "to": slot.appending(path: "page").path]
    let reply = try ask(String(decoding: try JSONSerialization.data(withJSONObject: request), as: UTF8.self))
    guard let result = try JSONSerialization.jsonObject(with: Data(reply.utf8)) as? [String: Any],
          result["error"] == nil, result["page"] as? UInt32 == page, let pages = result["pages"] as? Int, let path = result["file"] as? String
    else { throw URLError(.badServerResponse) }
    let file = URL(filePath: path)
    // Foundation may say /var where the engine says /private/var. Compare the folders they lead to, then the name.
    guard file.deletingLastPathComponent().resolvingSymlinksInPath().path == slot.resolvingSymlinksInPath().path,
          file.deletingPathExtension().lastPathComponent == "page",
          !file.pathExtension.isEmpty else { throw CocoaError(.fileReadInvalidFileName) }
    let info = try file.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey, .isSymbolicLinkKey])
    guard info.isRegularFile == true, info.isSymbolicLink != true, let bytes = info.fileSize,
          (1...16 * 1024 * 1024).contains(bytes) else { throw URLError(.cannotDecodeContentData) }
    let data = try Data(contentsOf: file)
    // Only the header is read here. Whoever draws it decodes it once.
    guard let image = CGImageSourceCreateWithData(data as CFData, nil), CGImageSourceGetStatusAtIndex(image, 0) == .statusComplete,
          let info = CGImageSourceCopyPropertiesAtIndex(image, 0, nil) as? [CFString: Any],
          let wide = info[kCGImagePropertyPixelWidth] as? Int, let tall = info[kCGImagePropertyPixelHeight] as? Int,
          wide > 0, tall > 0, wide <= 100_000_000 / tall else { throw URLError(.cannotDecodeContentData) }
    return (data, pages)
  }
}
