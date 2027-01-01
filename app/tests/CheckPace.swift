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

    /// Where presses end, down a strip of pages this tall, from this far into the first.
    func walk(_ page: Double, from: Double, room: Double = 12, way: Double = 1, by: Double = step, times: Int) -> [Double] {
      var at = from
      return (0..<times).map { _ in
        var pace = Pace()
        pace.press(way * by, tall: tall, at: 0, held: false)
        let tops = (0..<40).map { Double($0) * (page + room) - at }
        if page <= tall * 1.5 { pace.land(on: tops.map { .init(at: $0, clear: abs($0) - room) }) }
        at += pace.left
        return at
      }
    }
    precondition(walk(1000, from: 100, times: 3) == [1012, 2024, 3036], "\(walk(1000, from: 100, times: 3))")
    precondition(walk(1000, from: 4000, way: -1, times: 3) == [3036, 2024, 1012], "\(walk(1000, from: 4000, way: -1, times: 3))")
    // A whole page up from here would pass over the last of it unseen, so it takes two.
    precondition(walk(1000, from: 4148, way: -1, times: 3) == [3592, 3036, 2024], "\(walk(1000, from: 4148, way: -1, times: 3))")
    print("A little off is put right by the next press, either way.")
    precondition(walk(1050, from: 0, times: 4) == [531, 1062, 1593, 2124], "\(walk(1050, from: 0, times: 4))")
    print("A page just taller than the screen takes two even presses.")
    precondition(walk(9000, from: 100, times: 2) == [950, 1800], "A long drawing has no stops")
    for page in stride(from: 300.0, through: 1500, by: 37) {
      for from in stride(from: 0.0, to: page, by: 41) {
        var at = from
        for next in walk(page, from: from, times: 12) {
          precondition(next > at + step * 0.49 && next - at <= tall + 14, "\(page) from \(from): \(at) to \(next)")
          at = next
        }
      }
    }
    print("No press is a sliver, and none passes over anything unseen.")
  }
}
