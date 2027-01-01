import ExactAppModules
#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

final class LongPage: LocalFerry_LongPage {
  private let page = TiledPage()
  override var view: ExactNativeView { page }
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    page.measured = { [weak self] key, ratio in
      try? self?.emitMeasured(PageSize(key: key, ratio: ratio))
    }
  }
  override func update(_ props: Props) { page.show(props.source) }
}

private final class TiledPage: ExactNativeView {
  /// Says how wide a server's page is for its height, once it's here.
  var measured: (String, Double) -> Void = { _, _ in }
  private var source = ""
  private var drawing: CALayer?, lost: LostMark?
  #if os(macOS)
    private var raster: StripRaster?
  #endif
  private var pending: Task<Void, Never>?
  /// Its place says it didn't come, until it does.
  private func lose() {
    guard lost == nil else { return }
    #if os(macOS)
      wantsLayer = true
      let (mark, on) = (LostMark(LostMark.page, dark: true, scale: window?.backingScaleFactor ?? 2), layer)
    #else
      let (mark, on) = (LostMark(LostMark.page, dark: true, scale: traitCollection.displayScale), Optional(layer))
    #endif
    mark.frame = bounds
    on?.addSublayer(mark)
    lost = mark
  }
  func show(_ address: String) {
    guard source != address else { return }
    source = address
    pending?.cancel()
    drawing?.removeFromSuperlayer()
    lost?.removeFromSuperlayer()
    (drawing, lost) = (nil, nil)
    #if os(macOS)
      raster = nil
    #endif
    guard let url = URL(string: address) else { return }
    pending = Task { [weak self] in
      let online = StripLayer.online(url)
      var found = await StripLayer.load(url), pause = 1
      // It's asked for again for as long as it's wanted, less and less often. A server is given longer than our own engine.
      while found == nil, !Task.isCancelled, self != nil {
        // A page that's still on its way hasn't failed.
        if online == nil, case .coming = await Asked.once(url) {} else { self?.lose() }
        pause = min(online == nil ? 8 : 30, pause * (online == nil ? 2 : 3))
        try? await Task.sleep(for: .seconds(pause))
        if !Task.isCancelled, self != nil { found = await StripLayer.load(url) }
      }
      guard let picture = found, !Task.isCancelled, let self, self.source == address else { return }
      Bubbles.shared.read(picture.original, of: address, on: self)
      self.lost?.removeFromSuperlayer()
      self.lost = nil
      if let online {
        Shapes.shared.add(online, wide: picture.original.width, tall: picture.original.height)
        self.measured(online, Double(picture.original.width) / Double(picture.original.height))
        await StreamPages.shared.around(online) { [weak self] key, wide, tall in
          Shapes.shared.add(key, wide: wide, tall: tall)
          Task { @MainActor in self?.measured(key, Double(wide) / Double(tall)) }
        }
      }
      #if os(macOS)
        if let raster = picture.raster {
          self.raster = raster
          wantsLayer = true
          let surface = CALayer()
          surface.frame = bounds
          surface.contents = raster.image
          surface.contentsGravity = online != nil ? .resizeAspect : .resize
          drawing = surface
          Curtain.shared.drawn = true
          layer?.addSublayer(surface)
          return
        }
      #endif
      let tiles = StripLayer(picture)
      drawing = tiles
      tiles.frame = bounds
      #if os(macOS)
        wantsLayer = true
        Curtain.shared.drawn = true
        tiles.contentsScale = window?.backingScaleFactor ?? 2
        layer?.addSublayer(tiles)
      #else
        isUserInteractionEnabled = false
        tiles.contentsScale = traitCollection.displayScale
        layer.addSublayer(tiles)
      #endif
      tiles.setNeedsDisplay()
    }
  }
  private func fit() {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    drawing?.frame = bounds
    lost?.frame = bounds
    CATransaction.commit()
  }
  #if os(macOS)
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func layout() { super.layout(); fit() }
  #else
    override func layoutSubviews() { super.layoutSubviews(); fit() }
  #endif
}
