import ExactAppModules
import MetalKit
import UIKit

/// The first time Ferry opens: a lamp warms up, you come aboard, and your covers sail in. It's site/first, on a phone.
/// The words and buttons are in first.contract. This only draws, and nothing waits for it.
final class Sea: LocalFerry_FirstSea {
  private let water = Water(frame: .zero)
  override var view: ExactNativeView { water }
  override func update(_ props: Props) {
    water.show(props.step, covers: props.covers.split(separator: " ").map(String.init), base: props.base, wide: props.wide, words: props.words)
  }
  override func destroy() { water.rest() }
}

/// Moves one number to where it should be.
private nonisolated struct Move {
  enum Curve { case out, both, glide }
  let what: WritableKeyPath<Scene, Float>
  var from: Float?
  let to: Float, long: Float, curve: Curve
  var late: Float
  var spent: Float = 0

  func at(_ part: Float) -> Float {
    switch curve {
    case .out: 1 - pow(1 - part, 3)
    case .both: part * part * (3 - 2 * part)
    case .glide: 1 - pow(1 - part, 1.8)
    }
  }
}
/// A ferry that's bringing a cover in.
private nonisolated struct Crew {
  var way: Float = 0, alpha: Float = 0
  var landed = false
}
/// Everything that moves.
private nonisolated struct Scene {
  var time: Float = 0, trip: Float = 0, flow: Float = 0
  var warm: Float = 0, body: Float = 0, spread: Float = 0, rush: Float = 0
  var hop: Float = 0, tilt: Float = 0
  /// How far down the water your boat is, and how big.
  var deep: Float = 0.5, size: Float = 1.9
  var crew = [Crew](repeating: Crew(), count: Light.covers)
}
private nonisolated struct Boat {
  var at: SIMD2<Float>, size: Float, tilt: Float = 0, alpha: Float = 1, own: Float = 0, hop: Float = 0
  var lamp: SIMD2<Float> { at + SIMD2(15, -34) / 64 * size }
}

private final class Water: ExactNativeView, MTKViewDelegate {
  private let screen = MTKView()
  private var light: Light?
  private var s = Scene()
  private var moves: [Move] = []
  private var step = ""
  private var wide = false
  private var words = CGRect.zero
  private var names: [String] = []
  private var covers: [MTLTexture?] = []
  private let pages = Pages()
  private var last: CFTimeInterval = 0
  private let bump = UIImpactFeedbackGenerator(style: .soft)
  private var calm: Bool { UIAccessibility.isReduceMotionEnabled }

  override init(frame: CGRect) {
    super.init(frame: frame)
    backgroundColor = UIColor(red: 0.024, green: 0.051, blue: 0.059, alpha: 1)
    isUserInteractionEnabled = false
    isAccessibilityElement = false
    screen.sampleCount = 4
    screen.colorPixelFormat = .bgra8Unorm
    screen.isPaused = true
    screen.enableSetNeedsDisplay = false
    screen.delegate = self
    addSubview(screen)
    light = Light(samples: 4, colour: .bgra8Unorm)
    screen.device = light?.chip
  }
  required init?(coder: NSCoder) { nil }

  override func layoutSubviews() {
    super.layoutSubviews()
    screen.frame = bounds
    if calm { still() }
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    if window == nil { rest() } else { wake() }
  }
  func rest() { screen.isPaused = true }
  private func wake() {
    guard light != nil, window != nil else { return }
    if calm { return still() }
    last = 0
    screen.isPaused = false
  }
  /// One picture, for somebody who's asked for less movement.
  private func still() {
    screen.isPaused = true
    if bounds.width > 0 { screen.draw() }
  }

  func show(_ step: String, covers: [String], base: String, wide: Bool, words: Double) {
    (self.wide, pages.base) = (wide, base)
    // The words take the bottom on a tall screen, and the left on a wide one.
    self.words = CGRect(x: 0, y: 0, width: words, height: words)
    for name in covers where !names.contains(name) && names.count < Light.covers { bring(name) }
    if step != self.step {
      self.step = step
      begin()
    }
    if calm { still() }
  }

