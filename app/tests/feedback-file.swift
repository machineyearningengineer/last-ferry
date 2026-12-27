import Foundation

@main struct FeedbackFileTest {
  enum Failure: Error { case unavailable }

  @MainActor static func main() async throws {
    let root = URL(filePath: CommandLine.arguments[1], directoryHint: .isDirectory)
    let destination = root.appending(path: "Chosen name.json")
    let preview = #"{ "id": "one draft", "observed": "雨 ☂️" }"#
    let expected = Data(preview.utf8)
    let cancelled = try await FeedbackFile.save(preview) { _ in nil }
    precondition(!cancelled && !FileManager.default.fileExists(atPath: destination.path))
    let saved = try await FeedbackFile.save(preview) { name in
      precondition(name == "Ferry feedback.json")
      return destination
    }
    let actual = try Data(contentsOf: destination)
    precondition(saved && actual == expected)
    do {
      _ = try await FeedbackFile.save(preview) { _ in root.appending(path: "absent/file") }
      fatalError("An unwritable destination must report failure")
    } catch is CocoaError {}
    for outcome in [0,1,2] {
      var staged: URL?
      do {
        let result = try await FeedbackFile.export(preview) { url in
          staged = url
          let bytes = try Data(contentsOf: url)
          precondition(url.lastPathComponent == "Ferry feedback.json" && bytes == expected)
          if outcome == 2 { throw Failure.unavailable }
          return outcome == 1
        }
        precondition(outcome != 2 && result == (outcome == 1))
      } catch Failure.unavailable { precondition(outcome == 2) }
      guard let staged else { fatalError("No file offered") }
      precondition(!FileManager.default.fileExists(atPath: staged.deletingLastPathComponent().path))
    }
    print("Reviewed bytes preserved. Cancel, write error, picker failure and cleanup passed.")
  }
}
