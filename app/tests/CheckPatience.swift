import Foundation
import os

// What a screen gets when the engine is slow, fails or never answers.
@main struct CheckPatience {
  static func main() async throws {
    let heard = OSAllocatedUnfairLock(initialState: 0)
    @Sendable func late() { heard.withLock { $0 += 1 } }
    let soon = Duration.milliseconds(50)

    let quick = try await Patience.wait("rate", limit: soon, late: late) { "yes" }
    precondition(quick == "yes")
    do {
      _ = try await Patience.wait("rate", limit: soon, late: late) { throw URLError(.badURL) }
      preconditionFailure("A failure was lost")
    } catch { precondition((error as? URLError)?.code == .badURL) }
    precondition(heard.withLock { $0 } == 0)
    print("An answer or a failure in time is passed on.")

    for (name, times) in [("rate", 1), ("shelf", 1)] {
      let began = ContinuousClock.now
      do {
        _ = try await Patience.wait(name, limit: soon, late: late) {
          await Waiting.run { Thread.sleep(forTimeInterval: 0.6) }
          return "late"
        }
        preconditionFailure("It waited for a late answer")
      } catch { precondition((error as? URLError)?.code == .timedOut) }
      precondition(ContinuousClock.now - began < .milliseconds(500))
      try await Task.sleep(for: .seconds(1))
      precondition(heard.withLock { $0 } == times, "\(name) was heard \(heard.withLock { $0 }) times")
    }
    print("A late one is given up on. Only a late change is heard about.")

    precondition(Patience.limit("rate") == .seconds(10) && Patience.limit("browse") == .seconds(90) && Patience.limit("import") == nil)
    // One nobody has thought about yet still has a limit.
    precondition(Patience.limit("anything new") == .seconds(10))
  }
}
