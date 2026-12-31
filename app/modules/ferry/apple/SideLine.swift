import ExactAppModules

#if os(macOS)
  import AppKit

  /// What you take hold of to give one side more room. The screen draws the line and decides where it ends up.
  private final class Handle: ExactNativeView {
    var slid: (Double) -> Void = { _ in }, settled: (String) -> Void = { _ in }
    private var moved = false
    /// How far from the middle of the line it was taken, so the line doesn't jump to the pointer.
    private var off = 0.0

    override func resetCursorRects() { addCursorRect(bounds, cursor: .resizeLeftRight) }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) {
      moved = false
      off = event.locationInWindow.x - convert(NSPoint(x: bounds.midX, y: 0), to: nil).x
      if event.clickCount == 2 { settled("back") }
    }
    override func mouseDragged(with event: NSEvent) {
      guard let wide = window?.contentView?.bounds.width, wide > 0 else { return }
      moved = true
      slid((event.locationInWindow.x - off) / wide * 100)
    }
    override func mouseUp(with event: NSEvent) { if moved { settled("") } }
  }
#else
  import UIKit

  /// What you take hold of to give one side more room. The screen draws the line and decides where it ends up.
  private final class Handle: ExactNativeView {
    var slid: (Double) -> Void = { _ in }, settled: (String) -> Void = { _ in }

    private var off = 0.0

    override func didMoveToWindow() {
      super.didMoveToWindow()
      if gestureRecognizers?.isEmpty != false { addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(pulled))) }
    }
    @objc private func pulled(_ pan: UIPanGestureRecognizer) {
      guard let window, window.bounds.width > 0 else { return }
      switch pan.state {
      case .began: off = pan.location(in: window).x - pan.translation(in: window).x - convert(CGPoint(x: bounds.midX, y: 0), to: window).x
      case .changed: slid((pan.location(in: window).x - off) / window.bounds.width * 100)
      case .ended, .cancelled, .failed: settled("")
      default: break
      }
    }
  }
#endif

final class SideLine: LocalFerry_SideLine {
  private let handle = Handle()
  override var view: ExactNativeView { handle }
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    handle.slid = { [weak self] in try? self?.emitSlid($0) }
    handle.settled = { [weak self] in try? self?.emitSettled($0) }
  }
}
