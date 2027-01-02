import UIKit

/// You left Ferry while a chapter was on its way. The system gives an app about half a minute more, if it asks.
@MainActor enum Leaving {
  private static var watch: (any NSObjectProtocol)?
  static func start(_ ask: @escaping @Sendable (String, String) async -> String) {
    guard watch == nil else { return }
    watch = NotificationCenter.default.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in
      MainActor.assumeIsolated { stay(ask) }
    }
  }
  private static func stay(_ ask: @escaping @Sendable (String, String) async -> String) {
    var given = UIBackgroundTaskIdentifier.invalid
    func over() {
      if given != .invalid { UIApplication.shared.endBackgroundTask(given) }
      given = .invalid
    }
    let round = Task { _ = await Round.go(ask: ask); over() }
    given = UIApplication.shared.beginBackgroundTask(withName: "round") { round.cancel(); over() }
  }
}
