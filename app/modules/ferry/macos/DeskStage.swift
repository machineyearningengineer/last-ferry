import AppKit

/// The page on a Mac: drag to write, two fingers to move around it, and pinch to get closer.
final class DeskStage: NSView {
  let desk = Desk()
  var opening: Task<Void, Never>?
  var picture: CGImage? { didSet { paper.layer?.contents = picture; needsLayout = true } }
  private let zoom = NSScrollView(), table = Sheet(), paper = Sheet()
  private var from: NSPoint?

  override init(frame: CGRect) {
    super.init(frame: frame)
    zoom.allowsMagnification = true
    (zoom.minMagnification, zoom.maxMagnification) = (1, 6)
    (zoom.drawsBackground, zoom.automaticallyAdjustsContentInsets) = (false, false)
    paper.wantsLayer = true
    paper.layer?.contentsGravity = .resize
    paper.layer?.minificationFilter = .trilinear
    paper.layer?.addSublayer(desk.layer)
    zoom.documentView = table
    table.addSubview(paper)
    addSubview(zoom)
    setAccessibilityElement(true)
    setAccessibilityRole(.image)
    setAccessibilityLabel("The page. Drag across it to highlight or draw")
  }
  required init?(coder: NSCoder) { nil }
  override var isFlipped: Bool { true }
  override func layout() {
    super.layout()
    if zoom.frame.size != bounds.size {
      zoom.magnification = 1
      zoom.frame = bounds
      table.frame = bounds
    }
    paper.frame = Desk.fit(picture.map { CGSize(width: $0.width, height: $0.height) } ?? .zero, in: table.bounds.size)
    desk.layer.frame = paper.bounds
    desk.layer.contentsScale = window?.backingScaleFactor ?? 2
  }
  private func spot(_ event: NSEvent) -> CGPoint {
    let at = paper.convert(event.locationInWindow, from: nil)
    return CGPoint(x: at.x / max(1, paper.bounds.width) * PageWords.whole, y: at.y / max(1, paper.bounds.height) * PageWords.whole)
  }
  // The scroll view and the page would each take a press for themselves.
  override func hitTest(_ point: NSPoint) -> NSView? { super.hitTest(point) == nil ? nil : self }
  override func scrollWheel(with event: NSEvent) { zoom.scrollWheel(with: event) }
  override func magnify(with event: NSEvent) { zoom.magnify(with: event) }
  override func acceptsFirstMouse(for _: NSEvent?) -> Bool { false }
  override var acceptsFirstResponder: Bool { true }
  override func resetCursorRects() { addCursorRect(bounds, cursor: .crosshair) }
  override func mouseDown(with event: NSEvent) {
    guard picture != nil else { return }
    window?.makeFirstResponder(self)
    from = event.locationInWindow
    desk.began(spot(event))
  }
  override func mouseDragged(with event: NSEvent) { if from != nil { desk.moved(spot(event)) } }
  override func mouseUp(with event: NSEvent) {
    guard let from else { return }
    self.from = nil
    desk.ended(spot(event), tapped: hypot(event.locationInWindow.x - from.x, event.locationInWindow.y - from.y) < 4)
  }
}
