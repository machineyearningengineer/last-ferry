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
  let alt: String?
  static let cant = "This version can’t open this yet"
  /// What a screen reader says for it.
  var says: String {
    let label = opens ? "Page \(at)" : "Page \(at). \(Page.cant)"
    guard let alt, !alt.isEmpty else { return label }
    return "\(label). \(alt)"
  }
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
    var measured: CGFloat? = nil
    var shape: CGFloat? { measured ?? page.flatMap { $0.tall > 0 && $0.wide > 0 ? CGFloat($0.wide / $0.tall) * part.width / part.height : nil } }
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
      if !sides { return [Leaf(kind: .pages([Slot(page: page)]))] }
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

/// Fetches pages from the engine and gets them ready to draw, so turning never waits for one.
@MainActor final class Pages {
  var base = ""
  private let ready = NSCache<NSString, CGImage>()
  private var coming: [String: Task<CGImage?, Never>] = [:]
  /// An online page came, and now its shape is known.
  var shaped: () -> Void = {}
  /// The unpacked pages kept. Ordinary ones all fit, and only a few enormous scans do.
  nonisolated static let room = 384 << 20
  init() { (ready.countLimit, ready.totalCostLimit) = (12, Self.room) }

  /// What's kept on each page. Every leaf that's on the screen hears when it changes.
  private(set) var marks: [PageMark] = []
  private var said = ""
  private(set) var words: [String: PageWords] = [:]
  private let marked = NSHashTable<LeafMarks>.weakObjects()
  func mark(_ text: String) {
    guard text != said else { return }
    said = text
    marks = PageMark.read(text)
    marked.allObjects.forEach { $0.show() }
  }
  func hears(_ leaf: LeafMarks) { marked.add(leaf) }

  /// Leaves out blank edges.
  var trims = false
  private var inked: [String: CGRect] = [:]

  /// Which way it reads. The order of the panels depends on it.
  var rtl = false { didSet { if rtl != oldValue { (panels, seeking) = ([:], []) } } }
  /// The panels on each page it has looked at, first to read first. None means it isn't sure. They're found one page at a
  /// time, after the page is ready, and nothing waits for them.
  private(set) var panels: [String: [CGRect]] = [:]
  /// What finds them, if anybody wants them.
  var finds: (@Sendable (CGImage, Bool) -> [CGRect])?
  var found: (String) -> Void = { _ in }
  private var seeking: Set<String> = [], sought: Task<Void, Never>?
  private func seek(_ print: String, in image: CGImage) {
    guard let finds, panels[print] == nil, seeking.insert(print).inserted else { return }
    let way = rtl
    sought = Task(priority: .utility) { [weak self, before = sought] in
      await before?.value
      guard self?.rtl == way else { return }
      let all = await Task.detached(priority: .utility) { finds(image, way) }.value
      guard let self, rtl == way else { return }
      seeking.remove(print)
      panels[print] = all
      found(print)
    }
  }

  func now(_ print: String) -> CGImage? { trims && inked[print] == nil ? nil : ready.object(forKey: print as NSString) }
  /// The same page without its blank edges, once they're known. Two pages side by side keep theirs, or one would be bigger
  /// than the other.
  func trimmed(_ slots: [Leaf.Slot]) -> [Leaf.Slot] {
    guard trims, slots.count == 1, var slot = slots.first, slot.half == nil, slot.hug == nil, let page = slot.page else { return slots }
    slot.trim = inked[page.print] ?? Trim.whole
    return [slot]
  }
  /// Pages that couldn't be fetched or drawn, which isn't the same as not being here yet.
  private var lost: Set<String> = []
  private func bytes(_ print: String) async -> Data? {
    if StreamPages.online(print) {
      let data = try? await StreamPages.shared.bytes(print)
      if data == nil { lost.insert(print) }
      return data
    }
    guard let url = URL(string: "\(base)/f/\(print)") else { return nil }
    switch await Asked.once(url) {
    case .here(let data): return data
    case .coming: lost.remove(print)
    case .lost: lost.insert(print)
    }
    return nil
  }
  func get(_ print: String) async -> CGImage? {
    if let image = await drawn(print) {
      if trims, inked[print] == nil { inked[print] = await Trim.inked(image) }
      return image
    }
    return nil
  }
  private func drawn(_ print: String) async -> CGImage? {
    if let image = ready.object(forKey: print as NSString) {
      seek(print, in: image)
      return image
    }
    let task = coming[print] ?? Task {
      guard let data = await bytes(print) else { return nil }
      words[print] = await Task.detached { PageWords.read(data) }.value
      let image = await unpack(data)
      if image == nil { lost.insert(print) }
      return image
    }
    coming[print] = task
    let image = await task.value
    coming[print] = nil
    if let image {
      lost.remove(print)
      ready.setObject(image, forKey: print as NSString, cost: image.bytesPerRow * image.height)
      seek(print, in: image)
      if Shapes.shared.add(print, wide: image.width, tall: image.height) { shaped() }
    }
    return image
  }
  /// A page that may still be on its way, looked for again for as long as somebody `waits`. `late` is called once, if it
  /// wasn't here the first time, and `lose` once if it's been asked for four times and isn't just on its way.
  func get(_ print: String, waits: () -> Bool, late: () -> Void, lose: () -> Void) async -> CGImage? {
    var told = false, gone = false, pause = 400, goes = 0
    while waits() {
      if let image = await get(print) { return image }
      if !told { late() }
      told = true
      goes = lost.contains(print) ? goes + 1 : 0
      if goes == 4, !gone { lose(); gone = true }
      // Our own engine can be asked often. Somebody's server is given longer each time.
      if StreamPages.online(print) { pause = min(30_000, pause * 3) }
      try? await Task.sleep(for: .milliseconds(pause))
    }
    return nil
  }
  /// A cover, small enough for a sail.
  func small(_ print: String) async -> CGImage? {
    await Prints.shared.get("\(base)/f/\(print)", most: 360)?.image
  }
  func soon(_ prints: [String]) { for print in prints where now(print) == nil || finds != nil && panels[print] == nil { Task { _ = await get(print) } } }
  /// What's worth having ready: what's on the screen, then what's next, then what you've just left, for as long as they all
  /// fit in `room`.
  nonisolated static func near(_ leaves: [Leaf], _ here: Range<Int>) -> [String] {
    let last = min(leaves.count, here.lowerBound + 6), next = max(here.upperBound, min(last, here.upperBound + 2))
    let order = [here, here.upperBound..<next, max(0, here.lowerBound - 2)..<here.lowerBound, next..<max(next, last)]
    var held = 0.0, all: [String] = []
    for i in order.joined() {
      guard case .pages(let slots) = leaves[i].kind else { continue }
      for page in slots.compactMap(\.page) where page.opens {
        held += min(page.wide * page.tall, Double(Dots.full)) * 4
        guard here.contains(i) || held <= Double(room) else { return all }
        all.append(page.print)
      }
    }
    return all
  }
  /// Gets what's near the leaves you're on ready. A server's pages only come a few ahead, and after the ones on the screen,
  /// because each is a question to somebody else's computer. `still` says whether you're on the same ones.
  func around(_ leaves: [Leaf], _ here: Range<Int>, still: @escaping () -> Bool) {
    let shown = leaves[here].flatMap(\.prints)
    guard shown.contains(where: StreamPages.online) else {
      return soon(Self.near(leaves, here))
    }
    let next = leaves[here.upperBound..<min(leaves.count, here.upperBound + 2 * here.count)].flatMap(\.prints)
    Task {
      for print in shown where await get(print) == nil { return }
      if still() { soon(next) }
    }
  }
}

