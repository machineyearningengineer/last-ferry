import CoreGraphics
import Foundation
import Vision
#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// Where the words are on the pages of a strip, so a press can end clear of them. It's all worked out on this device, one
/// page at a time, as soon as a page is ready and before you get to it.
@MainActor final class Bubbles {
  #if os(macOS)
    typealias Page = NSView
  #else
    typealias Page = UIView
  #endif
  static let shared = Bubbles()
  /// The lines on each page, in widths of that page.
  private var found: [String: [CGRect]] = [:]
  private let pages = NSMapTable<Page, NSString>.weakToStrongObjects()
  private var last: Task<Void, Never>?

  /// It's given the page as it came, and never one that's been unpacked, because only a few of those can be kept at once.
  func read(_ picture: CGImage, of address: String, on page: Page) {
    pages.setObject(address as NSString, forKey: page)
    guard found[address] == nil else { return }
    last = Task(priority: .utility) { [weak self, weak page, before = last] in
      await before?.value
      // You may have gone past it by now.
      guard let self, let page, self.pages.object(forKey: page) as String? == address, self.found[address] == nil else { return }
      let lines = await Task.detached(priority: .utility) { Self.lines(in: picture) }.value
      if self.found.count > 400 { self.found = [:] }
      self.found[address] = lines
    }
  }
  /// Every line on the pages inside this view, placed in it.
  func lines(in view: Page) -> [CGRect] {
    var all: [CGRect] = []
    for case let page as Page in pages.keyEnumerator() where page.window != nil && page.isDescendant(of: view) {
      guard let address = pages.object(forKey: page) as String?, let lines = found[address] else { continue }
      let at = page.convert(page.bounds, to: view)
      all += lines.map { CGRect(x: at.minX + $0.minX * at.width, y: at.minY + $0.minY * at.width, width: $0.width * at.width, height: $0.height * at.width) }
    }
    return all
  }

  /// A very long page is looked at in parts, because small words are lost when all of it is shrunk at once.
  nonisolated static func lines(in picture: CGImage) -> [CGRect] {
    let wide = CGFloat(picture.width), part = picture.width * 2, over = picture.width * 3 / 8
    guard part > 0 else { return [] }
    var all: [CGRect] = [], y = 0
    while y < picture.height {
      let tall = min(part, picture.height - y)
      autoreleasepool {
        guard let piece = picture.cropping(to: CGRect(x: 0, y: y, width: picture.width, height: tall)) else { return }
        let ask = VNDetectTextRectanglesRequest()
        try? VNImageRequestHandler(cgImage: piece).perform([ask])
        for box in (ask.results ?? []).map(\.boundingBox) {
          all.append(CGRect(x: box.minX, y: (CGFloat(y) + (1 - box.maxY) * CGFloat(tall)) / wide, width: box.width, height: box.height * CGFloat(tall) / wide))
        }
      }
      if y + tall >= picture.height { break }
      y += part - over
    }
    // Specks are texture in the drawing.
    return all.filter { $0.height > 0.012 && $0.width > 0.02 }
  }

  /// Lines that belong together, top to bottom. A bubble that runs over from one page to the next is one, and so is a line
  /// that was found twice.
  nonisolated static func together(_ lines: [CGRect]) -> [[CGRect]] {
    var groups: [[CGRect]] = []
    for line in lines.sorted(by: { $0.minY < $1.minY }) {
      let mine = groups.indices.filter { n in
        groups[n].contains { $0.maxY + min($0.height, line.height) > line.minY && $0.minX < line.maxX && line.minX < $0.maxX }
      }
      guard let first = mine.first else { groups.append([line]); continue }
      groups[first].append(line)
      for other in mine.dropFirst().reversed() { groups[first] += groups.remove(at: other) }
    }
    return groups
  }
  /// How wide a page is drawn. Looking closer makes it wider than the screen, and the bubbles with it.
  nonisolated static func page(across: CGFloat, share: Double, closer: CGFloat) -> CGFloat { across * share * closer }
  /// What a press should end clear of, measured from `top`. Anything that takes up most of the screen is gone back to line
  /// by line, since it can't be kept whole.
  nonisolated static func blocks(_ lines: [CGRect], from top: CGFloat, tall: CGFloat, wide: CGFloat) -> [Pace.Block] {
    together(lines).flatMap { group -> [Pace.Block] in
      let low = group.map(\.minY).min()!, high = group.map(\.maxY).max()!
      if high - low <= tall * 0.6 {
        // The bubble itself is drawn well outside its words.
        return [.init(top: low - top, bottom: high - top, round: wide * 0.09 + (high - low) * 0.4)]
      }
      return group.filter { $0.height <= tall * 0.3 }.map { .init(top: $0.minY - top, bottom: $0.maxY - top, round: 0) }
    }
  }
}
