import simd

/// How the sea and everything on it looks, from plain numbers. It's site/first/sea.js, for a graphics chip.
extension Water {
  private static let deepest = SIMD4<Float>(0.106, 0.184, 0.204, 1), mid = SIMD4<Float>(0.29, 0.431, 0.455, 1)
  private static let pale = SIMD4<Float>(0.933, 0.949, 0.949, 1), amber = SIMD4<Float>(1, 0.784, 0.271, 1), wood = SIMD4<Float>(0.125, 0.208, 0.224, 1)
  private func rnd(_ a: Float, _ b: Float = 0) -> Float {
    let x = sin(Double(a) * 127.1 + Double(b) * 311.7) * 43758.5453
    return Float(x - x.rounded(.down))
  }
  private func faded(_ colour: SIMD4<Float>, _ alpha: Float) -> SIMD4<Float> { SIMD4(colour.x, colour.y, colour.z, colour.w * alpha) }
  /// How far a place is from the words.
  private func away(_ at: SIMD2<Float>, _ q: SIMD4<Float>) -> Float { hypot(max(q.x - at.x, at.x - q.z, 0), max(q.y - at.y, at.y - q.w, 0)) }

  /// How the water lifts and tips a boat. Three waves of different lengths, so it never quite repeats.
  private func ride(_ b: Boat) -> (lift: Float, tip: Float) {
    let a = s.time * 0.95 + b.own * 2.1, big: Float = b.dry ? 0.19 : 0.75 + b.way * 0.55
    let lift = sin(a) * 1.5 + sin(a * 1.73 + 1.1) * 0.7 + sin(a * 0.41 + 2) * 0.8
    let tip = cos(a - 0.35) * 0.021 + cos(a * 1.73 + 0.7) * 0.011 + sin(a * 0.37 + b.own) * 0.009
    return (lift * big, tip * big - b.way * 0.05 + b.tilt)
  }
  /// The logo's parts, in its own numbers: how far down each starts and ends, and its left and right at both.
  private struct Part { var top: Float, end: Float, a: SIMD2<Float>, b: SIMD2<Float>, colour: SIMD4<Float>, sail = false, lamp = false }
  /// The logo as a boat. With a cover, it carries that instead of its cargo.
  private func parts(_ b: Boat, cover: Int) -> [Part] {
    let body = simd_mix(Self.wood, Self.pale, SIMD4(repeating: b.body)), hull = Part(top: 40, end: 58, a: SIMD2(3, 61), b: SIMD2(13, 51), colour: body)
    if cover >= 0 {
      let ready = covers.indices.contains(cover) && covers[cover] != nil
      return [Part(top: -17, end: 37, a: SIMD2(14, 50), b: SIMD2(14, 50), colour: ready ? SIMD4(repeating: 1) : Self.wood, sail: ready), hull]
    }
    let glass = simd_mix(Self.wood, Self.amber, SIMD4(repeating: b.bulb))
    return [
      Part(top: 6, end: 34, a: SIMD2(10, 36), b: SIMD2(10, 31.5), colour: body), Part(top: 6, end: 34, a: SIMD2(42, 54), b: SIMD2(37.5, 54), colour: glass, lamp: true), hull,
    ]
  }
  /// x and y are where it meets the water, which covers the bottom of the hull.
  func draw(_ b: Boat, cover: Int, _ out: inout [Mark]) {
    let k = b.size / 64, (lift, tip) = ride(b), (up, over) = (sin(tip), cos(tip)), sits = b.at + SIMD2(0, (lift - b.hop * 22) * k)
    func at(_ x: Float, _ y: Float) -> SIMD2<Float> {
      let p = SIMD2((x - 32) * b.turn, y - 54) * k
      return sits + SIMD2(p.x * over - p.y * up, p.x * up + p.y * over)
    }
    let alpha = b.alpha * (cover < 0 ? min(1, b.body * 4) : 1), lamp = at(46, 24), warm = cover < 0 ? b.bulb : 1
    for part in parts(b, cover: cover) {
      let corners = [at(part.a.x, part.top), at(part.a.y, part.top), at(part.b.x, part.end), at(part.b.y, part.end)]
      var m = Mark(corners, faded(part.colour, part.lamp ? b.alpha : alpha), part.sail ? .cover : .flat, more: k, cover: cover)
      if !b.dry, b.hop * 22 < 3 { m.spare = b.at.y }
      if !b.dry, !part.sail, !part.lamp { m.lit = SIMD4(lamp.x, lamp.y, 54 * k, 0.62 * warm) }
      out.append(m)
    }
  }
  /// The same boat upside down in the water, broken into strips that drift apart as they come towards you.
  func mirror(_ b: Boat, cover: Int, _ out: inout [Mark]) {
    guard b.size >= 12, b.alpha >= 0.05 else { return }
    let k = b.size / 64, lift = ride(b).lift, n = b.size > 60 ? 30 : 9, all = parts(b, cover: cover), foot = b.at.y - lift * k * 0.6 + 2 * k
    for i in 0..<n {
      let j = Float(i), u = j / Float(n), y = b.at.y + pow(u, 1.25) * 62 * k + 1.5 * k, next = b.at.y + pow((j + 1) / Float(n), 1.25) * 62 * k + 1.5 * k
      let much = 0.3 * s.spread * b.alpha * pow(1 - u, 1.5) * (0.75 + 0.25 * sin(s.time * 2.1 + j * 1.9))
      if much < 0.012 { continue }
      let sway = sin(s.time * 1.6 - j * 0.55 + b.own) * 0.55 + sin(s.time * 2.7 - j * 1.31) * 0.25 + (rnd(j, b.own) - 0.5) * 0.9, x = b.at.x + sway * (1.2 + u * 11) * k
      // Which part of the boat this strip shows, counted up from the bottom of it.
      let near = 56 - (y - foot) / (0.86 * k), far = 56 - (y + (next - y) * (0.62 - u * 0.3) - foot) / (0.86 * k)
      for part in all {
        let low = min(near, part.end), high = max(far, part.top)
        if low <= high { continue }
        func side(_ at: Float) -> (part: Float, SIMD2<Float>, y: Float) {
          let t = (at - part.top) / (part.end - part.top)
          return (t, x + (part.a + (part.b - part.a) * t - 32) * k * b.turn, foot + (56 - at) * 0.86 * k)
        }
        let (v0, top, y0) = side(low), (v1, end, y1) = side(high)
        var m = Mark([SIMD2(top.x, y0), SIMD2(top.y, y0), SIMD2(end.x, y1), SIMD2(end.y, y1)], faded(part.colour, much), part.sail ? .mirror : .flat, more: v0, cover: cover)
        if part.sail { m.spare = v1 }
        out.append(m)
      }
    }
  }
  /// The lamp's own light, in the air and lying on the water. It swells as you set off.
  func shine(_ b: Boat, _ out: inout [Mark]) {
    let z = b.size, live = s.warm * (1 + sin(s.time * 7.3) * 0.018 + sin(s.time * 3.1) * 0.025), wide = z * (3.6 + s.rush * 1.6)
    out.append(Mark(glow: b.lamp, SIMD2(wide, wide), 0.3 * live, hard: 14))
    out.append(Mark(glow: b.lamp, SIMD2(z, z) * 1.1, 0.26 * live, hard: 5))
    out.append(Mark(glow: SIMD2(b.lamp.x, b.at.y + z * 0.7), SIMD2(z * 1.5, z * 1.1), 0.1 * live, hard: 3))
  }
  func stars(_ p: Place) -> [Mark] {
    (0..<46).compactMap { n in
      let i = Float(n), at = SIMD2(rnd(i, 1) * p.size.x, rnd(i, 2) * (p.horizon - 40)), r = 0.7 + rnd(i, 4) * 0.9
      return rnd(i, 3) > s.spread || away(at, p.quiet) < 20 ? nil : Mark(from: at, to: at + SIMD2(0.01, 0), thick: r * 2, Self.mid)
    }
  }
  /// Streams of light, rushing out of the lamp as you set off.
  func streams(_ b: Boat, _ p: Place, _ out: inout [Mark]) {
    guard s.rush > 0 else { return }
    let far = simd_length(p.size)
    for n in 0..<170 {
      let i = Float(n), h = rnd(i, 7), way = i / 170 * 2 * .pi + h * 0.04, go = rnd(i, 8) + s.flow * (0.45 + h * 0.5), part = go - go.rounded(.down)
      let d = 26 * exp(part * log(far / 26)), on = SIMD2(cos(way), sin(way)), at = b.lamp + on * d
      let much = s.rush * 0.8 * ease(24, 170, d) * ease(1, 0.8, part) * (0.3 + 0.7 * ease(p.horizon + 90, p.horizon - 40, at.y))
      if much > 0.01, away(at, p.quiet) > 30 {
        out.append(Mark(from: at, to: at + on * d * 0.5 * s.rush, thick: 0.7 + d * 0.0028, faded(h < 0.3 ? Self.amber : h < 0.62 ? Self.pale : Self.mid, much)))
      }
    }
  }
  private struct Foam { var y: Float, size: Float, age: Float, way: Float }
  private static let step: Float = 6
  /// Where the wake is, for every few points across.
  private func foam(_ wake: [Boat], _ wide: Float) -> [Foam?] {
    guard wake.count > 1 else { return [] }
    var out = [Foam?](repeating: nil, count: Int(wide / Self.step) + 1)
    for i in 1..<wake.count {
      let (new, old) = (wake[i - 1], wake[i]), far = new.at.x - old.at.x
      if far < 0.01 { continue }
      for n in max(0, Int((old.at.x / Self.step).rounded(.up)))..<max(0, max(Int((old.at.x / Self.step).rounded(.up)), Int((new.at.x / Self.step).rounded(.down)) + 1)) where n < out.count {
        let f = (new.at.x - Float(n) * Self.step) / far
        out[n] = Foam(y: blend(new.at.y, old.at.y, f), size: blend(new.size, old.size, f), age: (Float(i - 1) + f) * 0.1, way: blend(new.way, old.way, f))
      }
    }
    return out
  }
  /// The sea is grains of light, in rows that spread out as they come closer. How bright a place is decides how many show
  /// there, like the dots in a printed picture. Swell runs through the rows, and a boat that's moving leaves a wake.
  /// `big` is how coarse the grains are.
  func water(_ ours: Boat, _ crew: [Boat], _ wake: [Boat], _ p: Place, big: Float = 1, _ out: inout [Mark]) {
    let a = 80 * big, q: Float = 36, (w, h) = (p.size.x, p.size.y), rows = q * log(1 + (h - p.horizon) / a)
    let base = s.trip.rounded(.down), part = s.trip - base, far = simd_length(p.size) * s.spread
    // How much of the sea can be seen, and not only what the lamp touches.
    let soft = ease(0.5, 1, s.spread)
    let lamps = [(ours.lamp.x, ours.at.y, ours.size, s.warm * 1.1)] + crew.map { ($0.at.x + $0.size * 0.1, $0.at.y, $0.size, $0.alpha * 0.5) }
    let trail = foam(wake, p.size.x)
    for n in 0...Int(rows + 1) {
      let z = a * (exp((Float(n) + part) / q) - 1), y = p.horizon + z
      if y > h + 4 { break }
      let id = Float(n) - base, gap = (z + a) / q, one = gap * 2.7, drift = (rnd(id, 4) + s.time * 0.012 * (rnd(id, 5) - 0.3)) * 8
      let thick = max(gap * 0.17, 0.9 * big), mist = ease(-2 - 4 * soft, 26 - 19 * soft, z), long = 0.24 / (gap + 1.5)
      // Each lamp lays a narrow path of light that widens towards you.
      let paths = lamps.compactMap { x, top, size, power -> (Float, Float, Float)? in
        let v = (y - top) / size
        return v > -0.35 ? (x + sin(s.time * 0.9 + id * 0.55) * gap * 0.5, size * (0.2 + 0.17 * max(v, 0)), power * exp(-v * v * 0.34) * ease(-0.35, 0.05, v)) : nil
      }
      var k = (-ours.at.x / one - drift).rounded(.down) - 1
      while true {
        k += 1
        let x = ours.at.x + (k + 0.5 + drift) * one
        if x - one > w { break }
        let from = hypot(x - ours.at.x, (y - ours.at.y) * 1.7) / far, near = (soft + (1 - soft) * exp(-from * from * 4.2)) * mist
        if near < 0.03 { continue }
        let swell = sin(x * long + id * 0.32 - s.time * 0.8) + 0.55 * sin(x * long * 2.3 - id * 0.5 + s.time * 1.15)
        var l = max(0, swell - 0.7) * 0.09 * near
        for (at, wide, power) in paths {
          let u = (x - at) / wide
          if u * u < 16 { l += power * (0.8 * exp(-u * u) + 0.24 * exp(-u * u * 0.22)) }
        }
        let clear = ease(4, 70, away(SIMD2(x, y), p.quiet)), r = rnd(k, id)
        var white: Float = 0
        if !trail.isEmpty, x >= 0, x < p.size.x, let at = trail[Int(x / Self.step)] {
          // Two arms that spread as it leaves them, and what's churned up between.
          let d = abs(y - at.y) / at.size * 3.4, arm = 0.1 + at.age * 0.3, edge = (d - arm) / (0.09 + at.age * 0.05)
          white = 1.5 * at.way * exp(-at.age * 0.5) * (0.85 * exp(-edge * edge) + (r > 0.35 ? 0.5 * exp(-(d / arm) * (d / arm) * 2) : 0))
        }
        let show = ease(0, 0.3, (0.3 + l * 0.75 + white * 0.9 + swell * 0.05 + s.rush * 0.1) * clear - r * 0.92 - sin(s.time * 1.3 + r * 40) * 0.05)
        if show < 0.04 { continue }
        let half = one * (0.44 * show + 0.22 * s.rush), tone = l + (rnd(k, id + 0.5) - 0.5) * 0.34 * min(1, l * 4), lift = swell * gap * 0.24
        let colour = white > 0.12 && white > l * 0.7 ? Self.pale : tone < 0.07 ? Self.deepest : tone < 0.24 ? Self.mid : tone < 0.46 ? Self.pale : Self.amber
        out.append(Mark(from: SIMD2(x - half, y + lift), to: SIMD2(x + half, y + lift), thick: thick, faded(colour, min(1, near * 1.05 + 0.08))))
      }
    }
  }
}
