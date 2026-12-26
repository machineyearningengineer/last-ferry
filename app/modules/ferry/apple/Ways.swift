import CoreImage
import CoreText
import ExactAppModules
import QuartzCore

#if os(macOS)
  import AppKit
  typealias Hue = NSColor
  typealias Face = NSFont
#else
  import UIKit
  typealias Hue = UIColor
  typealias Face = UIFont
#endif

/// The theme's colours arrive as they're written: `#rrggbb`, or `light-dark(#rrggbb, #rrggbb)`.
enum Paint {
  static func read(_ said: String, dark: Bool) -> CGColor {
    let found = said.split(separator: "#").dropFirst().compactMap { UInt32($0.prefix(6), radix: 16) }
    // Before the engine has answered there's only a name, so the device's own two do.
    guard let one = dark ? found.last : found.first else {
      let page = ["bg", "panel", "pale"].contains(said)
      return CGColor(gray: page == dark ? 0.1 : 0.9, alpha: 1)
    }
    return mix(CGFloat(one >> 16 & 255) / 255, CGFloat(one >> 8 & 255) / 255, CGFloat(one & 255) / 255)
  }
  static func mix(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat) -> CGColor { CGColor(srgbRed: r, green: g, blue: b, alpha: 1) }
  /// How light it looks to somebody, from 0 to 1.
  static func light(_ c: CGColor) -> CGFloat {
    let part = (c.components ?? [0, 0, 0]).prefix(3).map { $0 <= 0.04045 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4) }
    return part.count == 3 ? 0.2126 * part[0] + 0.7152 * part[1] + 0.0722 * part[2] : part.first ?? 0
  }
  static func apart(_ a: CGColor, _ b: CGColor) -> CGFloat {
    let (x, y) = (light(a), light(b))
    return (max(x, y) + 0.05) / (min(x, y) + 0.05)
  }
  /// One of our own pictures, which are only ever M, L, Q and Z.
  static func path(_ said: String, size: CGFloat) -> CGPath {
    let path = CGMutablePath(), scale = size / 24
    var bend: CGPoint?
    for step in said.split(separator: " ") {
      if step == "Z" { path.closeSubpath() }
      let far = step.drop { $0.isLetter }.split(separator: ",").compactMap { Double($0) }.map { CGFloat($0) * scale }
      guard far.count == 2 else { continue }
      let to = CGPoint(x: far[0], y: far[1])
      switch (step.first, bend) {
      case ("M", _): path.move(to: to)
      case ("L", _): path.addLine(to: to)
      case ("Q", _): bend = to
      case (_, let by?):
        path.addQuadCurve(to: to, control: by)
        bend = nil
      default: break
      }
    }
    return path
  }
}

/// Covers that are ready to draw. It keeps the ones you were just looking at, up to a limit, and forgets the rest.
@MainActor final class Prints {
  static let shared = Prints()
  final class Print {
    let image: CGImage
    /// The colour there's most of, not counting greys unless that's all there is.
    let dye: CGColor
    init(_ image: CGImage, _ dye: CGColor) { (self.image, self.dye) = (image, dye) }
  }
  private let kept = NSCache<NSString, Print>()
  init() { kept.totalCostLimit = 96 << 20 }