/// What's kept on one page of the book, over the part of it that shows.
@MainActor final class LeafMarks: NSObject {
  let layer = MarkLayer()
  private let page: Page, pages: Pages
  init(_ page: Page, _ pages: Pages) {
    (self.page, self.pages) = (page, pages)
    super.init()
    pages.hears(self)
    show()
  }
  func show() {
    layer.words = pages.words[page.print] ?? PageWords()
    layer.marks = pages.marks.filter { $0.page == page.at }
  }
  func fit(_ slot: Leaf.Slot, in bounds: CGRect) { (layer.part, layer.frame) = (slot.part, bounds) }
}

/// What the reader shows: the pages on the screen from left to right, and every page there is.
struct Spread {
  var slots: [Leaf.Slot], leaves: [Leaf]
  var rtl: Bool, light: Bool, base: String
  /// How much closer pressing twice goes. One page with room beside it fills the width, so its words are as big as they can be
  /// and you only move down.
  func closer(in room: CGRect) -> (by: CGFloat, middle: CGFloat?) {
    guard slots.count == 1, let page = slots.first?.frame(in: room), page.width > 0, room.width / page.width > 1.2 else { return (2, nil) }
    return (min(4, room.width / page.width), page.midX)
  }
  /// Where a part of a page is on the screen, as it fits. `part` is from 0 to 1 of the whole drawing. Nothing, if none of it is
  /// here.
  func place(of page: Int, _ part: CGRect, in room: CGRect) -> CGRect? {
    let across = room.width / CGFloat(max(slots.count, 1))
    let found = slots.enumerated().compactMap { i, slot -> CGRect? in
      guard slot.page?.at == page, let at = slot.frame(in: CGRect(x: room.minX + across * CGFloat(i), y: room.minY, width: across, height: room.height)) else { return nil }
      let here = part.intersection(slot.part)
      guard !here.isNull, here.width > 0, here.height > 0 else { return nil }
      return CGRect(
        x: at.minX + (here.minX - slot.part.minX) / slot.part.width * at.width, y: at.minY + (here.minY - slot.part.minY) / slot.part.height * at.height,
        width: here.width / slot.part.width * at.width, height: here.height / slot.part.height * at.height)
    }
    // A drawing across both sides is in two halves.
    return found.first.map { found.dropFirst().reduce($0) { $0.union($1) } }
  }
  /// How close a page can be looked at by itself. A dot of it is never drawn bigger than a point and a half.
  func stands(_ page: Int, in room: CGRect) -> CGFloat {
    guard let page = slots.compactMap(\.page).first(where: { $0.at == page }), page.tall > 0, let whole = place(of: page.at, Trim.whole, in: room), whole.height > 0 else { return 4 }
    let trim = slots.first { $0.page?.at == page.at }?.part.height ?? 1
    return max(1, 1.5 * page.tall * trim / whole.height)
  }
  /// The page at a point.
  func page(at x: CGFloat, of wide: CGFloat) -> Page? {
    let i = Int(x / max(1, wide) * CGFloat(slots.count))
    return slots.indices.contains(i) ? slots[i].page : nil
  }
}
