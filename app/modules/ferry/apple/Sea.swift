import ExactAppModules
import MetalKit

/// The first time Ferry opens: a lamp warms up, you come aboard, and your covers sail in. It's site/first, on a phone.
/// The words and buttons are in first.contract. This only says what's where, and nothing waits for it.
/// How it looks is in Swell.swift.
final class Sea: LocalFerry_FirstSea {
  private let water = Water(frame: .zero)
  override var view: ExactNativeView { water }
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    water.ready = { [weak self] in try? self?.emitReady("") }
  }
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
nonisolated struct Crew {
  var way: Float = 0, alpha: Float = 0
  var landed = false
}
/// Everything that moves.
nonisolated struct Scene {
  var time: Float = 0, trip: Float = 0
  var warm: Float = 0, body: Float = 0, spread: Float = 0
  /// How fast your boat is going, and how far it's been, counted in grains of water.
  var way: Float = 0, run: Float = 0
  /// How much of the bottom of a tall screen the words need.
  var low: Float = 250
  /// How far down the water your boat is, and how big.
  var deep: Float = 0.5, size: Float = 1.9
  var crew = [Crew](repeating: Crew(), count: Light.covers)
}
nonisolated struct Boat {
  var at: SIMD2<Float>, size: Float, tilt: Float = 0, alpha: Float = 1, own: Float = 0
  /// How light its paint is, and its lamp.
  var body: Float = 0.92, bulb: Float = 1
  /// How fast it's going, and how much of its side you can see.
  var way: Float = 0, turn: Float = 1
  /// There's no water yet, so nothing hides the bottom of it.
  var dry = false
  var lamp: SIMD2<Float> { at + SIMD2(15, -34) / 64 * size }
}

/// `Board` is the part that's different on a phone and a Mac.
final class Water: Board, MTKViewDelegate {
  private(set) var light: Light?
  /// The words can come now.
  var ready: () -> Void = {}
  /// The first time on a Mac, your ferry sails in from your desktop.
  var voyage: Voyage?
  private var greeted = false
  var s = Scene()
  private var moves: [Move] = []
  private var step = ""
  private var wide = false
  private var words = CGRect.zero
  private var names: [String] = []
  var covers: [MTLTexture?] = []
  private let pages = Pages()
  private var last: CFTimeInterval = 0
  /// How long nothing has happened.
  private var idle: Float = 0
  /// Where your boat has just been, newest last. Its wake lies there.
  private var log: [(at: Float, run: Float, way: Float)] = []
  private var clock: Float = 0

  override init(frame: CGRect) {
    super.init(frame: frame)
    screen.sampleCount = 4
    screen.colorPixelFormat = .bgra8Unorm
    screen.isPaused = true
    screen.enableSetNeedsDisplay = false
    screen.delegate = self
    light = Light(samples: 4, colour: .bgra8Unorm)
    screen.device = light?.chip
  }
  required init?(coder: NSCoder) { nil }

