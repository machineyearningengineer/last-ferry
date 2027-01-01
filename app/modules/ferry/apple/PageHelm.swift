import CoreText
import ExactAppModules
import Foundation
import QuartzCore

/// What the screen says to the route under a page, and what it says back.
final class PageHelm: LocalFerry_PageHelm {
  private let route = HelmView(), peek = Peek()
  private var rows = "", looking = false
  override var view: ExactNativeView { route }
  override func update(_ props: Props) {
    route.helm.dragged = { [weak self] in try? self?.emitDragged(Double($0)) }
    route.helm.dropped = { [weak self] in try? self?.emitDropped(Double($0)) }
    let looks = props.rows != ""
    route.helm.hovered = { [weak self] page in
      guard let self else { return }
      // With pictures of its own, the screen only has to know whether somebody is looking.
      guard !looks || looking != (page > 0) else { return }
      looking = page > 0
      try? emitHovered(Double(page))
    }
    if looks { look(props) } else if rows != "" {
      // Something else stands there now.
      peek.point(nil, x: 0)
      (rows, route.helm.ahead, route.helm.above, route.helm.along) = ("", { _, _ in }, { _ in .away }, { _ in nil })
    }
    route.helm.list = props.list
    route.helm.mark(props.stars.split(separator: " ").compactMap { Int($0) })
    route.show(
      Helm.Place(from: Int(props.page), to: Int(max(props.page, props.last)), total: Int(props.total), rtl: props.rtl), pale: props.pale, lamp: props.lamp)
  }
  private func look(_ props: Props) {
    if peek.root.superlayer == nil {
      let over: CALayer? = route.layer
      over?.addSublayer(peek.root)
      peek.calm = route.helm.calm
      // Clear of the bar it stands on.
      peek.root.position.y = -20
      peek.room = { [weak route] in
        guard let route, let all = route.across else { return 0...0 }
        return (all.minX + 12)...max(all.minX + 12, all.maxX - 12)
      }
      route.seen = { [peek] in peek.small.on = $0 }
    }
    route.helm.ahead = { [peek] in peek.point($0, x: $1) }
    route.helm.above = { [peek] in peek.spot($0) }
    route.helm.along = { [peek] in peek.slide($0) }
    let (night, pale, face, corner) = (props.night, props.pale, props.face, CGFloat(Double(props.corner.replacing("px", with: "")) ?? 6))
    route.painted = { [peek] dark, scale in
      peek.paint(.init(night: Paint.read(night, dark: dark), pale: Paint.read(pale, dark: dark), font: SpinePainter.face(face, 15, bold: true) as CTFont, scale: scale, corner: corner))
    }
    if props.rows != rows { (rows, pages) = (props.rows, (try? JSONDecoder().decode([[Page]].self, from: Data(props.rows.utf8))) ?? []) }
    let stops = props.spreads ? pages : pages.joined().map { [$0] }
    peek.show(stops: stops, base: props.base, absent: Set(props.absent.split(separator: " ").compactMap { Int($0) }), rtl: props.rtl, near: Int(props.page))
  }
  private var pages: [[Page]] = []
}
