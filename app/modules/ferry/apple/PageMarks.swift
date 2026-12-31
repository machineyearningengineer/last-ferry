import Foundation
import QuartzCore

/// One thing somebody kept on a page. Everything is out of 10000 of the page, from its top left.
struct PageMark: Decodable, Equatable {
  let id: String
  let page: Int
  var note = ""
  var quote = ""
  var boxes: [[Double]] = []
  var line: [[Double]] = []
  var pen: Double?
  var rects: [CGRect] { boxes.filter { $0.count == 4 }.map { CGRect(x: $0[0], y: $0[1], width: $0[2], height: $0[3]) } }
  var points: [CGPoint] { line.filter { $0.count == 2 }.map { CGPoint(x: $0[0], y: $0[1]) } }

  static func read(_ text: String) -> [PageMark] { (try? JSONDecoder().decode([PageMark].self, from: Data(text.utf8))) ?? [] }
  /// Highlighted words stay on those words, even if the page was fixed and they moved.
  func placed(_ words: PageWords) -> [CGRect] { quote.isEmpty ? rects : words.find(quote, near: rects.first ?? .zero) ?? rects }
  /// Whether somebody pressed on it.
  func hit(_ point: CGPoint, _ words: PageWords) -> Bool {
    placed(words).contains { $0.insetBy(dx: -80, dy: -60).contains(point) } || points.contains { hypot($0.x - point.x, $0.y - point.y) < 200 }
  }
}

/// Draws what's kept on one page, over the page and never in it. `part` is how much of the page shows.
final class MarkLayer: CALayer {
  private let light = CAShapeLayer(), under = CAShapeLayer(), ink = CALayer(), fold = CAShapeLayer(), ring = CAShapeLayer()
  var part = CGRect(x: 0, y: 0, width: 1, height: 1) { didSet { if part != oldValue { setNeedsLayout() } } }
  var marks: [PageMark] = [] { didSet { if marks != oldValue { setNeedsLayout() } } }
  var words = PageWords() { didSet { if words != oldValue { setNeedsLayout() } } }
  /// The one somebody is writing about.
  var chosen = "" { didSet { if chosen != oldValue { setNeedsLayout() } } }

  override init() {
    super.init()
    masksToBounds = true
    light.fillColor = Shade.lamp.cg().copy(alpha: 0.4)
    (under.fillColor, under.strokeColor, under.lineWidth, under.lineDashPattern) = (nil, Shade.flame.cg(), 2, [6, 4])
    fold.fillColor = Shade.lamp.cg()
    (ring.fillColor, ring.strokeColor, ring.lineWidth) = (nil, Shade.flame.cg(), 2)
    [light, under, ink, fold, ring].forEach(addSublayer)
  }
  override init(layer: Any) { super.init(layer: layer) }
  required init?(coder: NSCoder) { nil }
  // It's over a page that's already where it should be, so it never moves by itself.
  override func action(forKey _: String) -> CAAction? { nil }

  private func place(_ rect: CGRect) -> CGRect {
    let one = 1 / PageWords.whole
    return CGRect(x: (rect.minX * one - part.minX) / part.width * bounds.width, y: (rect.minY * one - part.minY) / part.height * bounds.height,
                  width: rect.width * one / part.width * bounds.width, height: rect.height * one / part.height * bounds.height)
  }
  private func place(_ point: CGPoint) -> CGPoint { place(CGRect(origin: point, size: .zero)).origin }
  /// A line through the middles of what was drawn, so it has no corners.
  static func path(_ points: [CGPoint]) -> CGPath {
    let path = CGMutablePath()
    guard let first = points.first else { return path }
    path.move(to: first)
    if points.count < 3 { points.dropFirst().forEach { path.addLine(to: $0) }; if points.count == 1 { path.addLine(to: first) }; return path }
    for (one, next) in zip(points.dropFirst(), points.dropFirst(2)) {
      path.addQuadCurve(to: CGPoint(x: (one.x + next.x) / 2, y: (one.y + next.y) / 2), control: one)
    }
    path.addLine(to: points[points.count - 1])
    return path
  }
  override func layoutSublayers() {
    super.layoutSublayers()
    guard bounds.width > 0, bounds.height > 0 else { return }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let (lit, dashes, round) = (CGMutablePath(), CGMutablePath(), CGMutablePath())
    ink.sublayers?.forEach { $0.removeFromSuperlayer() }
    for mark in marks {
      let boxes = mark.placed(words).map(place)
      for box in boxes { lit.addRoundedRect(in: box, cornerWidth: min(3, box.width / 2, box.height / 2), cornerHeight: min(3, box.width / 2, box.height / 2)) }
      // Dashes under it say there's a note.
      if !mark.note.isEmpty, let last = boxes.last { dashes.move(to: CGPoint(x: last.minX, y: last.maxY)); dashes.addLine(to: CGPoint(x: last.maxX, y: last.maxY)) }
      if mark.id == chosen { boxes.forEach { round.addRect($0.insetBy(dx: -3, dy: -3)) } }
      if !mark.line.isEmpty {
        let line = CAShapeLayer(), points = mark.points.map(place)
        (line.path, line.fillColor, line.strokeColor) = (Self.path(points), nil, Shade.ember.cg())
        (line.lineCap, line.lineJoin) = (.round, .round)
        line.lineWidth = max(1, CGFloat(mark.pen ?? 40) / PageWords.whole / part.width * bounds.width)
        ink.addSublayer(line)
        if mark.id == chosen { round.addRect(line.path!.boundingBox.insetBy(dx: -6, dy: -6)) }
      }
    }
    (light.path, under.path, ring.path) = (lit, dashes, round)
    // A page with a note about all of it has its corner turned down.
    let corner = CGMutablePath(), wide = min(28, bounds.width / 12)
    if marks.contains(where: { $0.boxes.isEmpty && $0.line.isEmpty }), part.maxX > 0.99 {
      corner.addLines(between: [CGPoint(x: bounds.maxX - wide, y: 0), CGPoint(x: bounds.maxX, y: 0), CGPoint(x: bounds.maxX, y: wide)])
      corner.closeSubpath()
    }
    fold.path = corner
    [light, under, ink, fold, ring].forEach { $0.frame = bounds }
    CATransaction.commit()
  }
}