  private func name(_ from: String, _ most: Int) -> NSString { "\(most) \(from)" as NSString }
  func now(_ from: String, most: Int) -> Print? { kept.object(forKey: name(from, most)) }
  func get(_ from: String, most: Int) async -> Print? {
    if let it = now(from, most: most) { return it }
    guard let url = URL(string: from), let data = try? await URLSession.shared.data(from: url).0, !Task.isCancelled,
      let image = await unpack(data, most: most)
    else { return nil }
    let it = Print(image, await Task.detached { Self.dye(image) }.value)
    kept.setObject(it, forKey: name(from, most), cost: image.bytesPerRow * image.height)
    return it
  }
  nonisolated static func dye(_ image: CGImage) -> CGColor {
    let (w, h) = (24, 36)
    var dots = [UInt8](repeating: 0, count: w * h * 4)
    let drawn = dots.withUnsafeMutableBytes { raw -> Bool in
      guard let space = CGColorSpace(name: CGColorSpace.sRGB),
        let paper = CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
      else { return false }
      paper.interpolationQuality = .medium
      paper.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
      return true
    }
    guard drawn else { return CGColor(gray: 0.5, alpha: 1) }
    // Twelve families of colour, and one for greys. Greys count for less, so a white page with a red coat is red.
    var sums = [SIMD4<Double>](repeating: .zero, count: 13)
    for i in 0..<(w * h) {
      let (r, g, b) = (Double(dots[i * 4]) / 255, Double(dots[i * 4 + 1]) / 255, Double(dots[i * 4 + 2]) / 255)
      let top = max(r, g, b), low = min(r, g, b), far = top - low
      var hue = 0.0
      if far > 0 { hue = top == r ? (g - b) / far : top == g ? 2 + (b - r) / far : 4 + (r - g) / far }
      let grey = far < 0.12, weight = grey ? 0.25 : 0.3 + far
      sums[grey ? 12 : Int((hue * 2 + 12).rounded()) % 12] += SIMD4(r, g, b, 1) * weight
    }
    guard let most = sums.max(by: { $0.w < $1.w }), most.w > 0 else { return CGColor(gray: 0.5, alpha: 1) }
    return Paint.mix(most.x / most.w, most.y / most.w, most.z / most.w)
  }
}

/// One series, as Flow draws it. `part` is how much of its cover is here.
struct FlowCover: Equatable {
  var id = "", says = "", cover = "", part = 1.0, sending = false
}
struct FlowLook: Equatable {
  var base = "", bg = "", rule = "", ink = "", sub = "", night = "", lamp = "", lit = "", corner = ""
}

/// A layer that can be asked for a picture of itself. On a Mac a picture of a window leaves out whatever is turned in space.
final class Turned: CALayer {
  var flat: (@MainActor (CGContext) -> Void)?
  override func render(in paper: CGContext) {
    guard let flat, Thread.isMainThread else { return super.render(in: paper) }
    nonisolated(unsafe) let paper = paper
    MainActor.assumeIsolated { flat(paper) }
  }
}

/// Covers side by side. The middle one faces you, and the rest turn away on both sides. Where everything goes depends only
/// on `at`, so a finger, a wheel, a key and a slider all move it the same way.
@MainActor final class Reel {
  static let shape: CGFloat = 600 / 880
  let root = Turned()
  private(set) var all: [FlowCover] = []
  private var look = FlowLook()
  private var cards: [String: Card] = [:]
  private var dark = false
  /// What's in the middle, and how far it is to the next: 2.5 is halfway between the third and the fourth.
  var at: CGFloat = 0 { didSet { if at != oldValue { place() } } }
  /// Somebody has asked for less movement, so nothing turns.
  var calm = false { didSet { if calm != oldValue { place() } } }
  var bounds = CGRect.zero { didSet { if bounds != oldValue { place() } } }
  var scale: CGFloat = 2
  /// Everything has just been put somewhere.
  var placed: () -> Void = {}

  /// How big the middle one is.
  var size: CGSize {
    let tall = max(1, min(bounds.height - 24, 460, bounds.width * 0.62 / Self.shape))
    return CGSize(width: tall * Self.shape, height: tall)
  }
  /// How far a finger goes to bring the next one in.
  var step: CGFloat { max(1, size.width * 0.5) }
  var middle: Int { min(max(0, Int(at.rounded())), max(0, all.count - 1)) }

  func show(_ new: [FlowCover], _ look: FlowLook, dark: Bool) {
    if look != self.look || dark != self.dark {
      (self.look, self.dark) = (look, dark)
      cards.values.forEach { $0.layer.removeFromSuperlayer() }
      cards = [:]
    }
    all = new
    place()
  }

