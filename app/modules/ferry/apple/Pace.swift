import Foundation

/// How a strip moves for a tap or a key. One press goes exactly as far as you chose. Presses close together go further each
/// time, and a key that's held gathers speed, up to a limit. It always slows into its stop, and turning round is at once.
struct Pace {
  /// Still to go, and how fast, in points. On down the strip is more than nothing.
  private(set) var left = 0.0, speed = 0.0
  private var run = 0, pressed = -9.0, holding: (way: Double, since: Double)?
  private var step = 0.0, tall = 0.0
  /// How quickly it settles. A press takes about a third of a second.
  private static let pull = 16.0
  /// The fastest it goes, in screens a second. Pages still go by as pages.
  static let limit = 7.0
  var still: Bool { holding == nil && abs(left) < 0.5 && abs(speed) < 8 }
  var held: Bool { holding != nil }

  /// `by` is how far one press goes, and `held` that the key hasn't been let go of.
  mutating func press(_ by: Double, tall: Double, at now: Double, held: Bool) {
    guard by != 0, tall > 0 else { return }
    let way = by < 0 ? -1.0 : 1.0
    (step, self.tall) = (abs(by), tall)
    if held {
      if holding?.way != way { holding = (way, now) }
      return
    }
    holding = nil
    let on = now - pressed < 0.45 && left * way >= 0 && speed * way >= 0
    run = on ? run + 1 : 0
    pressed = now
    if !on, left * way < 0 || speed * way < 0 { (left, speed) = (0, 0) }
    left += by * min(1 + 0.3 * Double(run), 3)
    left = max(-4 * tall, min(4 * tall, left))
  }
  /// The key's up. It runs on a little, the more the faster it was going.
  mutating func free() {
    guard holding != nil else { return }
    holding = nil
    left = speed * 2 / Self.pull
  }
  mutating func stop() { (left, speed, holding, run) = (0, 0, nil, 0) }
  /// How far it goes in this much time.
  mutating func go(_ time: Double, at now: Double) -> Double {
    let most = Self.limit * tall
    var gone = 0.0, rest = min(time, 0.05)
    while rest > 0 {
      let t = min(rest, 1.0 / 240)
      rest -= t
      if let holding {
        // Three presses a second to begin with, and twice as fast after each half second or so.
        let goal = holding.way * min(most, step * 3 * pow(2, (now - holding.since) / 0.6))
        speed += (goal - speed) * (1 - exp(-10 * t))
      } else {
        speed += (Self.pull * Self.pull * left - 2 * Self.pull * speed) * t
        speed = max(-most, min(most, speed))
      }
      gone += speed * t
      if holding == nil { left -= speed * t }
    }
    if still {
      gone += left
      (left, speed) = (0, 0)
    }
    return gone
  }
}
