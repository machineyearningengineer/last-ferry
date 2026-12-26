import ExactAppModules
#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

final class LongPage: LocalFerry_LongPage {
  private let page = TiledPage()
  override var view: ExactNativeView { page }
  override func update(_ props: Props) { page.show(props.source) }
}

private final class TiledPage: ExactNativeView {
  private var source = ""
  private var drawing: StripLayer?
  private var pending: Task<Void, Never>?
  func show(_ address: String) {
    guard source != address else { return }
    source = address
    pending?.cancel()
    drawing?.removeFromSuperlayer()
    drawing = nil
    guard let url = URL(string: address) else { return }
    pending = Task { [weak self] in
      guard let picture = await StripLayer.load(url), !Task.isCancelled,
            let self, self.source == address else { return }
      let tiles = StripLayer(picture)
      drawing = tiles
      tiles.frame = bounds
      #if os(macOS)
        wantsLayer = true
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
