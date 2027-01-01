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
    precondition(late > early * 1.5 && late > Pace.limit * tall * 2 && late <= Pace.rush * tall + 1, "\(early), then \(late)")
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

    // A long drawing with a bubble every so often, drawn with Vision's own kind of lines: three to a bubble, and some found twice.
    var lines: [CGRect] = [], at = 300.0
    for n in 0..<60 {
      for row in 0..<(1 + n % 4) { lines.append(CGRect(x: 100, y: at + Double(row) * 34, width: 300, height: 28)) }
      if n % 5 == 0 { lines.append(CGRect(x: 110, y: at + 3, width: 250, height: 24)) }
      at += 260 + Double(n * 137 % 400)
    }
    // Looked at closer, the same page and its bubbles are bigger, and the screen isn't.
    for closer in [1.0, 1.5] {
      let (lines, at) = (lines.map { $0.applying(.init(scaleX: closer, y: closer)) }, at * closer)
      let wide = Bubbles.page(across: 1000, share: 0.8, closer: closer)
      let one = [CGRect(x: 100, y: 300, width: 300, height: 28)], near = one.map { $0.applying(.init(scaleX: closer, y: closer)) }
      precondition(abs(Bubbles.blocks(near, from: 0, tall: 1e6, wide: wide)[0].round - Bubbles.blocks(one, from: 0, tall: 1e6, wide: 800)[0].round * closer) < 0.01, "A bubble keeps its shape")
      let words = Bubbles.together(lines).map { (top: $0.map(\.minY).min()!, bottom: $0.map(\.maxY).max()!) }
      precondition(words.count == 60, "\(words.count) bubbles")
      for way in [1.0, -1] {
        for by in [500.0, 850, 1000] {
          for from in stride(from: 0.0, to: 900, by: 45) {
            var top = way > 0 ? from : at - from, views = [top]
            while way > 0 ? top < at : top > 0 {
              var pace = Pace()
              pace.press(way * by, tall: tall, at: 0, held: false)
              pace.land(on: [], clear: Bubbles.blocks(lines, from: top, tall: tall, wide: wide))
              precondition(pace.left * way >= by * 0.49 && abs(pace.left) <= tall + 1, "\(top) goes \(pace.left)")
              top += pace.left
              views.append(top)
              precondition(!words.contains { one in [top, top + tall].contains { one.top < $0 - 1 && one.bottom > $0 + 1 } }, "Cut at \(top), by \(by)")
            }
            let (low, high) = (views.min()!, views.max()! + tall)
            precondition(words.allSatisfy { one in one.top < low || one.bottom > high || views.contains { $0 <= one.top && $0 + tall >= one.bottom } }, "Something was never whole")
          }
        }
      }
    }
    print("A press ends between bubbles, and each of them is whole at some point, either way.")
    precondition(Bubbles.together([CGRect(x: 0, y: 970, width: 200, height: 28), CGRect(x: 20, y: 1004, width: 200, height: 28)]).count == 1)
    var seam = Pace()
    seam.press(step, tall: tall, at: 0, held: false)
    seam.land(on: [.init(at: 900, clear: 900)], clear: [.init(top: 860, bottom: 940, round: 20)])
    precondition(seam.left < 860, "A page's top through a bubble: \(seam.left)")
    print("A bubble that runs over two pages is one, and no press ends on the edge that goes through it.")
    var wall = Pace()
    wall.press(step, tall: tall, at: 0, held: false)
    wall.land(on: [], clear: Bubbles.blocks((0..<200).map { CGRect(x: 0, y: Double($0) * 30, width: 700, height: 26) }, from: 0, tall: tall, wide: 800))
    precondition(wall.left > step * 0.6, "A wall of words: \(wall.left)")
    print("A page that's all words still moves, and ends between two lines.")
  }
}