  override func laid() { if calm { still() } }
  override func moved() { if window == nil { rest() } else { wake() } }
  func rest() { screen.isPaused = true }
  private func wake() {
    guard window != nil else { return }
    if step == "hello", !greeted {
      greeted = true
      if calm || light == nil || !embark() { catchLight() }
    }
    guard light != nil else { return }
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
    idle = 0
    if step != "hello", let v = voyage, v.left == nil { voyage?.left = v.t }
    switch step {
    case "bring":
      // You're under way. The bow lifts, the sea runs past and a wake opens behind, then it all settles.
      settle()
      knock(1)
      move(\.low, 400, 0.9, .both)
      move(\.way, 1, 2.2, .both)
      move(\.way, 0, 4.4, .both, late: 2.8, add: true)
    case "arrive":
      settle()
      move(\.low, 250, 0.9, .both)
      move(\.way, 0, 1.2)
      move(\.deep, 0.6, 2.6, .both)
      move(\.size, 1.05, 2.6, .both)
      for i in names.indices { sail(i, late: Float(i) * 0.22) }
    default: break
    }
    wake()
  }
  /// An old bulb catching, and then the sea.
  func catchLight() {
    var late: Float = 0.2
    for (goal, long) in [(0.75, 0.09), (0.1, 0.07), (0.5, 0.05), (0.06, 0.28), (0.9, 0.12), (0.55, 0.16), (1, 0.7)] as [(Float, Float)] {
      move(\.warm, goal, long, late: late, add: true)
      late += long
    }
    move(\.body, 1, 1.1, .both, late: late)
    move(\.spread, 1, 2.6, .both, late: late)
    Task { ready() }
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
      guard let small = await pages.small(name),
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
    tick()
    // Water at half speed beside anything at full speed looks like it's stuttering, so it only rests once you've left it alone.
    idle += dt
    view.preferredFramesPerSecond = idle < 30 ? 60 : 30
    guard bounds.width > 0, bounds.height > 0 else { return }
    // Nothing in the window can be seen until its light has nearly reached the edges.
    if let voyage, voyage.t < 7 { return }
    let p = place(), ours = ours(p), company = company(p), crew = names.indices.map { pose($0, p) }
    let air = Air(
      size: p.size, lamp: ours.lamp, quiet: p.quiet, time: s.time, horizon: p.horizon, spread: s.spread, warm: s.warm, reach: ours.size * (2.6 + s.way * 0.9))
    var front: [Mark] = []
    shine(ours, &front)
    let all = crew.enumerated().map { (i: $0.offset, boat: $0.element) } + (company + [ours]).map { (i: -1, boat: $0) }
    for (i, boat) in all.sorted(by: { $0.boat.at.y < $1.boat.at.y }) where boat.alpha > 0.01 { draw(boat, cover: i, &front) }
    var behind = s.spread > 0 ? stars(p) : []
    if s.spread > 0 {
      water(ours, crew + company, wake(p), p, &behind)
      for (i, boat) in all { mirror(boat, cover: i, &behind) }
    }
    light?.draw(in: view, air, behind: behind, front: front, covers: covers)
  }
  /// Everything that comes from when it set out.
  func tick() {
    guard var v = voyage else { return }
    // Skipping lands past the end in one step, and the lamp still has to be fully lit when it does.
    let was = v.sailing
    v.t = Float(CACurrentMediaTime() - v.began)
    voyage = v
    if was { (s.time, s.trip, s.warm, s.body, s.spread) = (v.t, v.t * 0.2, v.warm, v.body, 1) }
    if let left = v.left, v.t > max(Voyage.over, left + 4.5) { voyage = nil }
  }
  private func rest(_ p: Place) -> Boat {
    Boat(at: SIMD2(p.middle, deep(s.deep, p)), size: p.unit * s.size, body: s.body, bulb: s.warm, way: s.way, dry: s.spread == 0)
  }
  func ours(_ p: Place) -> Boat {
    var b = rest(p)
    if let voyage, voyage.sailing { b = voyage.steer(b, horizon: p.horizon) }
    b.at.x += ahead(p)
    return b
  }
  /// It pulls a little ahead of you as it gathers speed.
  func ahead(_ p: Place) -> Float { s.way * p.unit * 0.15 }
  /// How far the sea has run past, at one distance. Close water goes by faster than far water.
  private func past(_ y: Float, _ p: Place, since: Float = 0) -> Float { (s.run - since) * grain(y - p.horizon) }
  func company(_ p: Place) -> [Boat] {
    voyage?.company(middle: p.middle, wide: p.across, horizon: p.horizon, unit: p.unit).filter { $0.alpha > 0.01 }.map {
      var b = $0
      b.at.x -= past(b.at.y, p)
      return b
    } ?? []
  }
  /// Where your boat was, a tenth of a second at a time.
  func wake(_ p: Place) -> [Boat] {
    let came = voyage.map { $0.sailing && $0.t < Voyage.rest + 4 } ?? false
    guard came || log.contains(where: { $0.way > 0.01 }) else { return [] }
    let goal = rest(p)
    var n = log.count - 1
    return (0..<46).map { i in
      let ago = Float(i) * 0.1
      while n > 0, log[n].at > clock - ago { n -= 1 }
      let then = n < 0 ? (at: 0, run: s.run, way: s.way) : log[n]
      var still = goal
      still.way = then.way
      var b = came ? voyage?.steer(still, horizon: p.horizon, ago: ago) ?? still : still
      b.at.x += then.way * p.unit * 0.15 - past(b.at.y, p, since: then.run)
      return b
    }
  }
  private func advance(_ dt: Float) {
    s.time += dt
    s.trip += dt * 0.2
    for i in moves.indices {
      moves[i].spent += dt
      let m = moves[i]
      guard m.spent >= m.late else { continue }
      let from = m.from ?? s[keyPath: m.what]
      moves[i].from = from
      s[keyPath: m.what] = from + (m.to - from) * m.at(min(1, (m.spent - m.late) / m.long))
    }
    moves.removeAll { $0.spent >= $0.late + $0.long }
    clock += dt
    s.run += dt * s.way * 11
    log.append((clock, s.run, s.way))
    log.removeAll { $0.at < clock - 5 }
    // A small knock as each one comes alongside.
    for i in s.crew.indices where !s.crew[i].landed && s.crew[i].way > 0.92 {
      s.crew[i].landed = true
      if !calm { knock(0.45) }
    }
  }

  /* Where everything goes. The words and the sea each get their own part, and a fold runs between them. */
  struct Place {
    var size: SIMD2<Float>, quiet: SIMD4<Float>
    var middle: Float, across: Float, horizon: Float, floor: Float, unit: Float
  }
  func place() -> Place {
    let w = Float(bounds.width), h = Float(bounds.height), said = Float(words.width)
    // A Duo keeps its clock down one side. Both sides give way, so your boat stays in the middle.
    let side = Float(sides)
    let left: Float = wide ? said : 0, across = w - left - side * (wide ? 1 : 2), tall = wide ? h : h - said, top: Float = wide ? 0 : Float(safeAreaInsets.top) * 0.5
    // Only as much as the words really take, so the light on the water runs right down to them.
    let clear = wide ? 0 : max(h - said, h - s.low)
    return Place(
      size: SIMD2(w, h), quiet: wide ? SIMD4(24, h * 0.25, said - 24, h * 0.75) : SIMD4(16, clear, w - 16, h),
      middle: left + (w - left) / 2, across: across, horizon: top + (tall - top) * (wide ? 0.46 : 0.5), floor: tall * (wide ? 0.9 : 0.97),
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
}
