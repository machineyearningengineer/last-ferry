import Foundation

/// Looking closer keeps its place, its limits and its stops.
@main struct CheckNear {
  static func main() {
    var near: CGFloat = 1, met: [CGFloat] = []
    for _ in 0..<8 { near = Near.stop(near, closer: true, Near.strip); met.append(near) }
    precondition(met == [1.25, 1.5, 2, 3, 4, 4, 4, 4], "\(met)")
    met = []
    for _ in 0..<8 { near = Near.stop(near, closer: false, Near.strip); met.append(near) }
    precondition(met == [3, 2, 1.5, 1.25, 1, 0.75, 0.5, 0.5], "\(met)")
    precondition(Near.stop(1, closer: false, Near.book) == 1, "a page is never smaller than its fit")
    precondition(Near.stop(1.37, closer: true, Near.book) == 1.5 && Near.stop(1.37, closer: false, Near.book) == 1.25, "from between two stops it's the next one")
    precondition(Near.stop(0.92, closer: true, Near.strip) == 1 && Near.stop(1.08, closer: false, Near.strip) == 1, "the fit is never stepped over")
    print("ok   the keys stop where they should")

    precondition(Near.rest(1.05) == 1 && Near.rest(0.95) == 1 && Near.rest(1.2) == 1.2 && Near.rest(0.8) == 0.8)
    precondition(Near.held(9, Near.book) == 4 && Near.held(0.1, Near.strip) == 0.5 && Near.held(0.1, Near.book) == 1)
    print("ok   it rests at the fit, and has limits")

    precondition(abs(Near.rolled(1, by: 1, fine: false, Near.book) - 1.1) < 1e-9 && Near.rolled(1, by: 99, fine: false, Near.book) < 1.34, "one notch is a tenth, and a fast wheel isn't a leap")
    precondition(abs(Near.rolled(Near.rolled(2, by: 40, fine: true, Near.book), by: -40, fine: true, Near.book) - 2) < 1e-9, "there and back is where you were")
    print("ok   a wheel goes there and back")

    let room = CGSize(width: 600, height: 600), close = Near.look(at: CGRect(x: 200, y: 240, width: 200, height: 120), in: room)
    precondition(abs(close.near - 2.82) < 0.001 && abs(close.seen.midX - 300) < 1e-6 && abs(close.seen.midY - 300) < 1e-6, "\(close)")
    let corner = Near.look(at: CGRect(x: 0, y: 0, width: 60, height: 60), in: room)
    precondition(corner.near == 4 && corner.seen.origin == .zero, "a corner stays on the screen")
    let all = Near.look(at: CGRect(x: 100, y: 0, width: 400, height: 600), in: room)
    precondition(all.near == 1 && all.seen.origin == .zero, "the whole page is the fit")
    print("ok   a part of a page fills the screen")
    presses()
    print("ok   further away a press goes past more pages, and never past one you haven't seen")
  }

  /// A screen of 1000, and pages laid out one under another with room between them.
  static func presses() {
    for (tall, gap) in [([500.0], 0.0), ([500], 12), ([350], 12), ([240], 12), ([490], 0), ([700], 0), ([300, 520, 180, 610], 12)] {
      var tops = [0.0], ends = [0.0]
      for n in 0..<60 { tops.append(tops[n] + tall[n % tall.count] + gap); ends.append(tops[n] + tall[n % tall.count]) }
      for part in [0.5, 0.85, 1.0] {
        for way in [1.0, -1.0] {
          var at = way > 0 ? 0 : tops[40], most = 0
          for _ in 0..<12 {
            var pace = Pace()
            pace.press(way * part * 1000, tall: 1000, at: 0, held: false)
            let near = (0..<60).filter { abs(tops[$0] - at) < 3000 }.map { n in
              let bare = tops[n] > at ? (n > 0 ? tops[n] - ends[n] : 0) : tops[n + 1] - ends[n + 1]
              return Pace.Stop(at: tops[n] - at, clear: abs(tops[n] - at) - max(0, bare))
            }
            pace.land(on: near)
            guard way > 0 || at + pace.left >= 0 else { break }
            let gone = abs(pace.left), unseen = gone - 1000
            precondition(unseen <= gap + 2.5, "\(tall) \(gap) \(part): went \(gone) at once")
            at += pace.left
            // It's only ever in the middle of a page if there was no top near enough to stop at.
            let from = at - pace.left, reach = near.contains { $0.at * way > part * 500 + 1 && $0.at * way <= part * 1350 && $0.clear <= 1002 }
            precondition(!reach || tops.contains { abs($0 - at) < 1 }, "\(tall) \(gap) \(part): from \(from) it stopped at \(at), in the middle of a page")
            most = max(most, tops.filter { way > 0 ? $0 > at - gone + 1 && $0 <= at + 1 : $0 < at + gone - 1 && $0 >= at - 1 }.count)
          }
          print("     \(tall.map { Int($0) }) and \(Int(gap)), \(part) of the screen, \(way > 0 ? "on" : "back"): \(most) pages at most")
        }
      }
    }
  }
}