  /// Where the one that's `far` from the middle goes.
  private func pose(_ far: CGFloat) -> CATransform3D {
    let turn = min(1, max(-1, far)), wide = size.width
    if calm {
      var flat = CATransform3DMakeTranslation(turn * wide * 0.92 + (far - turn) * wide * 0.72, 0, 0)
      let small = 1 - abs(turn) * 0.3
      flat = CATransform3DScale(flat, small, small, 1)
      return flat
    }
    var eye = CATransform3DIdentity
    eye.m34 = -1 / (wide * 3.2)
    let x = turn * wide * 0.74 + (far - turn) * wide * 0.27
    // The eye looks straight at the middle, so a cover far to one side isn't stretched.
    let there = CATransform3DConcat(eye, CATransform3DMakeTranslation(x, 0, 0))
    return CATransform3DRotate(CATransform3DTranslate(there, 0, 0, -abs(turn) * wide * 0.42), -turn * .pi * 0.33, 0, 1, 0)
  }
  /// The left and right edge of the one that's `far` from the middle, as you see it.
  func edges(_ far: CGFloat) -> ClosedRange<CGFloat> {
    let t = pose(far), half = size.width / 2
    let seen = [-half, half].map { x in (t.m11 * x + t.m41) / (t.m14 * x + t.m44) }
    return bounds.midX + min(seen[0], seen[1])...bounds.midX + max(seen[0], seen[1])
  }
  func frame(_ i: Int) -> CGRect {
    let x = edges(CGFloat(i) - at), tall = size.height * (i == middle ? 1 : 0.8)
    return CGRect(x: x.lowerBound, y: bounds.midY - tall / 2, width: x.upperBound - x.lowerBound, height: tall)
  }
  /// Which one is under a finger. The nearest to the middle is in front.
  func hit(_ point: CGPoint) -> Int? {
    let near = shown.sorted { abs(CGFloat($0) - at) < abs(CGFloat($1) - at) }
    return near.first { frame($0).insetBy(dx: -2, dy: -8).contains(point) }
  }
  /// Only what you can see is drawn, and one more on each side.
  private var shown: Range<Int> {
    guard !all.isEmpty, size.width > 1 else { return 0..<0 }
    let side = max(0, bounds.width / 2 - size.width * 0.6) / (size.width * (calm ? 0.72 : 0.27)) + 2
    let low = max(0, Int((at - side).rounded(.down))), high = min(all.count, Int((at + side).rounded(.up)) + 1)
    return min(low, high)..<high
  }

  init() { root.flat = { [weak self] in self?.print(on: $0) } }
  /// The covers you can see, drawn flat but looking just as turned. A book is lifted off a picture of the shelf.
  private func print(on paper: CGContext) {
    let (wide, tall) = (size.width, size.height)
    for i in shown.sorted(by: { abs(CGFloat($0) - at) > abs(CGFloat($1) - at) }) {
      let far = CGFloat(i) - at, seen = edges(far), t = pose(far)
      guard seen.upperBound > 0, seen.lowerBound < bounds.maxX, let card = cards[all[i].id]?.layer,
        let small = CGContext(data: nil, width: Int(wide * scale), height: Int(tall * scale), bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue)
      else { continue }
      small.scaleBy(x: scale, y: scale)
      card.render(in: small)
      guard let image = small.makeImage() else { continue }
      func corner(_ x: CGFloat, _ y: CGFloat) -> CIVector {
        let deep = t.m14 * x + t.m44
        return CIVector(x: (bounds.midX + (t.m11 * x + t.m41) / deep) * scale, y: (bounds.midY + y * t.m22 / deep) * scale)
      }
      let turned = CIImage(cgImage: image).applyingFilter("CIPerspectiveTransform", parameters: [
        "inputTopLeft": corner(-wide / 2, tall / 2), "inputTopRight": corner(wide / 2, tall / 2),
        "inputBottomLeft": corner(-wide / 2, -tall / 2), "inputBottomRight": corner(wide / 2, -tall / 2),
      ])
      let room = turned.extent.integral
      guard let done = Self.lens.createCGImage(turned, from: room) else { continue }
      paper.draw(done, in: CGRect(x: room.minX / scale, y: room.minY / scale, width: room.width / scale, height: room.height / scale))
    }
  }
  private static let lens = CIContext()

