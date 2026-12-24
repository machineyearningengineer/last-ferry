import QuartzCore

/// From 0 to 1 between `a` and `b`, starting and stopping softly.
nonisolated func ease(_ a: Float, _ b: Float, _ x: Float) -> Float {
  let t = max(0, min(1, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}
nonisolated func blend(_ a: Float, _ b: Float, _ t: Float) -> Float { a + (b - a) * t }

/// How your ferry comes in the first time you open Ferry on a Mac: from far off in the dark, slowing as the water takes hold
/// of it, and rocking when it stops. Everything is worked out from when it set out, so your desktop and the window can both
/// draw the same moment, and nothing jumps between them.
struct Voyage {
  /// When it comes to rest, how long it sails, when the words can come, and when it only floats.
  static let rest: Float = 8.6, long: Float = 6.7, words: Float = 9.4, over: Float = 13
  private static let bulb: [(Float, Float)] = [(0, 0), (0.09, 0.75), (0.16, 0.1), (0.21, 0.5), (0.49, 0.06), (0.61, 0.9), (0.77, 0.55), (1.47, 1)]

  var began: CFTimeInterval
  /// Seconds since then.
  var t: Float = 0
  /// Where the left of your screen is, and how wide it is, in the window's own numbers.
  var shore: Float = 0, across: Float = 0
  /// When you came aboard. The others leave you to it.
  var left: Float?
  var sailing: Bool { left == nil && t < Self.over }

  /// An old lamp catching.
  var warm: Float {
    let x = t - 1.9
    guard x > 0, let i = Self.bulb.firstIndex(where: { $0.0 > x }) else { return x > 0 ? 1 : 0 }
    let (a, b) = (Self.bulb[i - 1], Self.bulb[i])
    return blend(a.1, b.1, (x - a.0) / (b.0 - a.0))
  }
  var body: Float { blend(0.25, 1, ease(2.6, 6.6, t)) }
  /// The window opens round its light.
  var open: Float { ease(7.5, 9.5, t) }

  /// Your boat, some time ago, if `goal` is where it stops. It has weight: it's already moving when you first see it, and its
  /// distance shrinks steadily, so it grows the way something really coming towards you would.
  func steer(_ goal: Boat, horizon: Float, ago: Float = 0) -> Boat {
    let at = t - ago, p = max(0, min(1, (at - Self.rest + Self.long) / Self.long)), e = 1 - pow(1 - p, 2.1), near = 1 / (6.6 - 5.6 * e)
    let from = (shore + across * 0.02 - goal.at.x) * 6.6, still = max(0, at - Self.rest + 1.1)
    var b = goal
    b.at = SIMD2(goal.at.x + from * pow(1 - e, 1.55) * near, horizon + (goal.at.y - horizon) * near)
    b.size = goal.size * near
    b.way = pow(1 - p, 0.8) * ease(0, 0.06, p)
    b.turn = blend(0.8, 1, ease(0.15, 0.95, e))
    b.tilt = exp(-still * 0.75) * sin(still * 2.3) * 0.045 * ease(0, 0.4, still)
    return b
  }
  /// Where it's just been, for the wake.
  func trail(_ goal: Boat, horizon: Float) -> [Boat] {
    t < Self.rest + 4 && sailing ? (0..<46).map { steer(goal, horizon: horizon, ago: Float($0) * 0.1) } : []
  }
  /// Four small ferries keep it company. `middle` and `wide` are the part of the window the sea has.
  func company(middle: Float, wide: Float, horizon: Float, unit: Float) -> [Boat] {
    let from: [Float] = [-0.02, 0.1, -0.14, -0.04], to: [Float] = [-0.36, 0.38, -0.2, 0.23], bend: [Float] = [1.4, 0.8, 1.02, 1], down: [Float] = [0.2, 0.26, 0.1, 0.08]
    let gone = left.map { 1 - ease(0, 1.2, t - $0) } ?? 1
    return (0..<4).map { i in
      let w = 1 - pow(1 - max(0, min(1, (t - 3 - Float(i) * 0.4) / 5.6)), 2)
      let x = blend(shore + across * from[i], middle + wide * to[i], pow(w, bend[i]))
      return Boat(at: SIMD2(x, horizon + 5 + w * unit * down[i]), size: unit * blend(0.22, 0.4, w), alpha: ease(0, 0.25, w) * gone, own: Float(i) * 1.7, way: 1 - w)
    }
  }
}
