import ExactAppModules
import QuartzCore
#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// Moves the strip at that pace, one frame at a time. It only ever says how much further, so the list can lay pages out above
/// you meanwhile.
@MainActor final class Stride: NSObject {
  private let strip: Strip
  private weak var list: Scroller?
  private var pace = Pace(), link: CADisplayLink?, last = 0.0
  /// The key that's down is repeating.
  var repeating = false { didSet { if !repeating { pace.free() } } }
  init(_ strip: Strip) { self.strip = strip }

  /// `part` is how much of the screen one press goes, less than nothing for back.
  func press(_ part: Double) {
    guard part != 0, let list = strip.slip.list(strip.list) else { return }
    let tall = list.seen.height
    if Table.calm { return _ = list.slide(by: part * tall) }
    self.list = list
    pace.press(part * tall, tall: tall, at: CACurrentMediaTime(), held: repeating)
    guard link == nil else { return }
    last = CACurrentMediaTime()
    #if os(macOS)
      link = list.displayLink(target: self, selector: #selector(step))
    #else
      link = CADisplayLink(target: self, selector: #selector(step))
      link?.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
    #endif
    link?.add(to: .main, forMode: .common)
  }
  func stop() {
    pace.stop()
    link?.invalidate()
    link = nil
  }
  @objc private func step() {
    let now = CACurrentMediaTime(), time = now - last
    last = now
    guard let list, list.window != nil, strip.there, !list.taken else { return stop() }
    if repeating, list.window?.isKeyWindow != true { repeating = false }
    let moved = list.slide(by: pace.go(time, at: now))
    // At the end there may be more in a moment, if the key's still down.
    if pace.still || !moved && !pace.held { stop() }
  }
}
