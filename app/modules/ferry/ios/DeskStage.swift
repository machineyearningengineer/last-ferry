import UIKit

/// The page on a phone or an iPad: one finger or a pencil writes, and two move around it or get closer. Once a pencil has
/// touched it, a hand resting on the page does nothing.
final class DeskStage: UIView, UIScrollViewDelegate {
  let desk = Desk()
  var opening: Task<Void, Never>?
  var picture: CGImage? { didSet { paper.layer.contents = picture; setNeedsLayout() } }
  private let zoom = UIScrollView(), table = UIView()
  private lazy var paper = Paper(self)
  fileprivate var pencil = false

  override init(frame: CGRect) {
    super.init(frame: frame)
    zoom.delegate = self
    zoom.maximumZoomScale = 6
    zoom.contentInsetAdjustmentBehavior = .never
    (zoom.showsVerticalScrollIndicator, zoom.showsHorizontalScrollIndicator, zoom.bounces) = (false, false, false)
    zoom.panGestureRecognizer.minimumNumberOfTouches = 2
    zoom.delaysContentTouches = false
    paper.layer.contentsGravity = .resize
    paper.layer.addSublayer(desk.layer)
    addSubview(zoom)
    zoom.addSubview(table)
    table.addSubview(paper)
    paper.isAccessibilityElement = true
    paper.accessibilityTraits = [.image, .allowsDirectInteraction]
    paper.accessibilityLabel = "The page. Drag across it to highlight or draw"
  }
  required init?(coder: NSCoder) { nil }
  func viewForZooming(in _: UIScrollView) -> UIView? { table }
  override func layoutSubviews() {
    super.layoutSubviews()
    if zoom.frame.size != bounds.size {
      zoom.zoomScale = 1
      zoom.frame = bounds
      table.frame = bounds
      zoom.contentSize = bounds.size
    }
    paper.frame = Desk.fit(picture.map { CGSize(width: $0.width, height: $0.height) } ?? .zero, in: table.bounds.size)
    desk.layer.frame = paper.bounds
    desk.layer.contentsScale = traitCollection.displayScale * 2
  }

  private final class Paper: UIView {
    private weak var stage: DeskStage?
    private var mine: UITouch?, from = CGPoint.zero
    init(_ stage: DeskStage) {
      self.stage = stage
      super.init(frame: .zero)
      isMultipleTouchEnabled = true
    }
    required init?(coder: NSCoder) { nil }
    /// Going back is a swipe across the whole screen, and so is highlighting a line of words. On the page, one finger writes.
    override func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
      guard let stage, let view = gesture.view else { return true }
      return view.isDescendant(of: stage) || gesture.numberOfTouches > 1
    }
    private func spot(_ touch: UITouch) -> CGPoint {
      let at = touch.preciseLocation(in: self)
      return CGPoint(x: at.x / max(1, bounds.width) * PageWords.whole, y: at.y / max(1, bounds.height) * PageWords.whole)
    }
    override func touchesBegan(_ touches: Set<UITouch>, with _: UIEvent?) {
      guard let stage, stage.picture != nil, let touch = touches.first else { return }
      if touch.type == .pencil { stage.pencil = true }
      if mine != nil || touches.count > 1 { return stop() }
      if stage.pencil, touch.type != .pencil { return }
      (mine, from) = (touch, touch.location(in: nil))
      stage.desk.began(spot(touch))
    }
    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
      guard let mine, touches.contains(mine) else { return }
      for touch in event?.coalescedTouches(for: mine) ?? [mine] { stage?.desk.moved(spot(touch)) }
    }
    override func touchesEnded(_ touches: Set<UITouch>, with _: UIEvent?) {
      guard let touch = mine, touches.contains(touch) else { return }
      mine = nil
      let to = touch.location(in: nil)
      stage?.desk.ended(spot(touch), tapped: hypot(to.x - from.x, to.y - from.y) < 8)
    }
    override func touchesCancelled(_: Set<UITouch>, with _: UIEvent?) { stop() }
    /// A second finger means moving the page, so what the first one began is forgotten.
    private func stop() {
      mine = nil
      stage?.desk.cancelled()
    }
  }
}
