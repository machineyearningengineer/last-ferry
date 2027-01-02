import Foundation

/// How long a screen waits for an answer. Without a limit, one call that never answers leaves whatever waits for it waiting
/// until you quit. Nothing here asks twice: what was asked may still happen.
enum Patience {
  /// These ask a server. The engine gives up on a silent one after a minute, and its reason is better than ours.
  private static let servers: Set<String> = [
    "browse", "community-join", "community-look", "community-sync", "connect", "copy", "covers", "disconnect", "guests", "join", "lookup", "online-shape", "private", "server-progress", "server-sharing", "theme", "uninvite", "update-look",
  ]
  /// These take as long as your library is big, so no number is right.
  private static let long: Set<String> = [
    "batch", "empty", "export", "forget", "import", "list-pile", "mihon", "notebook", "open-pile", "remove", "removed", "sync", "undo", "update-take",
  ]
  /// These change nothing, so nobody needs to hear that one finished late.
  private static let looks: Set<String> = [
    "about", "browse", "coming", "comments", "communities", "community-look", "community-members", "covers", "feedback", "find", "guests", "looking", "lookup", "marks", "notes", "online-shape", "online-shapes", "pages", "pairs", "people",
    "piles", "reading", "series", "shelf", "shown", "state", "tags", "theme", "update-look", "update-state", "views",
  ]
  static func limit(_ name: String) -> Duration? {
    if long.contains(name) { return nil }
    if servers.contains(name) { return .seconds(90) }
    // The first open after an update may rebuild the index, and a chapter may be on a slow disk.
    return .seconds(name == "open" ? 60 : name == "pages" ? 30 : 10)
  }

  /// `late` is told when something that was given up on has changed things after all, so the screens can look again.
  static func wait(
    _ name: String, limit: Duration?, late: @escaping @Sendable () -> Void, _ work: @escaping @Sendable () async throws -> String
  ) async throws -> String {
    guard let limit else { return try await work() }
    let began = ContinuousClock.now
    let answer = await Waiting.within(limit) { () async -> Result<String, Error> in
      let answer: Result<String, Error>
      do { answer = .success(try await work()) } catch { answer = .failure(error) }
      if !looks.contains(name), ContinuousClock.now - began >= limit { late() }
      return answer
    }
    guard let answer else { throw URLError(.timedOut) }
    return try answer.get()
  }
}