  func place() {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    var gone = cards
    for i in shown {
      let it = all[i], far = CGFloat(i) - at
      gone[it.id] = nil
      let card = cards[it.id] ?? Card(look, dark: dark, scale: scale)
      if cards[it.id] == nil {
        cards[it.id] = card
        root.addSublayer(card.layer)
      }
      card.show(it, base: look.base, size: size, calm: calm)
      card.layer.position = CGPoint(x: bounds.midX, y: bounds.midY)
      card.layer.transform = pose(far)
      card.layer.zPosition = -abs(far)
      card.shade.opacity = Float(min(1, abs(far)) * 0.18 + min(1, max(0, abs(far) - 1) / 6) * 0.5)
    }
    for (id, card) in gone {
      card.close()
      cards[id] = nil
    }
    placed()
    CATransaction.commit()
  }
}

/// One cover. It fills from the bottom like the tide, the same as everywhere else.
@MainActor private final class Card {
  let layer = CALayer(), shade = CALayer()
  private let tide = CALayer(), art = CALayer(), rim = CAShapeLayer(), wave = CAShapeLayer(), lamp = CALayer()
  private var now = FlowCover(), size = CGSize.zero, load: Task<Void, Never>?
  private let round: CGFloat

  init(_ look: FlowLook, dark: Bool, scale: CGFloat) {
    func paint(_ said: String) -> CGColor { Paint.read(said, dark: dark) }
    round = CGFloat(Double(look.corner.replacingOccurrences(of: "px", with: "")) ?? 6)
    layer.allowsEdgeAntialiasing = true
    layer.backgroundColor = paint(look.bg)
    (layer.cornerRadius, shade.cornerRadius, tide.cornerRadius) = (round, round, round)
    tide.masksToBounds = true
    tide.backgroundColor = paint(look.rule)
    art.contentsGravity = .resizeAspectFill
    (art.minificationFilter, art.masksToBounds) = (.trilinear, true)
    (rim.fillColor, rim.strokeColor, rim.lineWidth, rim.lineDashPattern) = (nil, paint(look.sub), 2, [6, 4])
    (wave.fillColor, wave.strokeColor, wave.lineWidth, wave.lineDashPattern) = (nil, paint(look.ink), 2, [6, 4])
    shade.backgroundColor = paint(look.bg)
    lamp.backgroundColor = paint(look.night)
    (lamp.cornerRadius, lamp.bounds.size) = (13, CGSize(width: 26, height: 26))
    let light = CAShapeLayer()
    (light.path, light.fillColor, light.frame) = (Paint.path(look.lit, size: 16), paint(look.lamp), CGRect(x: 5, y: 5, width: 16, height: 16))
    light.contentsScale = scale
    lamp.addSublayer(light)
    tide.addSublayer(art)
    for one in [rim, tide, wave, shade, lamp] { layer.addSublayer(one) }
  }
  func close() {
    load?.cancel()
    layer.removeFromSuperlayer()
  }
  func show(_ it: FlowCover, base: String, size: CGSize, calm: Bool) {
    if it == now && size == self.size { return }
    let (old, grew) = (now, size != self.size)
    (now, self.size) = (it, size)
    layer.bounds.size = size
    shade.frame = CGRect(origin: .zero, size: size)
    lamp.position = CGPoint(x: size.width - 21, y: 21)
    lamp.isHidden = !it.sending
    let part = CGFloat(min(1, max(0, it.part))), whole = part >= 1, dry = size.height * (1 - part)
    // Only a page arriving moves it, and then it takes a second.
    let moves = !calm && !grew && old.id == it.id && old.part != it.part
    CATransaction.begin()
    CATransaction.setDisableActions(!moves)
    CATransaction.setAnimationDuration(1)
    CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeOut))
    tide.frame = CGRect(x: 0, y: dry, width: size.width, height: size.height - dry)
    art.frame = CGRect(x: 0, y: -dry, width: size.width, height: size.height)
    wave.frame = CGRect(x: 0, y: dry, width: size.width, height: 8)
    CATransaction.commit()
    (rim.isHidden, wave.isHidden) = (whole, whole || part <= 0)
    // Its top is only round once it's reached it.
    tide.maskedCorners = whole ? [.layerMinXMinYCorner, .layerMaxXMinYCorner, .layerMinXMaxYCorner, .layerMaxXMaxYCorner] : [.layerMinXMaxYCorner, .layerMaxXMaxYCorner]
    if !whole {
      rim.frame = CGRect(origin: .zero, size: size)
      rim.path = CGPath(roundedRect: rim.bounds.insetBy(dx: 1, dy: 1), cornerWidth: min(round, size.width / 2 - 1), cornerHeight: min(round, size.height / 2 - 1), transform: nil)
      let line = CGMutablePath()
      line.addLines(between: [CGPoint(x: 4, y: 1), CGPoint(x: size.width - 4, y: 1)])
      line.addLines(between: [CGPoint(x: 12, y: 7), CGPoint(x: size.width - 12, y: 7)])
      wave.path = line
    }
    guard old.cover != it.cover || art.contents == nil && load == nil else { return }
    load?.cancel()
    guard !it.cover.isEmpty else { return art.contents = nil }
    let from = "\(base)/f/\(it.cover)"
    if let ready = Prints.shared.now(from, most: 800) { return art.contents = ready.image }
    load = Task { [weak self] in
      // Somebody rushing past a thousand covers doesn't need any of them.
      try? await Task.sleep(for: .milliseconds(60))
      guard !Task.isCancelled, let ready = await Prints.shared.get(from, most: 800), !Task.isCancelled else { return }
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      self?.art.contents = ready.image
      CATransaction.commit()
    }
  }
}

