import CoreGraphics
import Foundation

/// What a finger, a pen or a mouse does to a page that's open for writing. The view around it says where on the page it is.
@MainActor final class Desk {
  enum Tool: String { case light, pen }
  let layer = MarkLayer()
  var tool = Tool.light
  /// The words, and a box for each line of them. Without words, it's the box somebody drew.
  var lit: (String, [CGRect]) -> Void = { _, _ in }
  var drew: ([CGPoint]) -> Void = { _ in }
  var chose: (String) -> Void = { _ in }
  /// How thick a line is, out of 10000 of the page's width.
  static let pen = 45.0

  private var kept: [PageMark] = []
  /// Drawn, and not written down yet.
  private var waiting: [PageMark] = []
  private var path: [CGPoint] = [], word: Int?, made = 0

  func show(_ marks: [PageMark], again: Bool) {
    if again { waiting = [] }
    kept = marks
    waiting.removeAll { one in marks.contains { $0.line == one.line && $0.boxes == one.boxes } }
    if path.isEmpty { layer.marks = kept + waiting }
  }
  private static func on(_ point: CGPoint) -> CGPoint {
    CGPoint(x: min(PageWords.whole, max(0, point.x)).rounded(), y: min(PageWords.whole, max(0, point.y)).rounded())
  }
  private static func box(_ rect: CGRect) -> [Double] { [rect.minX, rect.minY, rect.width, rect.height].map { Double($0) } }
  private func now() -> PageMark? {
    guard let first = path.first, let last = path.last else { return nil }
    var mark = PageMark(id: "making \(made)", page: 0)
    if tool == .pen {
      (mark.line, mark.pen) = (path.map { [$0.x, $0.y] }, Self.pen)
    } else if let word, let to = layer.words.near(last) {
      let range = min(word, to)...max(word, to)
      (mark.quote, mark.boxes) = (layer.words.says(range), layer.words.boxes(range).map(Self.box))
    } else {
      let rect = CGRect(x: min(first.x, last.x), y: min(first.y, last.y), width: abs(first.x - last.x), height: abs(first.y - last.y))
      guard rect.width >= 1, rect.height >= 1 else { return nil }
      mark.boxes = [Self.box(rect)]
    }
    return mark
  }
  func began(_ point: CGPoint) {
    path = [Self.on(point)]
    word = tool == .light ? layer.words.at(path[0]) : nil
  }
  func moved(_ point: CGPoint) {
    guard let last = path.last else { return }
    let next = Self.on(point)
    // Closer than this and nobody could see it.
    guard hypot(next.x - last.x, next.y - last.y) >= (tool == .pen ? 12 : 1) else { return }
    path.append(next)
    layer.marks = kept + waiting + [now()].compactMap { $0 }
  }
  func cancelled() {
    path = []
    layer.marks = kept + waiting
  }
  /// `tapped` is a press that went nowhere. With the pen that's a dot.
  func ended(_ point: CGPoint, tapped: Bool) {
    guard let first = path.first else { return }
    if tapped, tool == .light {
      cancelled()
      return chose(kept.last { $0.hit(first, layer.words) }?.id ?? "")
    }
    moved(point)
    let mark = now()
    path = []
    made += 1
    if let mark { waiting.append(mark) }
    layer.marks = kept + waiting
    guard let mark else { return }
    if tool == .pen { drew(mark.points) } else { lit(mark.quote, mark.rects) }
  }
  /// The whole page, as big as it fits.
  static func fit(_ image: CGSize, in room: CGSize) -> CGRect {
    guard image.width > 0, image.height > 0, room.width > 0, room.height > 0 else { return .zero }
    let by = min(room.width / image.width, room.height / image.height), size = CGSize(width: image.width * by, height: image.height * by)
    return CGRect(x: (room.width - size.width) / 2, y: (room.height - size.height) / 2, width: size.width, height: size.height)
  }
}
