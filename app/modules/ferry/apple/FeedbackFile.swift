import Foundation

/// The preview is the file. Generating another draft here would change its identifier.
@MainActor enum FeedbackFile {
  static let name = "Ferry feedback.json"

  /// A Mac can ask for a destination before writing anything.
  static func save(_ text: String, choose: (String) async throws -> URL?) async throws -> Bool {
    guard let destination = try await choose(name) else { return false }
    try Data(text.utf8).write(to: destination, options: .atomic)
    return true
  }

  /// The Files picker needs an existing file. Give each picker its own private copy.
  static func export(_ text: String, present: (URL) async throws -> Bool) async throws -> Bool {
    let manager = FileManager.default
    let dir = manager.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
    try manager.createDirectory(at: dir, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    defer { try? manager.removeItem(at: dir) }
    let file = dir.appending(path: name)
    try Data(text.utf8).write(to: file, options: [.withoutOverwriting, .completeFileProtection])
    return try await present(file)
  }
}
