import ExactAppModules

#if os(macOS)
  import AppKit

  /// What you take hold of to give one side more room. The screen draws the line and decides where it ends up.
  private final class Handle: ExactNativeView {
    var slid: (Double) -> Void = { _ in }, settled: (String) -> Void = { _ in }
    /// It lies across, so it goes up and down.
    var flat = false
    private var moved = false
    /// How far from the middle of the line it was taken, so the line doesn't jump to the pointer.
    private var off = 0.0

    override func resetCursorRects() { addCursorRect(bounds, cursor: flat ? .resizeUpDown : .resizeLeftRight) }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) {
      moved = false
      let middle = convert(NSPoint(x: bounds.midX, y: bounds.midY), to: nil)
      off = flat ? event.locationInWindow.y - middle.y : event.locationInWindow.x - middle.x
      if event.clickCount == 2 { settled("back") }
    }
    override func mouseDragged(with event: NSEvent) {
      guard let room = window?.contentView?.bounds.size, room.width > 0, room.height > 0 else { return }
      moved = true
      // A Mac counts up from the bottom, and the screen counts down from the top.
      slid(flat ? 100 - (event.locationInWindow.y - off) / room.height * 100 : (event.locationInWindow.x - off) / room.width * 100)
    }
    override func mouseUp(with event: NSEvent) { if moved { settled("") } }
  }
#else
  import UIKit

  /// What you take hold of to give one side more room. The screen draws the line and decides where it ends up.
  private final class Handle: ExactNativeView {
    var slid: (Double) -> Void = { _ in }, settled: (String) -> Void = { _ in }
    /// It lies across, so it goes up and down.
    var flat = false

    private var off = 0.0

    override func didMoveToWindow() {
      super.didMoveToWindow()
      if gestureRecognizers?.isEmpty != false { addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(pulled))) }
    }
    @objc private func pulled(_ pan: UIPanGestureRecognizer) {
      guard let window, window.bounds.width > 0 else { return }
      let (at, gone, middle) = (pan.location(in: window), pan.translation(in: window), convert(CGPoint(x: bounds.midX, y: bounds.midY), to: window))
      switch pan.state {
      case .began: off = flat ? at.y - gone.y - middle.y : at.x - gone.x - middle.x
      case .changed: slid(flat ? (at.y - off) / window.bounds.height * 100 : (at.x - off) / window.bounds.width * 100)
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
  override func update(_ props: Props) {
    guard handle.flat != props.flat else { return }
    handle.flat = props.flat
    #if os(macOS)
      handle.window?.invalidateCursorRects(for: handle)
    #endif
  }
}
