import ExactAppModules
import QuartzCore

#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// Says which two colours covers wear, for every one that Ferry draws itself. It draws nothing.
final class CoverColours: LocalFerry_CoverColours {
  private let nothing = First()
  override var view: ExactNativeView { nothing }
  override func update(_ props: Props) { CoverTint.now = props.on ? CoverTint(props.dark, props.light) : nil }
}

/// It's in the window before anything else is, which is the moment to hold the window back.
private final class First: ExactNativeView {
  #if os(macOS)
    override func viewDidMoveToWindow() {
      super.viewDidMoveToWindow()
      if let window { Curtain.shared.hang(window) }
    }
  #endif
}

/// A picture that fills its place, and is never in the way.
private final class Art: ExactNativeView {
  let print = CALayer()
  var placed: () -> Void = {}
  /// How many dots of a cover it takes to fill it.
  private var dots: CGFloat {
    #if os(macOS)
      let scale = window?.backingScaleFactor ?? 2
    #else
      let scale = traitCollection.displayScale
    #endif
    return bounds.height < 1 ? 0 : max(bounds.width, bounds.height) * scale
  }
  var most: Int { dots == 0 ? 0 : dots <= 400 ? 400 : 800 }
  /// The same for one in its own colours, which can be a page as wide as the window.
  var whole: Int { dots == 0 ? 0 : [400, 800, 1600, 3200].first { CGFloat($0) >= dots } ?? 6400 }
  override init(frame: CGRect) {
    super.init(frame: frame)
    (print.contentsGravity, print.masksToBounds, print.minificationFilter) = (.resizeAspectFill, true, .trilinear)
    #if os(macOS)
      wantsLayer = true
      setAccessibilityElement(false)
      layer?.addSublayer(print)
    #else
      (isUserInteractionEnabled, isAccessibilityElement) = (false, false)
      layer.addSublayer(print)
    #endif
  }
  required init?(coder: NSCoder) { nil }
  private func fit() {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    print.frame = bounds
    CATransaction.commit()
    placed()
  }
  #if os(macOS)
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func layout() { super.layout(); fit() }
  #else
    override func layoutSubviews() { super.layoutSubviews(); fit() }
  #endif
}

/// A cover in the theme's two colours. In its own colours it's for a file that's too big for an ordinary picture. A good
/// scan can be.
final class CoverArt: LocalFerry_CoverArt {
  private let art = Art()
  private var cover = "", drawn = "", own = false, tint: CoverTint?, most = 0, load: Task<Void, Never>?, lost: LostMark?
  private let watch = TintWatch()
  override var view: ExactNativeView { art }
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    watch.again = { [weak self] in self?.show() }
    art.placed = { [weak self] in
      guard let self else { return }
      lost?.frame = art.print.bounds
      show()
    }
  }
  override func update(_ props: Props) {
    art.print.cornerRadius = CGFloat(Double(props.round.dropLast(2)) ?? 0)
    art.print.contentsGravity = props.whole ? .resizeAspect : .resizeAspectFill
    (cover, own) = (props.cover, props.own)
    show()
  }
  /// Its colours and its size may only be known after the cover is, so this is asked again when they change.
  private func show() {
    let (new, size, now) = (cover, own ? art.whole : art.most, own ? nil : CoverTint.now)
    guard own || now != nil, size > 0, new != drawn || size > most || now != tint || (art.print.contents == nil && load == nil) else { return }
    load?.cancel()
    // A bigger one of the same cover can take its place when it's ready.
    let same = new == drawn && now == tint, ready = Prints.shared.now(new, most: size, tint: now, big: own)?.image
    (drawn, tint, most, load) = (new, now, size, nil)
    if ready != nil || !same { draw(ready) }
    guard ready == nil, new != "" else { return }
    load = Task { [weak self, own] in
      var ready = await Prints.shared.get(new, most: size, tint: now, big: own), pause = 1
      // Asked for again for as long as it's on the screen, less and less often.
      while ready == nil, !Task.isCancelled, self != nil {
        if !same, !own { self?.lose() }
        pause = min(30, pause * 2)
        try? await Task.sleep(for: .seconds(pause))
        if !Task.isCancelled, self != nil { ready = await Prints.shared.get(new, most: size, tint: now, big: own) }
      }
      guard !Task.isCancelled, let self else { return }
      self.load = nil
      if let ready { self.draw(ready.image) }
    }
  }
  private func lose() {
    guard lost == nil else { return }
    let mark = LostMark("", dark: true, scale: 2)
    mark.frame = art.print.bounds
    art.print.addSublayer(mark)
    lost = mark
  }
  private func draw(_ image: CGImage?) {
    lost?.removeFromSuperlayer()
    lost = nil
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    art.print.contents = image
    CATransaction.commit()
    if own, image != nil { try? emitDrew(drawn) }
  }
  override func destroy() {
    watch.stop()
    art.placed = {}
    load?.cancel()
  }
}