  /* What happens at each step. */
  private func begin() {
    switch step {
    case "hello":
      // An old bulb catching.
      var late: Float = 0.2
      for (goal, long) in [(0.75, 0.09), (0.1, 0.07), (0.5, 0.05), (0.06, 0.28), (0.9, 0.12), (0.55, 0.16), (1, 0.7)] as [(Float, Float)] {
        move(\.warm, goal, long, late: late, add: true)
        late += long
      }
      move(\.body, 1, 1.1, .both, late: late)
      move(\.spread, 1, 2.6, .both, late: late)
    case "bring":
      // The lamp swells, the boat lifts, and speed builds and fades as one long breath.
      settle()
      bump.impactOccurred()
      move(\.hop, 0.3, 1.3, .both)
      move(\.hop, 0, 2, .both, late: 1.3, add: true)
      move(\.tilt, -0.035, 1.1, .both)
      move(\.tilt, 0, 2.2, .both, late: 1.1, add: true)
      move(\.rush, 1, 1.5, .both)
      move(\.rush, 0, 2.4, .both, late: 1.5, add: true)
    case "arrive":
      settle()
      move(\.deep, 0.6, 1, .both)
      move(\.size, 1.05, 1, .both)
      for i in names.indices { sail(i, late: Float(i) * 0.22) }
    default: break
    }
    wake()
  }
  private func settle() { for key in [\Scene.warm, \.body, \.spread] { move(key, 1, 0.6) } }
  private func move(_ what: WritableKeyPath<Scene, Float>, _ to: Float, _ long: Float, _ curve: Move.Curve = .out, late: Float = 0, add: Bool = false) {
    if !add { moves.removeAll { $0.what == what } }
    if calm { s[keyPath: what] = to } else { moves.append(Move(what: what, to: to, long: long, curve: curve, late: late)) }
  }
  private func sail(_ i: Int, late: Float = 0) {
    move(\.crew[i].way, 1, 4.6, .glide, late: late)
    move(\.crew[i].alpha, 1, 1.1, .both, late: late)
  }
  /// One more cover. It may turn up while the others are already on their way.
  private func bring(_ name: String) {
    let i = names.count
    names.append(name)
    covers.append(nil)
    if step == "arrive" {
      sail(i)
      wake()
    }
    guard let chip = light?.chip else { return }
    Task { [weak self, pages] in
      guard let image = await pages.get(name), let small = await image.byPreparingThumbnail(ofSize: CGSize(width: 240, height: 360))?.cgImage,
        let texture = try? await MTKTextureLoader(device: chip).newTexture(cgImage: small, options: [.SRGB: false]), let self
      else { return }
      self.covers[i] = texture
      if self.calm { self.still() }
    }
  }

