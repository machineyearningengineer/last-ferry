import CoreGraphics
import Foundation
import PDFKit

/// The words on a page and where they are. A page made from a PDF keeps them inside its own picture, in the part of a JPEG
/// that's for comments, so they go wherever the page goes. A page that was only ever a picture has none.
nonisolated struct PageWords: Sendable, Equatable {
  struct Word: Sendable, Equatable {
    var text: String
    /// Out of 10000 of the page, from its top left.
    var box: CGRect
  }
  static let whole: CGFloat = 10_000
  private static let mark = Array("ferry words 1\n".utf8)
  /// More than this on one page isn't words somebody wants to highlight.
  private static let most = 20_000, bytes = 1 << 20
  var all: [Word] = []

  // MARK: In and out of the picture

  /// Where each part of a JPEG starts, up to the picture itself, and how long it is.
  private static func parts(_ jpeg: [UInt8]) -> (all: [(kind: UInt8, body: Range<Int>)], picture: Int)? {
    guard jpeg.starts(with: [0xFF, 0xD8]) else { return nil }
    var at = 2, out: [(UInt8, Range<Int>)] = []
    while at + 4 <= jpeg.count, jpeg[at] == 0xFF {
      let kind = jpeg[at + 1]
      if kind == 0xFF { at += 1; continue }
      if kind == 0xDA { return (out, at) }
      let long = Int(jpeg[at + 2]) << 8 | Int(jpeg[at + 3])
      guard long >= 2, at + 2 + long <= jpeg.count else { return nil }
      out.append((kind, at + 4..<at + 2 + long))
      at += 2 + long
    }
    return nil
  }
  static func read(_ data: Data) -> PageWords {
    let jpeg = [UInt8](data)
    guard let parts = parts(jpeg) else { return PageWords() }
    let mine = parts.all.filter { $0.kind == 0xFE && jpeg[$0.body].starts(with: mark) }
    let text = String(decoding: mine.flatMap { jpeg[$0.body].dropFirst(mark.count) }.prefix(bytes), as: UTF8.self)
    var words = PageWords()
    for line in text.split(separator: "\n").prefix(most) {
      let row = line.split(separator: " ", maxSplits: 4)
      let n = row.prefix(4).compactMap { Double($0) }
      guard row.count == 5, n.count == 4, n.allSatisfy({ (0...Double(whole)).contains($0) }), n[2] > 0, n[3] > 0 else { continue }
      words.all.append(Word(text: String(row[4]), box: CGRect(x: n[0], y: n[1], width: n[2], height: n[3])))
    }
    return words
  }
  /// The same picture, with these in it. Not a dot of it changes.
  func kept(in data: Data) -> Data {
    guard !all.isEmpty, let at = Self.parts([UInt8](data))?.picture else { return data }
    let lines = all.prefix(Self.most).map { "\(Int($0.box.minX)) \(Int($0.box.minY)) \(Int($0.box.width)) \(Int($0.box.height)) \($0.text)\n" }
    var rest = Array(lines.joined().utf8)[...]
    guard rest.count <= Self.bytes else { return data }
    var out = data.prefix(at)
    while !rest.isEmpty {
      let piece = rest.prefix(65_533 - Self.mark.count), long = piece.count + Self.mark.count + 2
      out.append(contentsOf: [0xFF, 0xFE, UInt8(long >> 8), UInt8(long & 255)] + Self.mark + piece)
      rest = rest.dropFirst(piece.count)
    }
    out.append(data.dropFirst(at))
    return out
  }

  // MARK: From a PDF

  /// `drawn` is how the page was put on the picture, and `size` is how big that is.
  static func of(_ page: PDFPage, drawn: CGAffineTransform, size: CGSize) -> PageWords {
    guard let text = page.string as NSString?, text.length > 0, text.length <= bytes else { return PageWords() }
    var out = PageWords()
    func add(_ range: NSRange) {
      guard out.all.count < most, let box = page.selection(for: range)?.bounds(for: page).applying(drawn).standardized,
        !box.isNull, !box.isInfinite else { return }
      // A PDF counts up from the bottom.
      let up = CGRect(x: box.minX / size.width, y: 1 - box.maxY / size.height, width: box.width / size.width, height: box.height / size.height)
      let on = up.intersection(CGRect(x: 0, y: 0, width: 1, height: 1))
      let round = CGRect(x: (on.minX * whole).rounded(.down), y: (on.minY * whole).rounded(.down), width: (on.width * whole).rounded(.down), height: (on.height * whole).rounded(.down))
      if !on.isNull, round.width > 0, round.height > 0 { out.all.append(Word(text: text.substring(with: range), box: round)) }
    }
    var start: Int?
    text.enumerateSubstrings(in: NSRange(location: 0, length: text.length), options: .byComposedCharacterSequences) { one, range, _, _ in
      let one = one ?? "", blank = one.unicodeScalars.allSatisfy { CharacterSet.whitespacesAndNewlines.contains($0) || CharacterSet.controlCharacters.contains($0) }
      if let from = start, blank || close(one) { add(NSRange(location: from, length: range.location - from)); start = nil }
      if blank { return }
      if close(one) { add(range) } else if start == nil { start = range.location }
    }
    if let start { add(NSRange(location: start, length: text.length - start)) }
    return out
  }
  /// Chinese and Japanese have no spaces, so each letter can be chosen on its own.
  private static func close(_ text: String) -> Bool {
    text.unicodeScalars.contains { (0x3000...0x30FF).contains($0.value) || (0x3400...0x9FFF).contains($0.value) || (0xF900...0xFAFF).contains($0.value) || (0xFF00...0xFFEF).contains($0.value) || $0.value >= 0x20000 && $0.value < 0x32000 }
  }

  // MARK: Choosing some

  /// The word at a point, or a hair away from it.
  func at(_ point: CGPoint) -> Int? { all.firstIndex { $0.box.insetBy(dx: -60, dy: -40).contains(point) } }
  /// The nearest word, going by its line first.
  func near(_ point: CGPoint) -> Int? {
    func far(_ box: CGRect) -> CGFloat {
      let down = max(box.minY - point.y, 0, point.y - box.maxY), across = max(box.minX - point.x, 0, point.x - box.maxX)
      return down * 20 + across
    }
    return all.indices.min { far(all[$0].box) < far(all[$1].box) }
  }
  /// One box for each line of them.
  func boxes(_ range: ClosedRange<Int>) -> [CGRect] {
    var out: [CGRect] = []
    for word in all[range] {
      if let last = out.last, min(last.maxY, word.box.maxY) - max(last.minY, word.box.minY) > min(last.height, word.box.height) / 2, word.box.minX >= last.minX {
        out[out.count - 1] = last.union(word.box)
      } else { out.append(word.box) }
    }
    return out
  }
  func says(_ range: ClosedRange<Int>) -> String {
    all[range].reduce(into: "") { text, word in
      let joined = text.isEmpty || Self.close(String(text.suffix(1))) && Self.close(String(word.text.prefix(1)))
      text += (joined ? "" : " ") + word.text
    }
  }
  /// Where these words are now. A publisher can fix a page, and then they may have moved.
  func find(_ quote: String, near box: CGRect) -> [CGRect]? {
    let want = quote.filter { !$0.isWhitespace }
    guard !want.isEmpty else { return nil }
    var best: (far: CGFloat, boxes: [CGRect])?
    for first in all.indices where want.hasPrefix(all[first].text) {
      var text = "", last = first
      while last < all.count, text.count < want.count { text += all[last].text; last += 1 }
      guard text == want else { continue }
      let boxes = boxes(first...last - 1), far = hypot(boxes[0].minX - box.minX, boxes[0].minY - box.minY)
      if best == nil || far < best!.far { best = (far, boxes) }
    }
    return best?.boxes
  }
}
