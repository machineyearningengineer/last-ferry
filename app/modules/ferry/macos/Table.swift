import AppKit
import ExactAppModules
import MetalKit

/// Where a cover is, on a Mac. Nobody can click it.
final class Slip: ExactNativeView {
  var cover = "" { didSet { if cover != oldValue { drop(); look() } } }
  var round: CGFloat = 0, came = 0
  /// The heading that folds says when this cover isn't drawn, or is drawn somewhere else.
  var unseen = false, stand: Stand?
  /// Most of it is on the screen, with nothing pushed over it.
  var seen: Bool {
    guard let all = window?.contentView, !unseen, !isHiddenOrHasHiddenAncestor, bounds.width > 1 else { return false }
    if let stand, let on = stand.on {
      let at = on.convert(stand.at, to: all), shown = at.intersection(all.bounds)
      return shown.width * shown.height > at.width * at.height * 0.6
    }
    let shown = visibleRect.intersection(convert(all.bounds, from: all))
    return shown.width * shown.height > bounds.width * bounds.height * 0.6
  }
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    setAccessibilityElement(false)
    (unseen, stand) = (false, nil)
    guard window != nil else { return }
    Slips.came(self)
    watch()
    // Its cover may be put in just after it. There's always a layout before anything's drawn.
    needsLayout = true
  }

  /// Exact hides a page the moment another opens over it, which left bare paper until the new one had faded in. It's still
  /// hidden, so nothing on it can be pressed, but it's drawn until it's covered. A place with no cover, first on a page, is there
  /// for this: it hears before the words and icons do, and they let go of their pictures when they hear.
  override func viewDidHide() {
    super.viewDidHide()
    guard cover == "" else { return }
    var at: NSView? = superview
    while let one = at, !one.isHidden { at = one.superview }
    guard let page = at, let all = window?.contentView, page.bounds.height >= all.bounds.height else { return }
    Slips.linger(page)
  }
  override func viewDidUnhide() {
    super.viewDidUnhide()
    if cover == "" { Slips.settle() }
  }

  /// Exact lets go of nearly every picture once nothing has happened for two seconds, so a cover that moves to another row after
  /// that was blank for a moment. This one shows the picture it had until Exact has it again. A cover nobody has seen yet fades in.
  private static let had = { let all = NSCache<NSString, CGImage>(); all.totalCostLimit = 96 << 20; return all }()
  private var held: CALayer?, blank = false, watching: NSKeyValueObservation?
  /// The cover itself. Exact puts this view in a box of its own, next to it.
  private var beside: CALayer? { superview?.superview?.subviews.first { $0.accessibilityRole() == .image }?.layer }
  private static func picture(_ beside: CALayer?) -> CGImage? {
    guard let it = beside?.sublayers?.first?.contents, CFGetTypeID(it as CFTypeRef) == CGImage.typeID else { return nil }
    return (it as! CGImage)
  }
  private var picture: CGImage? { Self.picture(beside) }
  override func viewWillMove(toWindow next: NSWindow?) {
    super.viewWillMove(toWindow: next)
    guard next == nil else { return }
    watching = nil
    beside?.removeAnimation(forKey: "cover")
    drop()
  }
  private func watch() {
    guard cover != "", window != nil, watching == nil, let inside = beside?.sublayers?.first else { return }
    look()
    watching = inside.observe(\.contents) { [weak self] _, _ in MainActor.assumeIsolated { self?.look() } }
  }
  private func drop() {
    held?.removeFromSuperlayer()
    (held, blank) = (nil, false)
  }
  /// Exact reuses these, so the picture beside this one can be another cover's until everything has its new place.
  private func look() {
    guard cover != "", window != nil, let beside else { return }
    guard picture == nil else {
      if blank { beside.add(Self.fade(from: beside.presentation()?.opacity ?? 0, after: 0), forKey: "cover") }
      drop()
      DispatchQueue.main.async { [weak self] in
        guard let self, self.window != nil, let picture = self.picture else { return }
        Self.had.setObject(picture, forKey: self.cover as NSString, cost: picture.bytesPerRow * picture.height)
      }
      return
    }
    guard held == nil, !blank else { return }
    if let last = Self.had.object(forKey: cover as NSString) {
      let one = CALayer()
      (one.contents, one.contentsGravity, one.masksToBounds, one.cornerRadius) = (last, .resizeAspectFill, true, round)
      one.actions = ["position": NSNull(), "bounds": NSNull()]
      one.frame = bounds
      beside.addSublayer(one)
      held = one
    } else {
      // One that takes longer still shows its empty place.
      if Table.calm { return }
      beside.add(Self.fade(from: 0, after: 0.15), forKey: "cover")
      blank = true
    }
  }
  private static func fade(from: Float, after: Double) -> CABasicAnimation {
    let one = CABasicAnimation(keyPath: "opacity")
    (one.fromValue, one.toValue, one.duration, one.fillMode) = (from, 1, 0.18, .backwards)
    one.beginTime = CACurrentMediaTime() + after
    return one
  }
  override func layout() {
    super.layout()
    watch()
    held?.frame = bounds
  }
}

