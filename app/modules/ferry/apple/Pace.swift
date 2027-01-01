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
  /// The fastest presses take it, and the fastest a held key does, in screens a second.
  static let limit = 7.0, rush = 24.0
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
  /// The top of a page, from where you are now. `clear` is how far you can go to it without passing over anything you
  /// haven't seen.
  struct Stop: Equatable { var at: Double, clear: Double }
  /// Ends a press at the top of a page when one is close to where it would have ended, so being a little off puts itself right
  /// instead of following you through the chapter. A page that's only a bit taller than the screen takes two even presses, and
  /// not a long one and a sliver. Nothing unseen is ever passed over, and a long drawing has no stops, so it moves as ever.
  mutating func land(on stops: [Stop]) {
    guard holding == nil, left != 0, step > 0 else { return }
    let way = left < 0 ? -1.0 : 1.0, end = abs(left)
    let ahead = stops.map { Stop(at: $0.at * way, clear: $0.clear) }.filter { $0.at > max(1, end - step / 2) }
    let near = ahead.filter { $0.at <= end || $0.at <= end + step * 0.35 && $0.clear <= tall + 2 }
    if let stop = near.min(by: { abs($0.at - end) < abs($1.at - end) }) {
      left = stop.at * way
    } else if run == 0, let next = ahead.map(\.at).min(), next <= step * 1.5 {
      left = next / 2 * way
    }
  }
  /// Words on the page, from where you are now, and how far outside them their bubble goes.
  struct Block: Equatable { var top: Double, bottom: Double, round: Double }
  /// Ends a press between the words and not through them. It goes a little further or less far for that, and never past words
  /// you haven't been able to read. Ends on the top of a page come first, and nothing here changes one.
  mutating func land(on stops: [Stop], clear blocks: [Block]) {
    guard holding == nil, left != 0, step > 0 else { return }
    let way = left < 0 ? -1.0 : 1.0
    // Going back is the same thing upside down.
    let blocks = way > 0 ? blocks : blocks.map { Block(top: tall - $0.bottom, bottom: tall - $0.top, round: $0.round) }
    let stops = stops.filter { stop in
      let edge = way > 0 ? stop.at : tall - stop.at
      return !blocks.contains { $0.top < edge - 1 && $0.bottom > edge + 1 }
    }
    land(on: stops)
    let end = abs(left)
    guard !blocks.isEmpty, !stops.contains(where: { abs($0.at * way - end) < 0.5 }) else { return }
    let hair = tall * 0.012
    var least = max(end - step * 0.5, min(end, step * 0.5)), most = end + step * 0.35
    if run == 0 {
      most = min(most, max(tall, end))
      // Words you can't see all of yet have to be whole after this.
      if let next = blocks.filter({ $0.bottom > tall - hair / 2 && $0.top > hair * 2 }).map(\.top).min() {
        most = min(most, next - hair)
        least = min(least, most)
      }
    }
    var ends = [min(max(end, least), most)]
    for block in blocks {
      for edge in [block.top - block.round, block.top - hair, block.bottom + hair, block.bottom + block.round] { ends += [edge, edge - tall] }
    }
    func cost(_ at: Double) -> Double {
      var sum = abs(at - end) / step
      for block in blocks {
        for (edge, much) in [(at, 3.0), (at + tall, 4.0)] {
          if block.top < edge - 1, block.bottom > edge + 1 {
            sum += much
          } else if block.round > 0 {
            // Some of the bubble's own edge is lost.
            let lost = edge <= block.top + 1 ? block.round - (block.top - edge) : block.round - (edge - block.bottom)
            sum += max(0, lost / block.round) * 0.4
          }
        }
      }
      return sum
    }
    let fits = ends.filter { $0 >= least - 0.01 && $0 <= most + 0.01 && $0 > 1 }
    if let best = fits.min(by: { cost($0) < cost($1) }) { left = best * way }
  }
  /// The key's up. It runs on a little, the more the faster it was going, and never further than it would from a press.
  mutating func free() {
    guard holding != nil else { return }
    holding = nil
    speed = max(-Self.limit * tall, min(Self.limit * tall, speed))
    left = speed * 2 / Self.pull
  }
  mutating func stop() { (left, speed, holding, run) = (0, 0, nil, 0) }
  /// How far it goes in this much time.
  mutating func go(_ time: Double, at now: Double) -> Double {
    let most = (holding == nil ? Self.limit : Self.rush) * tall
    var gone = 0.0, rest = min(time, 0.05)
    while rest > 0 {
      let t = min(rest, 1.0 / 240)
      rest -= t
      if let holding {
        // Three presses a second to begin with, and twice as fast after each half second or so, so a whole chapter is a few
        // seconds and the first one is still slow enough to stop where you mean to.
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