/// Moves Flow to a place, and slows down as it gets there.
@MainActor final class Glide {
  private var from: CGFloat = 0, to: CGFloat = 0, start = 0.0
  private(set) var on = false
  func begin(_ from: CGFloat, _ to: CGFloat) { (self.from, self.to, start, on) = (from, to, CACurrentMediaTime(), true) }
  func stop() { on = false }
  var target: CGFloat? { on ? to : nil }
  /// Where it is now. It's `on` until it has arrived.
  func now() -> CGFloat {
    let part = min(1, (CACurrentMediaTime() - start) / 0.5)
    if part >= 1 { on = false }
    return part >= 1 ? to : from + (to - from) * CGFloat(1 - pow(1 - part, 3))
  }
}

/// How a spine looks. `part` is how much of it is here, and `more` is said after its name.
struct SpineLook: Equatable {
  var title = "", more = "", cover = "", part = 1.0, top = 0.0
  var ink = "", sub = "", rule = "", pale = "", night = "", font = "", corner = ""
}
/// The back of a book: its colour from its cover, a piece of the cover at the foot, and its name running down it.
@MainActor final class SpinePainter {
  private(set) var look = SpineLook()
  private var print: Prints.Print?
  private var load: Task<Void, Never>?
  var again: () -> Void = {}

  func show(_ new: SpineLook) {
    guard new != look else { return }
    let old = look.cover
    look = new
    if old != new.cover { fetch() }
    again()
  }
  func close() { load?.cancel() }
  private func fetch() {
    load?.cancel()
    print = nil
    let from = look.cover
    guard !from.isEmpty else { return }
    print = Prints.shared.now(from, most: 240)
    if print != nil { return }
    load = Task { [weak self] in
      let ready = await Prints.shared.get(from, most: 240)
      guard !Task.isCancelled, let self else { return }
      self.print = ready
      self.again()
    }
  }

