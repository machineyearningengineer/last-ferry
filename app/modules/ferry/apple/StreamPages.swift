import Foundation
import ImageIO

/// Exact reads app:/tmp from the app container on iOS and from a bundle-specific folder on Mac.
/// Serialize the writes off the main actor so a second request can never evict a file in flight.
actor StreamPages {
  private let files = FileManager.default
  private let root: URL
  private var ready = false
  private var kept = [URL]()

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
    try files.createDirectory(at: root, withIntermediateDirectories: true)
    guard try root.resourceValues(forKeys: [.isSymbolicLinkKey]).isSymbolicLink != true else {
      throw CocoaError(.fileWriteNoPermission)
    }
    if files.fileExists(atPath: folder.path) { try files.removeItem(at: folder) }
    try files.createDirectory(at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    ready = true
  }

  func fetch(at: String, book: String, page: Double, ask: @Sendable (String) throws -> String) throws -> String {
    guard let n = UInt32(exactly: page), n > 0 else { throw URLError(.badURL) }
    try Task.checkCancellation()
    try prepare()
    let slot = folder.appending(path: UUID().uuidString)
    try files.createDirectory(at: slot, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    var keep = false
    defer { if !keep { try? files.removeItem(at: slot) } }

    // The engine chooses the extension from the bytes. No server-supplied title becomes a path.
    let request: [String: Any] = ["at": at, "book": book, "page": n, "to": slot.appending(path: "page").path]
    let told = String(decoding: try JSONSerialization.data(withJSONObject: request), as: UTF8.self)
    let reply = try ask(told)
    try Task.checkCancellation()
    guard let result = try JSONSerialization.jsonObject(with: Data(reply.utf8)) as? [String: Any],
          result["error"] == nil, result["page"] as? UInt32 == n, let path = result["file"] as? String
    else { throw URLError(.badServerResponse) }
    let file = URL(filePath: path)
    guard file.deletingPathExtension().path == slot.resolvingSymlinksInPath().appending(path: "page").path,
          !file.pathExtension.isEmpty else { throw CocoaError(.fileReadInvalidFileName) }
    try validate(file)

    // Keep the previous, current and next page at most, each within Exact's encoded image limit.
    while kept.count >= 3 {
      if files.fileExists(atPath: kept[0].path) { try files.removeItem(at: kept[0]) }
      kept.removeFirst()
    }
    kept.append(slot)
    keep = true
    return "app:/tmp/ferry-stream/\(slot.lastPathComponent)/\(file.lastPathComponent)"
  }

  private func validate(_ file: URL) throws {
    let info = try file.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey, .isSymbolicLinkKey])
    guard info.isRegularFile == true, info.isSymbolicLink != true, let bytes = info.fileSize,
          (1...16 * 1024 * 1024).contains(bytes),
          let image = CGImageSourceCreateWithURL(file as CFURL, nil),
          CGImageSourceCreateThumbnailAtIndex(image, 0, [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: 64,
          ] as CFDictionary) != nil, CGImageSourceGetStatusAtIndex(image, 0) == .statusComplete
    else { throw URLError(.cannotDecodeContentData) }
  }
}
