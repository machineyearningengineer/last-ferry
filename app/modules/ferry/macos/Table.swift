import AppKit
import ExactAppModules
import MetalKit

/// Where a cover is, on a Mac. Nobody can click it.
final class Slip: ExactNativeView {
  var cover = "", round: CGFloat = 0, came = 0
  /// Most of it is on the screen, with nothing pushed over it.
  var seen: Bool {
    guard let all = window?.contentView, !isHiddenOrHasHiddenAncestor, bounds.width > 1 else { return false }
    let shown = visibleRect.intersection(convert(all.bounds, from: all))
    return shown.width * shown.height > bounds.width * bounds.height * 0.6
  }
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    setAccessibilityElement(false)
    if window != nil { Slips.came(self) }
  }
}

/// A picture of the window as it was, with the book on it. A click or a key takes it away. On its way back there’s no picture,
/// and the click goes to what’s underneath.
final class Table: Sheet {
  static var calm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion || NSWorkspace.shared.isVoiceOverEnabled }
  let board = MTKView()
  let cover: String, back: Bool
  var pressed: () -> Void = {}
  private var keys: Any?

  init?(over view: NSView, cover: String, back: Bool, chip: MTLDevice) {
    guard let all = view.window?.contentView, let photo = all.bitmapImageRepForCachingDisplay(in: all.bounds) else { return nil }
    if !back { all.cacheDisplay(in: all.bounds, to: photo) }
    (self.cover, self.back) = (cover, back)
    super.init(frame: all.bounds)
    wantsLayer = true
    if !back { layer?.contents = photo.cgImage }
    setAccessibilityElement(false)
    (board.device, board.colorPixelFormat, board.depthStencilPixelFormat, board.sampleCount) = (chip, .bgra8Unorm, .depth32Float, 4)
    (board.clearColor, board.preferredFramesPerSecond) = (MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0), 120)
    board.layer?.isOpaque = false
    board.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
    board.frame = bounds
    addSubview(board)
    all.addSubview(self, positioned: .above, relativeTo: nil)
    keys = NSEvent.addLocalMonitorForEvents(matching: back ? [.keyDown, .leftMouseDown, .rightMouseDown] : .keyDown) { [weak self] event in
      self?.pressed()
      return event
    }
  }
  required init?(coder: NSCoder) { nil }

  /// The colour just beside a cover, for the gap it leaves.
  func beside(_ slot: CGRect, of slip: Slip) -> SIMD4<Float> {
    var page: NSView = slip
    while let up = page.superview, up !== superview { page = up }
    let dot = page.convert(CGRect(x: slot.minX > 6 ? slot.minX - 4 : slot.maxX + 4, y: slot.midY, width: 1, height: 1), from: self)
    guard let photo = page.bitmapImageRepForCachingDisplay(in: dot) else { return .zero }
    page.cacheDisplay(in: dot, to: photo)
    guard let at = photo.colorAt(x: 0, y: 0)?.usingColorSpace(.sRGB), at.alphaComponent > 0.9 else { return .zero }
    return SIMD4(Float(at.redComponent), Float(at.greenComponent), Float(at.blueComponent), 1)
  }
  func leave() {
    keys.map(NSEvent.removeMonitor)
    keys = nil
    NSAnimationContext.runAnimationGroup { ($0.duration, $0.timingFunction) = (Move.cast.time, Move.cast.curve); animator().alphaValue = 0 } completionHandler: {
      MainActor.assumeIsolated {
        self.board.isPaused = true
        self.removeFromSuperview()
      }
    }
  }
  /// What it was a picture of has changed shape.
  override func resizeSubviews(withOldSize old: NSSize) { pressed() }
  override func viewDidMoveToSuperview() {
    super.viewDidMoveToSuperview()
    autoresizingMask = [.width, .height]
  }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { !back && frame.contains(point) && keys != nil ? self : nil }
  override func mouseDown(with event: NSEvent) { pressed() }
  override func scrollWheel(with event: NSEvent) {}
}
