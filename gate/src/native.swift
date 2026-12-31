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

  // MOVES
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

  // SHADES
}

/// How round things are, before a theme says otherwise.
nonisolated enum Corner {
  // CORNERS
}
