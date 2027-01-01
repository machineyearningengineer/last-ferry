import ExactAppModules
import Foundation

/// What the screen says to the scroll bar of a strip, and what it says back.
final class StripRoute: LocalFerry_StripRoute {
  private let side = ShoreView()
  private var rows = "", kept = "", pages: [Page] = [], marks: [PageMark] = []
  override var view: ExactNativeView { side }
  override func update(_ props: Props) {
    if props.rows != rows { (rows, pages) = (props.rows, ((try? JSONDecoder().decode([[Page]].self, from: Data(props.rows.utf8))) ?? []).flatMap { $0 }) }
    if props.kept != kept { (kept, marks) = (props.kept, PageMark.read(props.kept)) }
    side.shore.slid = { [weak self] page, down, done in try? self?.emitSlid(Slide(page: Double(page), down: Double(down), done: done)) }
    side.shore.patient = props.patient
    // A page from a server has its own shape once it's here.
    let sizes = props.sizes.split(separator: "\n").compactMap { line -> (String, Double)? in
      let part = line.split(separator: " ", maxSplits: 1)
      return part.count == 2 ? Double(part[0]).map { (String(part[1]), $0) } : nil
    }
    let known = Dictionary(sizes) { _, last in last }
    side.list = props.list
    side.share = props.share / 100
    side.shapes = pages.map { page in known[page.print].map { CGFloat(1 / max($0, 0.001)) } ?? CGFloat(page.tall / max(page.wide, 1)) }
    side.shore.mark(
      stars: props.stars.split(separator: " ").compactMap { Int($0) }.map { Shore.Place(page: $0) },
      kept: marks.map { Shore.Place(page: $0.page, part: max(0, min(1, ($0.rects.first?.minY ?? $0.points.map(\.y).min() ?? 0) / PageWords.whole))) })
    side.show(pale: props.pale, night: props.night, font: props.face)
    side.up = props.up
  }
}

extension Scroller {
  /// The page at the top of a strip, and how much of it has gone by.
  var place: Shore.Place? { place(at: seen.minY) }
  /// All of it you can see, in pages from the first: 2.5 is half way down the third.
  var span: ClosedRange<Double>? {
    guard let top = place(at: seen.minY), let end = place(at: seen.maxY - 2) else { return nil }
    let (from, to) = (Double(top.page - 1) + Double(top.part), Double(end.page - 1) + Double(end.part))
    // The next chapter starts at its own first page, under the last of this one.
    return to >= from ? from...to : from...max(from, Double(top.page))
  }
  private func place(at y: CGFloat) -> Shore.Place? {
    let top = y + 1
    let on = all(named: "page-").compactMap { view -> (Int, CGRect)? in
      #if os(macOS)
      let called = view.accessibilityIdentifier()
      #else
      let called = view.accessibilityIdentifier ?? ""
      #endif
      return Int(called.dropFirst(5)).map { ($0, view.convert(view.bounds, to: self)) }
    }.filter { $0.1.height > 1 && $0.1.minY <= top }.max { $0.1.minY < $1.1.minY }
    return on.map { Shore.Place(page: $0.0, part: min(1, max(0, (top - 1 - $0.1.minY) / $0.1.height))) }
  }
}
