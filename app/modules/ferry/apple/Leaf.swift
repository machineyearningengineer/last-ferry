import CoreGraphics
import Foundation
import ImageIO

/// One page as the engine described it.
struct Page: Decodable {
  let at: Int
  let print: String
  let wide: Double
  let tall: Double
  /// Whether this version can show it. If not, it's never fetched, and its place says so.
  let opens: Bool
  static let cant = "This version can’t open this yet"
  /// What a screen reader says for it.
  var says: String { opens ? "Page \(at)" : "Page \(at). \(Page.cant)" }
}
enum Side { case left, right }
/// What one leaf of the book shows.
struct Leaf {
  /// A page, or half of a drawing that crosses the middle. `hug` is the side it's pushed against.
  struct Slot {
    var page: Page?
    var half: Side?
    var hug: Side?
    /// What's left without its blank edges.
    var trim = Trim.whole
    /// Which part of the drawing this shows.
    var part: CGRect { half.map { CGRect(x: $0 == .left ? 0 : 0.5, y: 0, width: 0.5, height: 1) } ?? trim }
    /// How wide that part is for its height.
    var shape: CGFloat? { page.flatMap { $0.tall > 0 && $0.wide > 0 ? CGFloat($0.wide / $0.tall) * part.width / part.height : nil } }
    /// Where it goes, as big as it fits.
    func frame(in room: CGRect) -> CGRect? {
      guard let shape else { return nil }
      let size = CGSize(width: min(room.width, room.height * shape), height: min(room.height, room.width / shape))
      let x = switch hug { case .left: room.minX; case .right: room.maxX - size.width; case nil: room.midX - size.width / 2 }
      return CGRect(origin: CGPoint(x: x, y: room.midY - size.height / 2), size: size).integral
    }
  }
  enum Kind {
    case pages([Slot])
    /// Says you've finished, and what's next.
    case end
    /// Turning to this one leaves for another work: 1 for the next, -1 for the one before.
    case beyond(Int)
  }
  let kind: Kind
  var pages: [Int] {
    if case .pages(let slots) = kind { slots.compactMap { $0.page?.at } } else { [] }
  }
  var prints: [String] {
    if case .pages(let slots) = kind { slots.compactMap(\.page).filter(\.opens).map(\.print) } else { [] }
  }

  /// Every leaf in reading order. An open book is `wide`. With `sides`, each side of it is a leaf of its own, because
  /// that's what turns when paper curls.
  static func all(_ rows: [[Page]], wide: Bool, sides: Bool, rtl: Bool, before: Bool, after: Bool) -> [Leaf] {
    let blank = Slot()
    func pair(_ first: Slot, _ second: Slot) -> [Leaf] {
      var (one, two) = (first, second)
      // Pages meet in the middle.
      if one.half == nil { one.hug = rtl ? .left : .right }
      if two.half == nil { two.hug = rtl ? .right : .left }
      return sides ? [Leaf(kind: .pages([one])), Leaf(kind: .pages([two]))] : [Leaf(kind: .pages(rtl ? [two, one] : [one, two]))]
    }
    func open(_ row: [Page]) -> [Leaf] {
      guard let page = row.first else { return [] }
      if row.count > 1 { return pair(Slot(page: page), Slot(page: row[1])) }
      if page.wide >= page.tall {
        let (first, second): (Side, Side) = rtl ? (.right, .left) : (.left, .right)
        return sides
          ? pair(Slot(page: page, half: first, hug: first == .left ? .right : .left), Slot(page: page, half: second, hug: second == .left ? .right : .left))
          : [Leaf(kind: .pages([Slot(page: page)]))]
      }
      return page.at == 1 ? pair(blank, Slot(page: page)) : pair(Slot(page: page), blank)
    }
    func whole(_ kind: Kind) -> [Leaf] { sides ? [Leaf(kind: kind), Leaf(kind: kind)] : [Leaf(kind: kind)] }
    var book = wide ? rows.flatMap(open) : rows.joined().map { Leaf(kind: .pages([Slot(page: $0)])) }
    var end = sides ? [Leaf(kind: .end), Leaf(kind: .pages([blank]))] : [Leaf(kind: .end)]
    // When the last page has nobody beside it, the ending goes there.
    if sides, let last = book.last, last.pages.isEmpty {
      book.removeLast()
      end = [Leaf(kind: .end)]
    }
    return (before ? whole(.beyond(-1)) : []) + book + end + (after ? whole(.beyond(1)) : [])
  }
}

