import Foundation

/// A press goes as far as it should, presses add up, and a held key gathers speed to a limit.
@main struct CheckPace {
  static let tall = 1000.0, step = 850.0
  static func run(_ pace: inout Pace, from: Double, for time: Double, top: inout Double) -> Double {
    var gone = 0.0, now = from
    while now < from + time {
      now += 1.0 / 120
      let d = pace.go(1.0 / 120, at: now)
      top = max(top, abs(d) * 120)
      gone += d
    }
    return gone
  }
  static func main() {
    var top = 0.0
    for way in [1.0, -1] {
      var one = Pace()
      one.press(way * step, tall: tall, at: 0, held: false)
      let gone = run(&one, from: 0, for: 0.8, top: &top)
      precondition(abs(gone - way * step) < 0.01 && one.still, "One press went \(gone)")
    }
    print("One press goes exactly as far as you chose, either way.")

    var many = Pace(), gone = 0.0
    for n in 0..<5 {
      many.press(step, tall: tall, at: Double(n) * 0.2, held: false)
      gone += run(&many, from: Double(n) * 0.2, for: 0.2, top: &top)
    }
    gone += run(&many, from: 1, for: 2, top: &top)
    precondition(gone > step * 6 && gone < step * 9 && many.still, "Five quick presses went \(gone)")
    print("Five quick presses go further than five slow ones.")

    var held = Pace(), early = 0.0, late = 0.0
    held.press(step, tall: tall, at: 0, held: false)
    _ = run(&held, from: 0, for: 0.4, top: &early)
    early = 0
    held.press(step, tall: tall, at: 0.4, held: true)
    _ = run(&held, from: 0.4, for: 0.3, top: &early)
    held.press(step, tall: tall, at: 0.7, held: true)
    _ = run(&held, from: 0.7, for: 4, top: &late)
    precondition(late > early * 1.5 && late <= Pace.limit * tall + 1, "\(early), then \(late)")
    held.free()
    let on = run(&held, from: 4.7, for: 2, top: &late)
    precondition(on > 0 && on < tall && held.still, "Ran on \(on)")
    print("A held key gathers speed to a limit, and runs on less than a screen.")

    var turn = Pace()
    turn.press(step, tall: tall, at: 0, held: false)
    _ = run(&turn, from: 0, for: 0.1, top: &top)
    turn.press(-step, tall: tall, at: 0.1, held: false)
    let back = run(&turn, from: 0.1, for: 1, top: &top)
    precondition(abs(back + step) < 0.01, "Turning round went \(back)")
    print("Turning round is at once.")
  }
}
