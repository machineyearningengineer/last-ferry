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
    if Table.calm {
      var once = Pace()
      once.press(part * tall, tall: tall, at: 0, held: false)
      if !repeating { once.land(on: stops(list), clear: words(list)) }
      return _ = list.slide(by: once.left)
    }
    self.list = list
    pace.press(part * tall, tall: tall, at: CACurrentMediaTime(), held: repeating)
    if !repeating { pace.land(on: stops(list), clear: words(list)) }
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
  /// The tops of the pages near you. One that's much taller than the screen is part of a long drawing, and its edges mean
  /// nothing.
  private func stops(_ list: Scroller) -> [Pace.Stop] {
    let from = list.seen.minY, tall = list.seen.height
    let pages = list.all(named: "page-").map { $0.convert($0.bounds, to: list) }.filter { $0.height > 1 }.sorted { $0.minY < $1.minY }
    return pages.indices.filter { pages[$0].height <= tall * 1.5 }.map { n in
      let at = pages[n].minY - from
      // The room between two pages is nothing to see.
      let bare = at > 0 ? (n > 0 ? pages[n].minY - pages[n - 1].maxY : 0) : (n + 1 < pages.count ? pages[n + 1].minY - pages[n].maxY : 0)
      return .init(at: at, clear: abs(at) - max(0, bare))
    }
  }
  private func words(_ list: Scroller) -> [Pace.Block] {
    let seen = list.seen, lines = Bubbles.shared.lines(in: list).filter { $0.maxY > seen.minY - seen.height * 5 && $0.minY < seen.maxY + seen.height * 5 }
    return Bubbles.blocks(lines, from: seen.minY, tall: seen.height, wide: Bubbles.page(across: seen.width, share: strip.share, closer: list.bigger))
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