/// A picture that's ready to draw, no bigger than `most` if you say so. Unpacking one takes a while, so it isn't done on the
/// thread that draws.
nonisolated func unpack(_ data: Data, most: Int? = nil) async -> CGImage? {
  await Task.detached(priority: .userInitiated) {
    guard let file = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
    guard let most else { return CGImageSourceCreateImageAtIndex(file, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary) }
    let small = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: most, kCGImageSourceShouldCacheImmediately: true] as CFDictionary
    guard let image = CGImageSourceCreateThumbnailAtIndex(file, 0, small) else { return nil }
    // A small JPEG comes back with its colours in an order Apple's texture loader misreads: gold sails turned blue. This order it reads right.
    let order = CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
    guard let space = CGColorSpace(name: CGColorSpace.sRGB),
      let paper = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: order)
    else { return nil }
    paper.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    return paper.makeImage()
  }.value
}

/// Fetches pages from the engine and gets them ready to draw, so turning never waits for one.
@MainActor final class Pages {
  var base = ""
  private let ready = NSCache<NSString, CGImage>()
  private var coming: [String: Task<CGImage?, Never>] = [:]
  init() { ready.countLimit = 12 }

  /// Leaves out blank edges.
  var trims = false
  private var inked: [String: CGRect] = [:]

  func now(_ print: String) -> CGImage? { trims && inked[print] == nil ? nil : ready.object(forKey: print as NSString) }
  /// The same page without its blank edges, once they're known. Two pages side by side keep theirs, or one would be bigger
  /// than the other.
  func trimmed(_ slots: [Leaf.Slot]) -> [Leaf.Slot] {
    guard trims, slots.count == 1, var slot = slots.first, slot.half == nil, slot.hug == nil, let page = slot.page else { return slots }
    slot.trim = inked[page.print] ?? Trim.whole
    return [slot]
  }
  private func bytes(_ print: String) async -> Data? {
    guard let url = URL(string: "\(base)/f/\(print)") else { return nil }
    return try? await URLSession.shared.data(from: url).0
  }
  func get(_ print: String) async -> CGImage? {
    if let image = await drawn(print) {
      if trims, inked[print] == nil { inked[print] = await Trim.inked(image) }
      return image
    }
    return nil
  }
  private func drawn(_ print: String) async -> CGImage? {
    if let image = ready.object(forKey: print as NSString) { return image }
    let task = coming[print] ?? Task {
      guard let data = await bytes(print) else { return nil }
      return await unpack(data)
    }
    coming[print] = task
    let image = await task.value
    coming[print] = nil
    if let image { ready.setObject(image, forKey: print as NSString) }
    return image
  }
  /// A page that may still be on its way, looked for again for as long as somebody `waits`. `late` is called once, if it
  /// wasn't here the first time.
  func get(_ print: String, waits: () -> Bool, late: () -> Void) async -> CGImage? {
    var told = false
    while waits() {
      if let image = await get(print) { return image }
      if !told { late() }
      told = true
      try? await Task.sleep(for: .milliseconds(400))
    }
    return nil
  }
  /// A cover, small enough for a sail.
  func small(_ print: String) async -> CGImage? {
    guard let data = await bytes(print) else { return nil }
    return await unpack(data, most: 360)
  }
  func soon(_ prints: [String]) { for print in prints where now(print) == nil { Task { _ = await get(print) } } }
}
