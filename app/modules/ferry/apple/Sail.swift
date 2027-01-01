import CoreGraphics

/// How far the ferry has sailed between two stops, from where they are on the screen and nothing else. So it's the same going
/// back, and it stands wherever you stop.
nonisolated enum Sail {
  /// How big the ferry is, and how much room there is under the next stop when no chapter is laid there.
  static let size: CGFloat = 36, room: CGFloat = 200

  /// `start` is where it casts off, from the top of the screen. `way` is how far it goes, and `tall` is how tall the screen is.
  /// With the next chapter `joined`, it ties up as the stop nears the middle. Without one you can't scroll that far, so it's
  /// there sooner.
  static func part(start: CGFloat, way: CGFloat, tall: CGFloat, joined: Bool) -> CGFloat {
    let from = tall * 0.84, to = (joined ? tall * 0.56 : max(0, tall - room)) - way - size
    guard way > 0, from > to else { return 0 }
    return CGFloat(Move.swell.at(Float((from - start) / (from - to))))
  }
  /// How much of the light has gathered where it starts. It's all there by the time it casts off.
  static func gathered(start: CGFloat, tall: CGFloat) -> CGFloat { tall > 0 ? ease((tall - start) / (tall * 0.16)) : 0 }
  /// The middle of the route, in a stop this wide. It's where `end.contract` puts it.
  static func route(_ wide: CGFloat) -> CGFloat { max(24, (wide - 340) / 2) + 10 }
}

/// From none to all, slowly at both ends.
nonisolated func ease(_ part: CGFloat) -> CGFloat {
  let t = min(max(part, 0), 1)
  return t * t * (3 - 2 * t)
}

/// The one light, on its way along the route. Everything here comes from how far the ferry has got.
nonisolated struct Crossing {
  enum Stop { case last, next }
  struct Ring: Equatable { let stop: Stop, arrives: Bool }
  private enum Place { case last, water, next }
  private var place: Place?

  /// How much of the light is at the stop it leaves, at the stop it comes to, and on the line behind it.
  static func light(_ part: CGFloat) -> (last: CGFloat, next: CGFloat, tail: CGFloat) {
    let last = 1 - ease(part / 0.14), next = ease((part - 0.86) / 0.14)
    return (last, next, (1 - last) * (1 - next))
  }
  /// The ring to show now, if any. Leaving and arriving are far enough apart that a hand that isn't steady can't ring twice.
  /// The first look says nothing, and neither does a jump right across until it's there.
  mutating func ring(_ part: CGFloat) -> Ring? {
    let was = place
    switch part {
    case ...0.01: place = .last
    case 0.99...: place = .next
    case 0.08...0.92: place = .water
    default: if was == nil { place = part < 0.5 ? .last : .next }
    }
    guard let was, let place, was != place else { return nil }
    switch (was, place) {
    case (_, .last): return Ring(stop: .last, arrives: true)
    case (_, .next): return Ring(stop: .next, arrives: true)
    case (.last, _): return Ring(stop: .last, arrives: false)
    default: return Ring(stop: .next, arrives: false)
    }
  }
  mutating func forget() { place = nil }
}

/// A page going into the stop beside it, in squares. Each square has its own place in the order, so it's the same drawing
/// every time. `down` counts from where the two meet: the stop is from 0, and the page is under it.
nonisolated enum Grain {
  static let square: CGFloat = 2
  /// How far it goes into the page, where there may be words, and into the stop. And how far the route goes into the page.
  static let page: CGFloat = 24, stop: CGFloat = 170, route: CGFloat = 72

  static func on(_ across: Int, _ down: Int, _ much: CGFloat) -> Bool {
    let (x, y) = (across & 7, down & 7)
    var rank = 0
    for bit in 0..<3 {
      let (a, b) = (x >> bit & 1, y >> bit & 1)
      rank |= (a ^ b) << (5 - 2 * bit) | b << (4 - 2 * bit)
    }
    return CGFloat(rank) + 0.5 < much * 64
  }
  /// How much of the page there is, from all of it to none.
  static func much(_ down: CGFloat) -> CGFloat { 1 - ease((down + page) / (page + stop)) }
  /// The line it thins out along isn't straight. It rises and falls a little, like water on a shore.
  static func shore(_ x: CGFloat) -> CGFloat { 9 * sin(x / 67) + 5 * sin(x / 29 + 2) + 14 }
  /// How much of that is left near words. None behind them, and it comes back slowly to the sides, where there's room. The
  /// route keeps some room too, and more of it further in.
  static func spare(_ x: CGFloat, _ y: CGFloat, words: CGRect, route: CGFloat, deep: CGFloat = 0) -> CGFloat {
    let across = max(words.minX - x, 0, x - words.maxX) / 170, along = max(words.minY - y - shore(x) * 0.6, 0, y - words.maxY - shore(x) * 0.6) / 52
    let t = min((across * across + along * along).squareRoot(), 1)
    return t * t * (3 - 2 * t) * ease((abs(x - route) - 3) / (18 + 60 * ease(deep / 70)))
  }
  /// How much of the lamp's light there is near words. It's brightest round the ferry and out to the sides.
  static func dim(_ x: CGFloat, _ y: CGFloat, words: CGRect) -> CGFloat {
    let across = max(words.minX - x, 0, x - words.maxX), along = max(words.minY - y, 0, y - words.maxY)
    return 0.4 + 0.6 * ease((across * across + along * along).squareRoot() / 70)
  }
  /// How much of the stop's colour there is on the page, `off` from the route. It's a thin point that the line comes in along.
  static func point(off: CGFloat, down: CGFloat) -> CGFloat {
    let part = ease((down + route) / route)
    return (1 - ease((abs(off) - 2) / (3 + 14 * part))) * part * 0.95
  }
  /// The lamp on the water, from 0 in the middle to 1 at its edge.
  static func glow(_ far: CGFloat) -> CGFloat { far < 1 ? 0.42 * (1 - far * far) * (1 - far * far) : 0 }
}