/// A picture of the window as it was, with the book on it. A click or a key takes it away. On its way back there’s no picture,
/// and the click goes to what’s underneath.
final class Table: Sheet {
  static var calm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion || NSWorkspace.shared.isVoiceOverEnabled }
  let board = MTKView()
  let cover: String, back: Bool
  var pressed: () -> Void = {}
  /// The window is going round the page, and the picture goes with it.
  var giving = false
  private var keys: Any?

  init?(over view: NSView, cover: String, back: Bool, chip: MTLDevice) {
    guard let all = view.window?.contentView, let photo = all.bitmapImageRepForCachingDisplay(in: all.bounds) else { return nil }
    if !back { all.cacheDisplay(in: all.bounds, to: photo) }
    (self.cover, self.back) = (cover, back)
    super.init(frame: all.bounds)
    wantsLayer = true
    (layerContentsPlacement, layerContentsRedrawPolicy) = (.scaleProportionallyToFill, .never)
    layer?.masksToBounds = true
    if !back { layer?.contents = photo.cgImage }
    setAccessibilityElement(false)
    (board.device, board.colorPixelFormat, board.depthStencilPixelFormat, board.sampleCount) = (chip, .bgra8Unorm, .depth32Float, 4)
    (board.clearColor, board.preferredFramesPerSecond) = (MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0), 120)
    board.layer?.isOpaque = false
    board.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
    board.frame = bounds
    board.autoresizingMask = [.width, .height]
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
  override func resizeSubviews(withOldSize old: NSSize) { if giving { super.resizeSubviews(withOldSize: old) } else { pressed() } }
  override func viewDidMoveToSuperview() {
    super.viewDidMoveToSuperview()
    autoresizingMask = [.width, .height]
  }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { !back && frame.contains(point) && keys != nil ? self : nil }
  override func mouseDown(with event: NSEvent) { pressed() }
  override func scrollWheel(with event: NSEvent) {}
}

extension Slips {
  private static var after: (() -> Void)?
  /// The page is back, or it's covered.
  static func settle() {
    after?()
    after = nil
  }
  /// AppKit hides the layer after it says so, so this puts it back at the end of the same turn, before anything's drawn.
  static func linger(_ page: NSView) {
    settle()
    var pictures: [(CALayer, Any)] = [], icons: [(CALayer, CALayer)] = [], left = page.layer.map { [$0] } ?? []
    while let one = left.popLast() {
      if let picture = one.contents { pictures.append((one, picture)) }
      for part in one.sublayers ?? [] {
        if one.delegate is NSView, !(part.delegate is NSView) { icons.append((one, part)) }
        left.append(part)
      }
    }
    let last = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, false, 0) { [weak page] _, _ in
      MainActor.assumeIsolated {
        guard let page, page.isHidden, let layer = page.layer, let beside = page.superview?.subviews,
              beside.contains(where: { !$0.isHidden && $0.bounds.width > 1 && ($0.layer?.zPosition ?? 0) > layer.zPosition }) else { return }
        let gone = pictures.filter { $0.0.contents == nil }, off = icons.filter { $0.1.superlayer == nil }
        still {
          for (one, picture) in gone { one.contents = picture }
          for (one, part) in off { one.addSublayer(part) }
          layer.isHidden = false
        }
        var over = false
        let end = { [weak page] in
          guard !over else { return }
          over = true
          still {
            for (one, part) in off where part.superlayer === one { part.removeFromSuperlayer() }
            for (one, picture) in gone where one.contents as AnyObject === picture as AnyObject { one.contents = nil }
            if let page, page.isHidden { page.layer?.isHidden = true }
          }
        }
        after = end
        Task { @MainActor in
          try? await Task.sleep(for: .milliseconds(600))
          end()
        }
      }
    }
    CFRunLoopAddObserver(CFRunLoopGetMain(), last, .commonModes)
  }
  private static func still(_ change: () -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    change()
    CATransaction.commit()
  }
}

extension Strip {
  var there: Bool { slip.window != nil && !slip.isHiddenOrHasHiddenAncestor }
}
extension NSScrollView {
  /// The part of it that's on the screen, in its own places.
  var seen: CGRect { convert(contentView.bounds, from: contentView) }
  var ended: Bool { contentView.bounds.maxY >= (documentView?.frame.maxY ?? 0) - 1 }
  /// Somebody's fingers have it.
  var taken: Bool { false }
  /// No, once it's at an end.
  func slide(by y: CGFloat) -> Bool {
    let at = contentView.bounds.origin
    let to = contentView.constrainBoundsRect(CGRect(origin: NSPoint(x: at.x, y: at.y + y), size: contentView.bounds.size)).origin
    guard to.y != at.y else { return abs(y) < 0.5 }
    contentView.scroll(to: to)
    reflectScrolledClipView(contentView)
    return true
  }
  /// What's on it now. Nothing is drawn where there's nothing.
  func drawn() -> CGImage? {
    guard seen.width >= 1, seen.height >= 1, let sheet = bitmapImageRepForCachingDisplay(in: seen) else { return nil }
    cacheDisplay(in: seen, to: sheet)
    return sheet.cgImage
  }
}
