import ExactAppModules
import QuartzCore

#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// A picture made of squares, each one colour or nothing. `colour` says which.
nonisolated private func squares(_ wide: Int, _ tall: Int, _ colour: (Int, Int) -> SIMD4<Double>?) -> CGImage? {
  guard wide > 0, tall > 0, let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
  var dots = [UInt8](repeating: 0, count: wide * tall * 4)
  for down in 0..<tall {
    for across in 0..<wide {
      guard let c = colour(across, down) else { continue }
      let at = (down * wide + across) * 4
      for i in 0..<3 { dots[at + i] = UInt8(min(max(c[i] * c.w, 0), 1) * 255) }
      dots[at + 3] = UInt8(min(max(c.w, 0), 1) * 255)
    }
  }
  guard let data = CGDataProvider(data: Data(dots) as CFData) else { return nil }
  return CGImage(width: wide, height: tall, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: wide * 4, space: space, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: data, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
}
nonisolated private func paint(_ c: CGColor, _ much: Double = 1) -> SIMD4<Double> {
  let c = c.components ?? [0, 0, 0]
  return c.count < 3 ? SIMD4(c[0], c[0], c[0], much) : SIMD4(c[0], c[1], c[2], much)
}
private func sharp(_ layers: CALayer...) { for one in layers { (one.magnificationFilter, one.contentsGravity) = (.nearest, .resize) } }

/// What a picture needs, and the pictures it makes. They're made off the main thread, so a stop coming up never holds your scroll.
private struct Made: @unchecked Sendable { let pictures: [CGImage?] }
private func made(_ work: @escaping @Sendable () -> [CGImage?]) async -> [CGImage?] {
  await Task.detached(priority: .userInitiated) { Made(pictures: work()) }.value.pictures
}

/// What's behind a stop: the pages on either side going into it, and the lamp's light on what's between. It's drawn once for
/// each width. After that only the light moves, and it's the same picture.
final class StopWater: LocalFerry_StopWater {
  private let water = Shallows()
  override var view: ExactNativeView { water }
  override func update(_ props: Props) { water.show(above: props.above, below: props.below, shade: props.shade, share: props.share) }
}

final class Shallows: Still {
  private var above = "", below = "", shade = "", share: CGFloat = 1
  /// Where there are words, from top to bottom. Nothing is drawn behind them but a little of the light.
  var words: ClosedRange<CGFloat> = 0...0 { didSet { if words != oldValue { draw() } } }
  private let pages = [CALayer(), CALayer()], seams = [CALayer(), CALayer()], light = CALayer(), glow = CALayer(), shy = CALayer()
  private var tones: [PageTone?] = [nil, nil], drawn = "", asking: [Task<Void, Never>?] = [nil, nil], drawing: Task<Void, Never>?
  /// Whether it has looked for that page's colours yet. It waits for the first look, so they don't change in front of you.
  private var looked = [false, false]
  /// How far it goes under the page on either side.
  private static let under: CGFloat = 1
  private var strong: CGFloat = 1, lamp: CGFloat = 0, ferry = CGPoint.zero
  nonisolated private static let reach = CGSize(width: 380, height: 120)

  func show(above: String, below: String, shade: String, share: CGFloat) {
    let was = [self.above, self.below]
    (self.above, self.below, self.shade, self.share) = (above, below, shade, share)
    for (i, address) in [above, below].enumerated() where address != was[i] || (asking[i] == nil) { ask(i, address) }
    draw()
  }
  /// The colours of the page on that side. One from a server may not be here yet, so it looks again a few times.
  private func ask(_ side: Int, _ address: String) {
    asking[side]?.cancel()
    (tones[side], looked[side]) = (nil, false)
    asking[side] = Task { [weak self] in
      for pause in [1, 2, 4, 8, 16, 0] {
        let tone = address.isEmpty ? nil : await PageTone.of(address, foot: side == 0)
        guard !Task.isCancelled else { return }
        self?.tones[side] = tone
        self?.looked[side] = true
        self?.draw()
        if tone != nil || address.isEmpty { return }
        try? await Task.sleep(for: .seconds(pause))
        if Task.isCancelled { return }
      }
    }
  }

  override func draw() {
    guard let home, looked == [true, true], bounds.width > 0, bounds.height > Self.under * 2, words.upperBound > words.lowerBound else { return }
    let known = tones.map { $0.map { "\(ObjectIdentifier($0))" } ?? "" }
    let now = "\(bounds.size) \(words) \(share) \(shade) \(dark) \(above.isEmpty) \(below.isEmpty) \(known)"
    guard now != drawn else { return }
    drawn = now
    let all = bounds, step = Grain.square, route = Sail.route(all.width), wide = all.width * share, left = (all.width - wide) / 2, under = Self.under
    let quiet = CGRect(x: route + 18, y: words.lowerBound, width: min(320, all.width - route - 18), height: words.upperBound - words.lowerBound)
    let tall = all.height - under * 2, across = Int((wide / step).rounded(.up)), deep = Int(min(Grain.stop, tall) / step)
    // Until a page's own colours are known, it's one step from the stop's.
    let bright = Paint.light(Paint.read(shade, dark: dark)) >= 0.5, near = paint(Shade.panel.cg(dark: !bright)), plain = PageTone([SIMD3(near.x, near.y, near.z)])
    let used = tones.map { $0 ?? plain }, there = [!above.isEmpty, !below.isEmpty]
    let size = CGSize(width: CGFloat(across) * step, height: CGFloat(deep) * step)
    drawing?.cancel()
    drawing = Task { [weak self] in
      let pictures = await made {
        [0, 1].flatMap { i -> [CGImage?] in
          guard there[i] else { return [nil, nil] }
          return [squares(across, deep) { x, y in
            let down = i == 0 ? y : deep - 1 - y, far = (CGFloat(down) + 0.5) * step
            let at = CGPoint(x: left + (CGFloat(x) + 0.5) * step, y: under + (i == 0 ? far : tall - far))
            guard Grain.on(x, down, Grain.much(far + Grain.shore(at.x) * ease(far / 60)) * Grain.spare(at.x, at.y, words: quiet, route: route, deep: far)) else { return nil }
            return SIMD4(used[i].at(CGFloat(x) / CGFloat(across), deep: far / Grain.stop), 1)
          }, squares(across, 1) { x, _ in
            let at = (CGFloat(x) + 0.5) * step
            return abs(left + at - route) < 20 ? nil : SIMD4(used[i].at(at / size.width, deep: 0), 1)
          }]
        } + [
          // The light is there behind the words too, but so little of it that they read the same.
          squares(Int(all.width / 8) + 1, Int(all.height / 8) + 1) { x, y in
            SIMD4(0, 0, 0, Double(Grain.dim((CGFloat(x) + 0.5) * 8, (CGFloat(y) + 0.5) * 8, words: quiet)))
          }, Self.pool,
        ]
      }
      guard let self, !Task.isCancelled else { return }
      still {
        home.masksToBounds = true
        if self.light.superlayer == nil {
          home.addSublayer(self.light)
          self.light.addSublayer(self.glow)
          self.light.mask = self.shy
          for one in self.pages + self.seams { home.addSublayer(one) }
          sharp(self.pages[0], self.pages[1], self.seams[0], self.seams[1], self.glow)
          self.glow.contents = pictures[5]
        }
        (self.light.frame, self.shy.frame, self.shy.contents) = (all, all, pictures[4])
        for i in [0, 1] {
          self.pages[i].frame = CGRect(origin: CGPoint(x: left, y: i == 0 ? under : under + tall - size.height), size: size)
          // Half a point over the page's squares, so nothing shows between them when the strip stops between two pixels.
          self.seams[i].frame = CGRect(x: left, y: i == 0 ? 0 : tall + under - 0.5, width: size.width, height: under + 0.5)
          (self.pages[i].contents, self.seams[i].contents) = (pictures[i * 2], pictures[i * 2 + 1])
        }
        // The same light looks stronger on something pale.
        self.strong = bright ? 0.7 : 1
        self.shine()
      }
    }
  }

  /// The lamp's light on the water, in the same squares. It's one picture, made once for the whole app.
  nonisolated private static let pool: CGImage? = {
    let middle = Shade.flame.cg(), edge = Shade.ember.cg(), step = Grain.square
    let (a, b) = (paint(middle), paint(edge))
    return squares(Int(reach.width / step) * 2, Int(reach.height / step) * 2) { x, y in
      let u = ((CGFloat(x) + 0.5) * step - reach.width) / reach.width, v = ((CGFloat(y) + 0.5) * step - reach.height) / reach.height
      let far = (u * u + v * v).squareRoot()
      guard Grain.on(x + 4, y + 4, Grain.glow(far)) else { return nil }
      var c = a + (b - a) * Double(far)
      c.w = 0.6
      return c
    }
  }()
  /// Puts the light round the ferry. It keeps to the squares, so it never falls between two.
  func pool(at point: CGPoint, _ much: CGFloat) {
    (ferry, lamp) = (point, much)
    still { shine() }
  }
  private func shine() {
    let step = Grain.square
    glow.frame = CGRect(x: ((ferry.x - Self.reach.width) / step).rounded() * step, y: ((ferry.y - Self.reach.height) / step).rounded() * step, width: Self.reach.width * 2, height: Self.reach.height * 2)
    glow.opacity = Float(lamp * strong)
  }
}

/// Where a page meets the stop beside it: a few squares of the stop's colour, and the route on its way across. It's drawn once
/// for each width, and nothing about it changes as you scroll.
final class PageEdge: LocalFerry_PageEdge {
  private let edge = EdgeView()
  override var view: ExactNativeView { edge }
  override func update(_ props: Props) {
    (edge.foot, edge.shade, edge.ink, edge.share) = (props.foot, props.shade, props.ink, props.share)
    edge.draw()
  }
}

final class EdgeView: Still {
  var foot = true, shade = "", ink = "", share: CGFloat = 1
  private let print = CALayer(), line = CALayer()
  private var drawn = "", drawing: Task<Void, Never>?

  override func draw() {
    let step = Grain.square, wide = bounds.width * share, left = (bounds.width - wide) / 2, across = Int((wide / step).rounded(.up)), deep = Int(Grain.route / step)
    let now = "\(bounds.size) \(share) \(foot) \(shade) \(ink) \(dark)"
    guard across > 0, now != drawn, let home else { return }
    drawn = now
    let water = paint(Paint.read(shade, dark: dark)), stroke = paint(Paint.read(ink, dark: dark)), route = Sail.route(bounds.width), foot = foot
    let tall = CGFloat(deep) * step, top = foot ? bounds.height - tall : 0
    drawing?.cancel()
    drawing = Task { [weak self] in
      let pictures = await made {
        // How far a row is from the stop, which is under a page's foot and over its head.
        func away(_ y: Int) -> Int { foot ? y - deep : -1 - y }
        return [squares(across, deep) { x, y in
          let down = (CGFloat(away(y)) + 0.5) * step, off = left + (CGFloat(x) + 0.5) * step - route
          let much = max(1 - Grain.much(down), Grain.point(off: off, down: down))
          // The same squares as the page's own on the other side, the other way round, so the two meet without a line.
          return Grain.on(x, away(y), 1 - much) ? nil : water
        }, squares(1, deep) { _, y in
          let down = -1 - away(y)
          // It's solid behind you, and ahead it's the same dashes as the stop's: three squares, and two without.
          guard foot || down % 5 < 3 else { return nil }
          return Grain.on(3, away(y), ease((CGFloat(away(y)) * step + Grain.route) / 56)) ? stroke : nil
        }]
      }
      guard let self, !Task.isCancelled else { return }
      still {
        home.masksToBounds = true
        if self.print.superlayer == nil {
          home.addSublayer(self.print)
          home.addSublayer(self.line)
          sharp(self.print, self.line)
        }
        self.print.frame = CGRect(x: left, y: top, width: CGFloat(across) * step, height: tall)
        self.line.frame = CGRect(x: route - 1, y: top, width: step, height: tall)
        (self.print.contents, self.line.contents) = (pictures[0], pictures[1])
      }
    }
  }
}
