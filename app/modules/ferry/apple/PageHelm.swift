import ExactAppModules

/// What the screen says to the route under a page, and what it says back.
final class PageHelm: LocalFerry_PageHelm {
  private let route = HelmView()
  override var view: ExactNativeView { route }
  override func update(_ props: Props) {
    route.helm.dragged = { [weak self] in try? self?.emitDragged(Double($0)) }
    route.helm.dropped = { [weak self] in try? self?.emitDropped(Double($0)) }
    route.helm.hovered = { [weak self] in try? self?.emitHovered(Double($0)) }
    route.helm.mark(props.stars.split(separator: " ").compactMap { Int($0) })
    route.show(
      Helm.Place(from: Int(props.page), to: Int(max(props.page, props.last)), total: Int(props.total), rtl: props.rtl), pale: props.pale, lamp: props.lamp)
  }
}
