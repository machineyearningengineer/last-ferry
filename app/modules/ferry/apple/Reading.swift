import FerryDoor
import Foundation

/// Tells `Meter` when there's a page in front of you, and hands what it counted to the engine. The engine keeps none of it
/// unless you turned that on. Which keys you press and where the pointer goes are never looked at.
@MainActor final class Reading {
  static let shared = Reading()
  private var meter = Meter(), watching: [any NSObjectProtocol] = [], writing: Task<Void, Never>?
  /// It stops while the computer sleeps, and nobody can set it.
  private var now: Double { ProcessInfo.processInfo.systemUptime }

  func hear(_ what: String, _ release: String) {
    watch()
    look()
    switch what {
    case "at": meter.open(release, now: now, wall: .now)
    case "turn": meter.sign(now: now, wall: .now)
    case "done":
      meter.sign(now: now, wall: .now)
      meter.finish(release, wall: .now)
    default: return
    }
    write(all: what == "at" && release == "")
  }
  private func watch() {
    guard watching.isEmpty else { return }
    watching = Device.changes.map { center, name in
      center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.look() } }
    }
    // There's no later to write it in.
    watching.append(NotificationCenter.default.addObserver(forName: Device.leaving, object: nil, queue: .main) { [weak self] _ in
      MainActor.assumeIsolated {
        guard let self else { return }
        self.meter.show(false, sure: !Device.dark, now: self.now, wall: .now)
        // Somebody else may be writing. Each of these waits a second at most, and after one second there are no more.
        let end = self.now + 1
        for time in self.meter.take(all: true) where self.now < end { Self.tell(Self.request(time, leaving: true)) }
      }
    })
  }
  private func look() {
    let shown = Device.shown
    meter.show(shown, sure: !Device.dark, now: now, wall: .now)
    if !shown { write(all: true) }
  }
  private func write(all: Bool) {
    let times = meter.take(all: all).map { Self.request($0, leaving: false) }
    guard !times.isEmpty else { return }
    writing = Task { [writing] in
      await writing?.value
      for time in times { _ = await FerryModule.say { ferry_ask("stats", time) } }
    }
  }

  /// The screens' own questions. What's still being written goes first, and the day is today where you are.
  func ask(_ told: String) async throws -> String {
    meter.sign(now: now, wall: .now)
    write(all: true)
    await writing?.value
    guard var request = try JSONSerialization.jsonObject(with: Data(told.utf8)) as? [String: Any] else { throw URLError(.badURL) }
    request["day"] = meter.day(.now)
    let text = String(decoding: try JSONSerialization.data(withJSONObject: request), as: UTF8.self)
    return await FerryModule.say { ferry_ask("stats", text) }
  }

  private static func request(_ time: Meter.Time, leaving: Bool) -> String {
    let told: [String: Any] = ["op": "add", "release": time.release, "day": time.day, "hour": time.hour, "seconds": time.seconds, "done": time.done, "leaving": leaving]
    return (try? JSONSerialization.data(withJSONObject: told)).map { String(decoding: $0, as: UTF8.self) } ?? "{}"
  }
  private static func tell(_ request: String) {
    if let answer = ferry_ask("stats", request) { ferry_free(answer) }
  }
}