  static func face(_ family: String, _ size: CGFloat, bold: Bool) -> Face {
    let weight: Face.Weight = bold ? .semibold : .regular, plain = Face.systemFont(ofSize: size, weight: weight)
    #if os(macOS)
      typealias Design = NSFontDescriptor.SystemDesign
    #else
      typealias Design = UIFontDescriptor.SystemDesign
    #endif
    let designs: [String: Design] = ["ui-serif": .serif, "serif": .serif, "ui-rounded": .rounded, "ui-monospace": .monospaced, "monospace": .monospaced]
    if let design = designs[family], let drawn = plain.fontDescriptor.withDesign(design) {
      #if os(macOS)
        return Face(descriptor: drawn, size: size) ?? plain
      #else
        return Face(descriptor: drawn, size: size)
      #endif
    }
    #if os(macOS)
      return NSFontManager.shared.font(withFamily: family, traits: [], weight: bold ? 8 : 5, size: size) ?? plain
    #else
      let named = UIFont(descriptor: UIFontDescriptor(fontAttributes: [.family: family, .traits: [UIFontDescriptor.TraitKey.weight: weight]]), size: size)
      return named.familyName == family ? named : plain
    #endif
  }

  /// Draws into a context whose top left is zero.
  func draw(in c: CGContext, size: CGSize, dark: Bool, words: CGFloat) {
    let rule = Paint.read(look.rule, dark: dark), sub = Paint.read(look.sub, dark: dark), page = Paint.read(look.ink, dark: dark)
    let round = min(4, CGFloat(Double(look.corner.replacingOccurrences(of: "px", with: "")) ?? 4))
    let whole = CGRect(origin: .zero, size: size).insetBy(dx: 1, dy: 0)
    let part = CGFloat(min(1, max(0, look.part))), dry = (size.height * (1 - part)).rounded()
    let shape = CGPath(roundedRect: whole, cornerWidth: min(round, whole.width / 2), cornerHeight: round, transform: nil)
    var (ground, ink) = (print?.dye ?? rule, page)
    if print != nil {
      let (pale, night) = (Paint.read(look.pale, dark: dark), Paint.read(look.night, dark: dark))
      ink = Paint.apart(ground, pale) > Paint.apart(ground, night) ? pale : night
      // Its name has to be readable, so a middling colour gives way a little.
      for _ in 0..<12 where Paint.apart(ground, ink) < 4.6 {
        let to: CGFloat = Paint.light(ink) > 0.5 ? 0 : 1, now = ground.components ?? [0, 0, 0, 1]
        ground = Paint.mix(now[0] * 0.92 + to * 0.08, now[1] * 0.92 + to * 0.08, now[2] * 0.92 + to * 0.08)
      }
    }
    if part < 1 {
      c.saveGState()
      c.addPath(CGPath(roundedRect: whole.insetBy(dx: 1, dy: 1), cornerWidth: min(round, whole.width / 2 - 1), cornerHeight: round, transform: nil))
      c.setStrokeColor(sub)
      c.setLineWidth(2)
      c.setLineDash(phase: 0, lengths: [6, 4])
      c.strokePath()
      c.restoreGState()
    }
    let foot = min((size.height * 0.2).rounded(), whole.width * 1.4)
    c.saveGState()
    c.clip(to: CGRect(x: 0, y: dry, width: size.width, height: size.height - dry))
    c.addPath(shape)
    c.clip()
    c.setFillColor(ground)
    c.fill(whole)
    if let image = print?.image {
      let spot = CGRect(x: whole.minX, y: size.height - foot, width: whole.width, height: foot)
      let zoom = max(spot.width / CGFloat(image.width), spot.height / CGFloat(image.height)) * 1.15
      let drawn = CGSize(width: CGFloat(image.width) * zoom, height: CGFloat(image.height) * zoom)
      c.saveGState()
      c.clip(to: spot)
      c.translateBy(x: spot.midX - drawn.width / 2, y: spot.midY + drawn.height / 2)
      c.scaleBy(x: 1, y: -1)
      c.draw(image, in: CGRect(origin: .zero, size: drawn))
      c.restoreGState()
    }
    c.restoreGState()
    // Its name is in one colour on what's here, and in the page's own on what isn't.
    let from = 10 + CGFloat(look.top), room = size.height - foot - from - 6
    guard room > 12 else { return }
    // A taller book has a bigger name on it.
    let big = min(15 * words * max(1, size.height / 232), whole.width * 0.62)
    for (colour, y, tall) in [(page, 0, dry), (ink, dry, size.height - dry)] where tall > 0 {
      c.saveGState()
      c.clip(to: CGRect(x: 0, y: y, width: size.width, height: tall))
      name(in: c, x: whole.midX, y: from, room: room, wide: whole.width, size: big, colour: colour)
      c.restoreGState()
    }
  }
  /// Japanese, Chinese and Korean stand upright, and everything else lies on its side.
  private static func stands(_ c: Character) -> Bool {
    guard let v = c.unicodeScalars.first?.value else { return false }
    return 0x1100...0x11FF ~= v || 0x2E80...0xA4CF ~= v || 0xAC00...0xD7FF ~= v || 0xF900...0xFAFF ~= v || 0xFE30...0xFE4F ~= v || 0xFF00...0xFFEF ~= v || v >= 0x20000
  }
  private func words(_ said: String, _ face: Face, _ colour: CGColor) -> CFAttributedString {
    let all = NSMutableAttributedString()
    for c in said {
      let up = Self.stands(c)
      var how: [NSAttributedString.Key: Any] = [.init(kCTFontAttributeName as String): face, .init(kCTForegroundColorAttributeName as String): colour]
      // An upright letter hangs from its middle. One on its side sits on its line, so it's moved down by half a capital.
      how[.init((up ? kCTVerticalFormsAttributeName : kCTBaselineOffsetAttributeName) as String)] = up ? true : -face.capHeight / 2
      all.append(NSAttributedString(string: String(c), attributes: how))
    }
    return all
  }
  private func line(_ said: String, _ face: Face, _ colour: CGColor, _ room: CGFloat) -> CTLine? {
    let all = CTLineCreateWithAttributedString(words(said, face, colour))
    if CTLineGetTypographicBounds(all, nil, nil, nil) <= room { return all }
    return CTLineCreateTruncatedLine(all, room, .end, CTLineCreateWithAttributedString(words("…", face, colour)))
  }
  private func name(in c: CGContext, x: CGFloat, y: CGFloat, room: CGFloat, wide: CGFloat, size: CGFloat, colour: CGColor) {
    let face = Self.face(look.font, size, bold: true)
    func put(_ line: CTLine, _ far: CGFloat, _ aside: CGFloat = 0) {
      c.saveGState()
      c.translateBy(x: x + aside, y: far)
      // The context runs down, so this turns it on its side and the right way up.
      c.rotate(by: .pi / 2)
      c.scaleBy(x: 1, y: -1)
      c.textMatrix = .identity
      c.textPosition = .zero
      CTLineDraw(line, c)
      c.restoreGState()
    }
    var left = room
    if !look.more.isEmpty, let more = line(look.more, Self.face(look.font, size * 0.88, bold: false), colour, room * 0.5) {
      let long = CTLineGetTypographicBounds(more, nil, nil, nil)
      put(more, y + room - long)
      left -= long + 10
    }
    // A thick one has room for a long name on two lines, and the first is on the right in every language.
    let all = words(look.title, face, colour), long = CTLineGetTypographicBounds(CTLineCreateWithAttributedString(all), nil, nil, nil)
    if long > left, wide >= size * 2.7 {
      let setter = CTTypesetterCreateWithAttributedString(all), fits = CTTypesetterSuggestLineBreak(setter, 0, left)
      put(CTTypesetterCreateLine(setter, CFRange(location: 0, length: fits)), y, size * 0.62)
      let rest = (look.title as NSString).substring(from: fits).trimmingCharacters(in: .whitespaces)
      if let next = line(rest, face, colour, left) { put(next, y, -size * 0.62) }
    } else if let title = line(look.title, face, colour, left) {
      put(title, y)
    }
  }
}
