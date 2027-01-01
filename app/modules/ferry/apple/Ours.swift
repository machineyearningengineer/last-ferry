// Made from brand/look.json by `cargo gate make`. Don't edit it here.
import QuartzCore
import simd

/// The ways something moves. Each means one thing. `DESIGN.md` says which.
nonisolated struct Move: Sendable {
  let time: Double, a: Float, b: Float, c: Float, d: Float
  var curve: CAMediaTimingFunction { CAMediaTimingFunction(controlPoints: a, b, c, d) }
  /// How far along it is, for things drawn one frame at a time. `part` is how much of the time has gone.
  func at(_ part: Float) -> Float {
    if part <= 0 || part >= 1 { return min(max(part, 0), 1) }
    func along(_ t: Float, _ p: Float, _ q: Float) -> Float { 3 * (1 - t) * (1 - t) * t * p + 3 * (1 - t) * t * t * q + t * t * t }
    var low: Float = 0, high: Float = 1
    for _ in 0..<20 {
      let half = (low + high) / 2
      if along(half, a, c) < part { low = half } else { high = half }
    }
    return along((low + high) / 2, b, d)
  }

  /// It’s leaving. A moment to get going, and then it’s gone. Quicker than arriving, because you’ve finished with it.
  static let cast = Move(time: 0.2, a: 0.5, b: 0, c: 0.9, d: 0.55)
  /// It’s the same thing, somewhere else. It sets off, crosses and comes to rest. Everything it moves aside goes with it.
  static let cross = Move(time: 0.24, a: 0.45, b: 0, c: 0.1, d: 1)
  /// It’s arriving. Way on at once, engines cut early, and a long drift in. It never stops dead.
  static let dock = Move(time: 0.24, a: 0.2, b: 0.7, c: 0.1, d: 1)
  /// You touched it. It gives under your finger, and is back at once.
  static let give = Move(time: 0.09, a: 0.2, b: 0.6, c: 0.35, d: 1)
  /// The sea has hold of it. Only for a boat, and the water under it. It gathers way and loses it as slowly. In a strip your scrolling is its clock.
  static let swell = Move(time: 2.6, a: 0.33, b: 0, c: 0.67, d: 1)
  /// There’s more of it now. It rises, slowly, and only when something came.
  static let tide = Move(time: 1, a: 0.4, b: 0, c: 0.3, d: 1)
}

/// The colours, for what's drawn natively. A screen's own come from the theme, as `look.ink`.
nonisolated struct Shade: Sendable {
  let light: UInt32, dark: UInt32
  func rgb(dark night: Bool = true) -> SIMD3<Float> {
    let one = night ? dark : light
    return SIMD3(Float(one >> 16 & 255), Float(one >> 8 & 255), Float(one & 255)) / 255
  }
  func cg(dark night: Bool = true) -> CGColor {
    let c = rgb(dark: night)
    return CGColor(srgbRed: CGFloat(c.x), green: CGFloat(c.y), blue: CGFloat(c.z), alpha: 1)
  }
  var paint: SIMD4<Float> { SIMD4(rgb(), 1) }
  /// The way a shader writes it.
  var metal: String { let c = rgb(); return "float3(\(c.x), \(c.y), \(c.z))" }

  /// Something’s wrong. Always with words.
  static let alarm = Shade(light: 0xB3341F, dark: 0xFF9B87)
  /// The page behind everything. Paper by day, the sea by night.
  static let bg = Shade(light: 0xF2F0E8, dark: 0x0E1B1E)
  /// Words, lines and stops.
  static let ink = Shade(light: 0x0E1B1E, dark: 0xE9EEED)
  /// Now, or the one main button.
  static let lamp = Shade(light: 0xFFC845, dark: 0xFFC845)
  /// Words that matter less, on the night.
  static let mist = Shade(light: 0xA6B6B9, dark: 0xA6B6B9)
  /// Controls that float over somebody’s pictures.
  static let night = Shade(light: 0x0E1B1E, dark: 0x0E1B1E)
  /// Words on the lamp.
  static let on = Shade(light: 0x0E1B1E, dark: 0x0E1B1E)
  /// Words on the night.
  static let pale = Shade(light: 0xEEF2F2, dark: 0xEEF2F2)
  /// Something lifted off the page.
  static let panel = Shade(light: 0xFBFAF6, dark: 0x17282C)
  /// Thin lines, and edges you don’t need to notice.
  static let rule = Shade(light: 0xD3CFC1, dark: 0x34494F)
  /// Words that matter less.
  static let sub = Shade(light: 0x525C5A, dark: 0xA6B6B9)
  /// Where a page is about to be.
  static let blank = Shade(light: 0xEBEBEB, dark: 0x1F1F1F)
  /// The night before anything is lit, and what’s behind the sea.
  static let deep = Shade(light: 0x060D0F, dark: 0x060D0F)
  /// Night over your own desktop.
  static let dusk = Shade(light: 0x04090B, dark: 0x04090B)
  /// The edges of all the pages under it.
  static let edge = Shade(light: 0xDBD6C9, dark: 0xDBD6C9)
  /// The edge of the lamp’s light.
  static let ember = Shade(light: 0xFF801E, dark: 0xFF801E)
  /// The number of a page that isn’t here yet.
  static let faint = Shade(light: 0x666666, dark: 0x999999)
  /// Things the lamp doesn’t reach.
  static let far = Shade(light: 0x33535A, dark: 0x33535A)
  /// The middle of the lamp’s light.
  static let flame = Shade(light: 0xFFB240, dark: 0xFFB240)
  /// The top of a wave, and the line where the sky starts.
  static let foam = Shade(light: 0x4A6E74, dark: 0x4A6E74)
  /// Mist with the lamp in it.
  static let glow = Shade(light: 0xFFBE50, dark: 0xFFBE50)
  /// A boat with no light on it.
  static let hull = Shade(light: 0x203539, dark: 0x203539)
  /// Paper with nothing printed on it.
  static let paper = Shade(light: 0xF2F0E8, dark: 0xF2F0E8)
  /// Mist, near.
  static let teal = Shade(light: 0x21575F, dark: 0x21575F)
  /// Between two waves.
  static let trough = Shade(light: 0x1B2F34, dark: 0x1B2F34)
  /// A cover whose colour can’t be worked out.
  static let unknown = Shade(light: 0x808080, dark: 0x808080)
  /// Mist, further off.
  static let violet = Shade(light: 0x4A5078, dark: 0x4A5078)
  /// Something right beside the lamp.
  static let warm = Shade(light: 0xFFE2A0, dark: 0xFFE2A0)
  /// The sea at night.
  static let water = Shade(light: 0x0B1619, dark: 0x0B1619)
}

/// How round things are, before a theme says otherwise.
nonisolated enum Corner {
  static let card: CGFloat = 16
  static let cover: CGFloat = 6
  static let pill: CGFloat = 99
}
