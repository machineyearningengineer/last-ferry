import Foundation

/// What a phone does in the moment its system gives it: swap with your other devices, and stay while anything is on its way.
/// They fetch from here, so being awake is most of it.
enum Round {
  /// The system gives about half a minute, and takes the app away if it's still going then.
  static let most = Duration.seconds(22)
  /// Long enough for another device to hear there's something new and ask for it.
  private static let least = Duration.seconds(6)

  /// Whether anything is still moving, either way. What's paused or can't go on isn't.
  static func moving(coming: String, state: String) -> Bool {
    func read(_ text: String) -> [String: Any] { (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any] ?? [:] }
    let rows = read(coming)["coming"] as? [[String: Any]] ?? []
    let fetching = rows.contains { $0["paused"] as? Bool != true && $0["over"] as? Bool != true && !($0["stuck"] is String) }
    return fetching || (read(state)["sending_to"] as? Int ?? 0) > 0
  }
  /// Says whether everything had arrived. If not, the system is asked for another go.
  static func go(within most: Duration = Round.most, ask: @Sendable (String, String) async -> String) async -> Bool {
    let began = ContinuousClock.now
    _ = await ask("sync", #"{"shelves":true}"#)
    // Something may have been put in the folder from outside, and the others only hear of what this phone has seen. A big
    // folder can take all the time there is, so what was known is passed on first.
    _ = await ask("look", "{}")
    if !Task.isCancelled, ContinuousClock.now - began < most { _ = await ask("sync", #"{"shelves":true}"#) }
    while !Task.isCancelled {
      let busy = moving(coming: await ask("coming", "{}"), state: await ask("state", "{}"))
      let gone = ContinuousClock.now - began
      if !busy, gone >= least { return true }
      if gone >= most { return false }
      try? await Task.sleep(for: .milliseconds(500))
    }
    return false
  }
}