  /* One picture. */
  func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}
  func draw(in view: MTKView) {
    let now = CACurrentMediaTime(), dt = last == 0 ? 0 : Float(min(now - last, 0.05))
    last = now
    advance(dt)
    // It's quick while something's happening, and easy on the battery while it waits for you.
    view.preferredFramesPerSecond = moves.isEmpty ? 30 : 60
    guard bounds.width > 0, bounds.height > 0 else { return }
    let p = place(), ours = Boat(at: SIMD2(p.middle, deep(s.deep, p)), size: p.unit * s.size, tilt: s.tilt, hop: s.hop)
    let crew = names.indices.map { pose($0, p) }
    let air = Air(
      size: p.size, lamp: ours.lamp, quiet: p.quiet, time: s.time, horizon: p.horizon, spread: s.spread, warm: s.warm, reach: ours.size * (2.6 + s.rush * 3))
    var front: [Mark] = []
    shine(ours, &front)
    streams(ours, p, &front)
    let all = crew.enumerated().map { (i: $0.offset, boat: $0.element) } + [(i: -1, boat: ours)]
    for (i, boat) in all.sorted(by: { $0.boat.at.y < $1.boat.at.y }) where boat.alpha > 0.01 { draw(boat, cover: i, &front) }
    var behind = s.spread > 0 ? stars(p) : []
    if s.spread > 0 { water(ours, crew, p, &behind) }
    light?.draw(in: view, air, behind: behind, front: front, covers: covers)
  }
  private func advance(_ dt: Float) {
    s.time += dt
    s.flow += dt * s.rush * 0.5
    s.trip += dt * (0.2 + s.rush * 15)
    for i in moves.indices {
      moves[i].spent += dt
      let m = moves[i]
      guard m.spent >= m.late else { continue }
      let from = m.from ?? s[keyPath: m.what]
      moves[i].from = from
      s[keyPath: m.what] = from + (m.to - from) * m.at(min(1, (m.spent - m.late) / m.long))
    }
    moves.removeAll { $0.spent >= $0.late + $0.long }
    // A small knock as each one comes alongside.
    for i in s.crew.indices where !s.crew[i].landed && s.crew[i].way > 0.92 {
      s.crew[i].landed = true
      if !calm { bump.impactOccurred(intensity: 0.45) }
    }
  }

  /* Where everything goes. The words and the sea each get their own part, and a fold runs between them. */
  private struct Place {
    var size: SIMD2<Float>, quiet: SIMD4<Float>
    var middle: Float, across: Float, horizon: Float, floor: Float, unit: Float
  }
  private func place() -> Place {
    let w = Float(bounds.width), h = Float(bounds.height), said = Float(words.width)
    let left: Float = wide ? said : 0, across = w - left, tall = wide ? h : h - said, top: Float = wide ? 0 : Float(safeAreaInsets.top) * 0.5
    // Only as much as the words really take, so the light on the water runs right down to them.
    let clear = wide ? 0 : max(h - said, h - (step == "bring" ? 400 : 250))
    return Place(
      size: SIMD2(w, h), quiet: wide ? SIMD4(24, h * 0.25, said - 24, h * 0.75) : SIMD4(16, clear, w - 16, h),
      middle: left + across / 2, across: across, horizon: top + (tall - top) * (wide ? 0.46 : 0.5), floor: tall * (wide ? 0.9 : 0.97),
      unit: min(across / 4.6, tall / (wide ? 5 : 3.9), 150))
  }
  private func deep(_ part: Float, _ p: Place) -> Float { p.horizon + (p.floor - p.horizon) * part }
  private static let slots: [(Float, Float, Float)] = [
    (-0.36, 0.16, 0.62), (0.36, 0.16, 0.62), (-0.13, 0.1, 0.56), (0.13, 0.12, 0.56), (-0.4, 0.5, 0.82), (0.4, 0.5, 0.82),
    (-0.21, 0.42, 0.76), (0.21, 0.42, 0.76), (-0.4, 0.95, 1), (0.4, 0.95, 1), (-0.175, 0.99, 1), (0.175, 0.99, 1),
  ]
  /// Where a boat is on its way in. Its distance shrinks steadily, so it glides to a stop the way a real one would.
  private func pose(_ i: Int, _ p: Place) -> Boat {
    let (across, down, big) = Self.slots[i], far: Float = 4.5
    let near = 1 / (far + (1 - far) * s.crew[i].way), k = (near - 1 / far) / (1 - 1 / far)
    let goal = SIMD2(p.middle + p.across * across, deep(down, p)), from = p.middle + p.across * across * 0.55
    // The ones in the middle swing wide, so they go round your boat.
    let turn = sin(k * .pi) * (across < 0 ? -1 : 1), round = max(0, 0.4 - abs(across)) * 0.5
    return Boat(
      at: SIMD2(from + (goal.x - from) * k + turn * p.across * round, p.horizon + (goal.y - p.horizon) * near), size: p.unit * big * 0.92 * near, tilt: turn * 0.035,
      alpha: s.crew[i].alpha, own: Float(i) * 2.4)
  }

  /* The things in it. */
  private static let ink = SIMD4<Float>(0.043, 0.086, 0.098, 1), deepest = SIMD4<Float>(0.106, 0.184, 0.204, 1), mid = SIMD4<Float>(0.29, 0.431, 0.455, 1)
  private static let pale = SIMD4<Float>(0.933, 0.949, 0.949, 1), amber = SIMD4<Float>(1, 0.784, 0.271, 1), wood = SIMD4<Float>(0.125, 0.208, 0.224, 1)
  private func rnd(_ a: Float, _ b: Float = 0) -> Float {
    let x = sin(Double(a) * 127.1 + Double(b) * 311.7) * 43758.5453
    return Float(x - x.rounded(.down))
  }
  private func ease(_ a: Float, _ b: Float, _ x: Float) -> Float {
    let t = max(0, min(1, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)
  }
  private func faded(_ colour: SIMD4<Float>, _ alpha: Float) -> SIMD4<Float> { SIMD4(colour.x, colour.y, colour.z, colour.w * alpha) }
  /// How far a place is from the words.
  private func away(_ at: SIMD2<Float>, _ q: SIMD4<Float>) -> Float { hypot(max(q.x - at.x, at.x - q.z, 0), max(q.y - at.y, at.y - q.w, 0)) }

  /// The logo as a boat. With a cover, it carries that instead of its cargo.
  private func draw(_ b: Boat, cover: Int, _ out: inout [Mark]) {
    let k = b.size / 64, lean = sin(s.time * 0.55 + b.own * 2) * 0.018 + b.tilt, (up, over) = (sin(lean), cos(lean))
    let sits = b.at + SIMD2(0, sin(s.time * 0.8 + b.own) * 1.4 * k - b.hop * 22 * k)
    func at(_ x: Float, _ y: Float) -> SIMD2<Float> {
      let p = SIMD2(x - 32, y - 54) * k
      return sits + SIMD2(p.x * over - p.y * up, p.x * up + p.y * over)
    }
    let alpha = b.alpha * (cover < 0 ? min(1, s.body * 4) : 1), body = faded(simd_mix(Self.wood, Self.pale, SIMD4(repeating: cover < 0 ? s.body : 0.92)), alpha)
    if cover >= 0 {
      let ready = covers.indices.contains(cover) && covers[cover] != nil
      out.append(Mark([at(14, -17), at(50, -17), at(14, 37), at(50, 37)], ready ? SIMD4(1, 1, 1, alpha) : faded(Self.wood, alpha), ready ? .cover : .flat, cover: cover))
    } else {
      out.append(Mark([at(10, 6), at(36, 6), at(10, 34), at(31.5, 34)], body))
      out.append(Mark([at(42, 6), at(54, 6), at(37.5, 34), at(54, 34)], simd_mix(Self.wood, Self.amber, SIMD4(repeating: s.warm))))
    }
    out.append(Mark([at(3, 40), at(61, 40), at(13, 58), at(51, 58)], body))
  }
  private func shine(_ b: Boat, _ out: inout [Mark]) {
    let wide = b.size * (2.1 + s.rush * 1.5)
    out.append(Mark(glow: b.lamp, SIMD2(wide, wide), faded(Self.amber, 0.27 * s.warm), middle: 0.33))
    out.append(Mark(glow: b.lamp, SIMD2(b.size * 0.5, b.size * 0.6), faded(Self.amber, 0.4 * s.warm), middle: 0.4))
    out.append(Mark(glow: SIMD2(b.lamp.x, b.at.y + b.size * 1.1), SIMD2(b.size * 0.9, b.size * 1.15), faded(Self.amber, 0.15 * s.warm * s.spread), middle: 0.6))
  }
  private func stars(_ p: Place) -> [Mark] {
    (0..<46).compactMap { n in
      let i = Float(n), at = SIMD2(rnd(i, 1) * p.size.x, rnd(i, 2) * (p.horizon - 40)), r = 0.7 + rnd(i, 4) * 0.9
      return rnd(i, 3) > s.spread || away(at, p.quiet) < 20 ? nil : Mark(from: at, to: at + SIMD2(0.01, 0), thick: r * 2, Self.mid)
    }
  }
  /// Streams of light, rushing out of the lamp as you set off.
  private func streams(_ b: Boat, _ p: Place, _ out: inout [Mark]) {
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
  /// The sea is grains of light, in rows that spread out as they come closer. How bright a place is decides how many show
  /// there, like the dots in a printed picture.
  private func water(_ ours: Boat, _ crew: [Boat], _ p: Place, _ out: inout [Mark]) {
    let a: Float = 80, q: Float = 36, (w, h) = (p.size.x, p.size.y), rows = q * log(1 + (h - p.horizon) / a)
    let base = s.trip.rounded(.down), part = s.trip - base, far = simd_length(p.size) * s.spread
    let lamps = [(ours.lamp.x, ours.at.y, ours.size, s.warm * 1.1)] + crew.map { ($0.at.x + $0.size * 0.1, $0.at.y, $0.size, $0.alpha * 0.5) }
    for n in 0...Int(rows + 1) {
      let z = a * (exp((Float(n) + part) / q) - 1), y = p.horizon + z
      if y > h + 4 { break }
      let id = Float(n) - base, gap = (z + a) / q, one = gap * 2.7, drift = (rnd(id, 4) + s.time * 0.012 * (rnd(id, 5) - 0.3)) * 8
      let lift = sin(s.time * 0.5 + id * 0.6) * gap * 0.16, thick = max(gap * 0.17, 0.9)
      // Each lamp lays a narrow path of light that widens towards you.
      let paths = lamps.compactMap { x, top, size, power -> (Float, Float, Float)? in
        let v = (y - top) / size
        return v > -0.1 ? (x, size * (0.2 + 0.17 * max(v, 0)), power * exp(-v * v * 0.34)) : nil
      }
      var k = (-ours.at.x / one - drift).rounded(.down) - 1
      while true {
        k += 1
        let x = ours.at.x + (k + 0.5 + drift) * one
        if x - one > w { break }
        let from = hypot(x - ours.at.x, (y - ours.at.y) * 1.6)
        if from > far { continue }
        var l: Float = s.spread < 1 ? ease(0.16, 0, (far - from) / max(far, 1)) * 0.4 : 0
        for (at, wide, power) in paths {
          let u = (x - at) / wide
          if u * u < 16 { l += power * (0.8 * exp(-u * u) + 0.24 * exp(-u * u * 0.22)) }
        }
        let clear = ease(4, 70, away(SIMD2(x, y), p.quiet)), r = rnd(k, id)
        let show = ease(0, 0.3, (0.3 + l * 0.75 + s.rush * 0.1) * clear - r * 0.92 - sin(s.time * 1.3 + r * 40) * 0.05)
        if show < 0.04 { continue }
        let half = one * (0.44 * show + 0.22 * s.rush), tone = l + (rnd(k, id + 0.5) - 0.5) * 0.34 * min(1, l * 4)
        let colour = tone < 0.07 ? Self.deepest : tone < 0.24 ? Self.mid : tone < 0.46 ? Self.pale : Self.amber
        out.append(Mark(from: SIMD2(x - half, y + lift), to: SIMD2(x + half, y + lift), thick: thick, colour))
      }
    }
  }
}
