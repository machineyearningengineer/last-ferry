import CoreText
import ImageIO
import QuartzCore

/// The pages you could go to, standing over the route like keys: the one under your pointer is up, and the ones beside it
/// are lower. They slide as you go along, and are ready before you get to them.
@MainActor final class Peek {
  struct Look: Equatable { var night, pale: CGColor, font: CTFont, scale: CGFloat, corner: CGFloat }
  /// How big one page is when it's up.
  nonisolated static let size = CGSize(width: 136, height: 200)
  private nonisolated static let low: CGFloat = 0.66, apart: CGFloat = 8, beside = 2

  let root = CALayer()
  var calm: () -> Bool = { false }
  /// Where it may stand, in the same measure as `at`.
  var room: () -> ClosedRange<CGFloat> = { 0...0 }
  private let tag = CALayer(), number = CATextLayer()
  private var look: Look?, rtl = false, base = ""
  /// The pages you'd see together, in order.
  private(set) var stops: [[Page]] = []
  private var absent: Set<Int> = []
  private var cards: [Int: Card] = [:], now: Int?
  /// Which one is up. It's between two of them while a pointer goes from one to the other, and both are half up.
  private var focus: CGFloat = 0
  /// Where a pointer came onto the pages, and which one was up. Where it goes from there is always measured from here.
  private var start: (x: CGFloat, focus: CGFloat)?
  let small = Small()

  /// One stop on it: a page, or the two you'd see together.
  private final class Card {
    let layer = CALayer(), shade = CALayer(), sheets: [CALayer]
    init(_ pages: Int) {
      sheets = (0..<pages).map { _ in CALayer() }
      layer.masksToBounds = true
      sheets.forEach(layer.addSublayer)
      layer.addSublayer(shade)
    }
  }

  init() {
    (number.alignmentMode, number.truncationMode) = (.center, .none)
    tag.addSublayer(number)
    tag.zPosition = 2
    root.addSublayer(tag)
    root.opacity = 0
    small.came = { [weak self] page in self?.came(page) }
  }

  func paint(_ new: Look) {
    guard new != look else { return }
    look = new
    plainly {
      tag.backgroundColor = new.night
      (number.foregroundColor, number.font, number.fontSize) = (new.pale, new.font, 15)
      for part in [tag, number] { part.contentsScale = new.scale }
      for (at, card) in cards { dress(card, at) }
    }
  }
  /// `near` is the page you're on. The ones around it are made ready first.
  func show(stops new: [[Page]], base: String, absent: Set<Int>, rtl: Bool, near: Int) {
    let other = base != self.base || new.map { $0.map(\.print) } != stops.map { $0.map(\.print) }
    (stops, self.base, self.absent, self.rtl) = (new, base, absent, rtl)
    if other {
      cards.values.forEach { $0.layer.removeFromSuperlayer() }
      (cards, now) = ([:], nil)
      root.opacity = 0
    }
    small.want(new.joined().filter { $0.opens && !absent.contains($0.at) }.map { .init(at: $0.at, from: from($0)) }, near: near)
  }
  private func from(_ page: Page) -> String { page.print.hasPrefix("online/") ? page.print : "\(base)/f/\(page.print)" }

  /// The pointer is over this page, here. Nothing, once it has gone.
  func point(_ page: Int?, x: CGFloat) {
    guard let page, look != nil, let stop = stops.firstIndex(where: { $0.contains { $0.at == page } }) else {
      guard now != nil else { return }
      now = nil
      glide(Move.cast) { root.opacity = 0 }
      return
    }
    let was = now.map { _ in focus }
    (now, focus, start) = (stop, CGFloat(stop), nil)
    small.near = page
    plainly {
      root.removeAnimation(forKey: "position")
      root.position.x = inside(x, stop)
    }
    guard was != focus else { return }
    // New ones come in from the side they're on. A long jump is a short slide all the same.
    lay(from: was.map { max(focus - 2, min(focus + 2, $0)) } ?? focus, fresh: was == nil)
    glide(was == nil ? Move.give : Move.dock) { arrange() }
  }
  /// The pointer goes along the pages themselves. They hardly move: each one rises as it gets there and sinks as it leaves, so
  /// the one under it is always the one that's up. This is the page it's on.
  func slide(_ x: CGFloat) -> Int? {
    guard let was = now else { return nil }
    let from = start ?? (root.position.x, focus)
    start = from
    // As far as the pointer has gone, counted in pages.
    let goal = inside(x, was)
    var left = abs(goal - from.x), at = from.focus
    let way: CGFloat = (goal > from.x) != rtl ? 1 : -1
    while left > 0 {
      let next = way > 0 ? at.rounded(.down) + 1 : at.rounded(.up) - 1
      guard next >= 0, next <= CGFloat(stops.count - 1) else { break }
      let gap = apart(Int(min(at.rounded(.down), next))), most = abs(next - at) * gap
      if most > left { at += way * left / gap } else { at = next }
      left = max(0, left - most)
    }
    let stop = Int(at.rounded()), page = stops[stop][0].at
    let gone = abs(goal - from.x) - left
    (now, small.near) = (stop, page)
    let before = focus
    focus = at
    lay(from: before, fresh: false)
    glide(Move.give) {
      root.position.x = from.x + (goal > from.x ? gone : -gone)
      arrange()
    }
    return page
  }
  /// The one that's up stays in the window.
  private func inside(_ x: CGFloat, _ stop: Int) -> CGFloat {
    let wide = Self.size.width * CGFloat(stops[stop].count) / 2, room = room()
    return room.upperBound - room.lowerBound > wide * 2 ? min(room.upperBound - wide, max(room.lowerBound + wide, x)) : x
  }
  /// The cards there should be now, and its number.
  private func lay(from: CGFloat, fresh: Bool) {
    guard let now else { return }
    plainly {
      if fresh { cards.values.forEach { $0.layer.removeFromSuperlayer() }; cards = [:] }
      for at in cards.keys where abs(at - now) > Self.beside + 2 { cards.removeValue(forKey: at)?.layer.removeFromSuperlayer() }
      let first = max(0, Int(focus.rounded(.down)) - Self.beside), last = min(stops.count - 1, Int(focus.rounded(.up)) + Self.beside)
      for at in first...last where cards[at] == nil {
        let card = Card(stops[at].count)
        cards[at] = card
        root.addSublayer(card.layer)
        dress(card, at)
        place(card, at, from: from)
      }
      let pages = stops[now].map(\.at)
      number.string = pages.count > 1 ? "\(pages.min()!)–\(pages.max()!)" : "\(pages[0])"
      let size = number.preferredFrameSize(), across = max(28, size.width + 20)
      tag.bounds.size = CGSize(width: across, height: 28)
      tag.position.y = -8 - 14
      if fresh { tag.position.x = 0 }
      tag.cornerRadius = tag.bounds.height / 2
      number.frame = CGRect(x: 0, y: (28 - size.height) / 2, width: across, height: size.height)
    }
  }
  private func arrange() {
    root.opacity = 1
    for (at, card) in cards { place(card, at, from: focus) }
    if let now { tag.position.x = middle(now, from: focus) }
  }

  /// What's at a point, in the same measure as `x`. The space between two pages, and down to the route, still counts as being
  /// here. A page with only its number has nothing to press.
  func spot(_ at: CGPoint) -> Helm.Spot {
    guard let now else { return .away }
    let at = CGPoint(x: at.x - root.position.x, y: at.y - root.position.y)
    let shown = cards.filter { abs($0.key - now) <= Self.beside && known($0.key) }
    guard shown[now] != nil, let left = shown.values.map(\.layer.frame.minX).min(), let right = shown.values.map(\.layer.frame.maxX).max() else { return .away }
    // As high as the one that's up, all the way along, or going from one to the next would put them all away.
    guard at.x >= left, at.x <= right, at.y >= -Self.size.height, at.y <= -root.position.y else { return .away }
    if at.y <= 0, let (stop, card) = shown.first(where: { $0.value.layer.frame.minX <= at.x && at.x <= $0.value.layer.frame.maxX }) {
      let pages = stops[stop], frame = card.layer.frame
      let along = min(pages.count - 1, Int((at.x - frame.minX) / frame.width * CGFloat(pages.count)))
      return .page(pages[rtl ? pages.count - 1 - along : along].at)
    }
    return .between
  }
  /// Something read from a server has only its number, unless you've already had the page.
  private func known(_ at: Int) -> Bool { stops[at].contains { small.now(from($0)) != nil || !$0.print.hasPrefix("online/") } }

  /// How big a stop is while `from` is up: all of it, or `low`, or on the way.
  private func part(_ at: Int, from: CGFloat) -> CGFloat { 1 - (1 - Self.low) * min(1, abs(CGFloat(at) - from)) }
  private func wide(_ at: Int) -> CGFloat { Self.size.width * CGFloat(stops.indices.contains(at) ? stops[at].count : 1) }
  /// From the middle of this stop to the middle of the next, while one of them is up.
  private func apart(_ at: Int) -> CGFloat { (wide(at) + wide(at + 1)) * (1 + Self.low) / 4 + Self.apart }
  /// Where the middle of a stop is, from the place that's up.
  private func middle(_ at: Int, from: CGFloat) -> CGFloat {
    func step(_ at: Int) -> CGFloat { (wide(at) * part(at, from: from) + wide(at + 1) * part(at + 1, from: from)) / 2 + Self.apart }
    let under = Int(from.rounded(.down)), over = from - CGFloat(under)
    var x = over == 0 ? 0 : -over * step(under)
    if at > under { for i in under..<at { x += step(i) } } else { for i in at..<under { x -= step(i) } }
    return rtl ? -x : x
  }
  /// Where a stop stands while `from` is the one that's up. Its foot is always on the floor.
  private func place(_ card: Card, _ at: Int, from: CGFloat) {
    let part = part(at, from: from), away = abs(CGFloat(at) - from)
    let whole = CGSize(width: Self.size.width * CGFloat(stops[at].count), height: Self.size.height)
    card.layer.bounds = CGRect(origin: .zero, size: whole)
    card.layer.anchorPoint = CGPoint(x: 0.5, y: 1)
    card.layer.position = CGPoint(x: middle(at, from: from), y: 0)
    card.layer.transform = CATransform3DMakeScale(part, part, 1)
    card.layer.zPosition = away <= 0.5 ? 1 : 0
    card.layer.opacity = Float(max(0, min(1, CGFloat(Self.beside) + 1 - away)))
    // The ones beside it are in the dark. They're never see-through, or they'd mix with the page behind.
    card.shade.frame = card.layer.bounds
    card.shade.opacity = Float(away <= 1 ? 0.4 * away : 0.4 + 0.25 * min(1, away - 1))
    for (i, sheet) in card.sheets.enumerated() {
      let along = rtl ? card.sheets.count - 1 - i : i
      sheet.frame = CGRect(x: CGFloat(along) * Self.size.width, y: 0, width: Self.size.width, height: Self.size.height)
    }
  }
  private func dress(_ card: Card, _ at: Int) {
    guard let look else { return }
    card.layer.cornerRadius = look.corner
    let known = known(at)
    (card.layer.backgroundColor, card.shade.backgroundColor) = known ? (look.night, look.night) : (nil, nil)
    for (page, sheet) in zip(stops[at], card.sheets) {
      let image = small.now(from(page))
      (sheet.contents, sheet.contentsGravity, sheet.contentsScale) = (image, .resizeAspect, look.scale)
      // A blank page, until it comes.
      sheet.backgroundColor = image == nil && known ? look.pale.copy(alpha: 0.12) : nil
      sheet.sublayers?.forEach { $0.removeFromSuperlayer() }
      guard !page.opens else { continue }
      let words = CATextLayer()
      (words.string, words.font, words.fontSize, words.foregroundColor) = (Page.cant, look.font, 13, look.pale)
      (words.isWrapped, words.alignmentMode, words.contentsScale) = (true, .center, look.scale)
      words.frame = CGRect(x: 12, y: 60, width: Self.size.width - 24, height: 80)
      sheet.addSublayer(words)
    }
  }
  private func came(_ page: Int) {
    for (at, card) in cards where stops[at].contains(where: { $0.at == page }) { glide(Move.give) { dress(card, at) } }
  }

  private func plainly(_ work: () -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    work()
    CATransaction.commit()
  }
  private func glide(_ move: Move, _ work: () -> Void) {
    CATransaction.begin()
    if calm() { CATransaction.setDisableActions(true) }
    CATransaction.setAnimationDuration(move.time)
    CATransaction.setAnimationTimingFunction(move.curve)
    work()
    CATransaction.commit()
  }
}

/// Small pictures of pages. It makes the ones around `near` first, a few at a time, and keeps them for the next time.
@MainActor final class Small {
  struct Want: Equatable { let at: Int, from: String }
  var came: (Int) -> Void = { _ in }
  var near = 1
  /// Nothing is made while it's away.
  var on = false { didSet { if on { work() } } }
  private static let kept: NSCache<NSString, CGImage> = {
    let all = NSCache<NSString, CGImage>()
    all.totalCostLimit = 48 << 20
    return all
  }()
  /// How many run at once, and how far from you they go. That many fit in what it keeps.
  private nonisolated static let lanes = 3, far = 45
  private var all: [Want] = [], running: Set<String> = [], failed: Set<String> = []

  func now(_ from: String) -> CGImage? { Self.kept.object(forKey: from as NSString) }
  func want(_ new: [Want], near: Int) {
    if new != all { (all, failed) = (new, []) }
    self.near = near
    work()
  }
  private func work() {
    while on, running.count < Self.lanes, let next = all.lazy.filter({ [self] in
      abs($0.at - near) <= Self.far && !running.contains($0.from) && !failed.contains($0.from) && now($0.from) == nil
    }).min(by: { abs($0.at - near) < abs($1.at - near) }) {
      running.insert(next.from)
      Task {
        let image = await Self.make(next.from)
        running.remove(next.from)
        if let image {
          Self.kept.setObject(image, forKey: next.from as NSString, cost: image.bytesPerRow * image.height)
          if all.contains(next) { came(next.at) }
        } else {
          failed.insert(next.from)
        }
        work()
      }
    }
  }
  /// Looking ahead never asks a server for a page. One you've already had is free.
  private static func make(_ from: String) async -> CGImage? {
    let data = StreamPages.online(from) ? await StreamPages.shared.had(from) : await Prints.bytes(from)
    guard let data else { return nil }
    return await top(data)
  }
  /// A long one is only its top, which is where you'd land. All of it would be a sliver.
  nonisolated static func top(_ data: Data) async -> CGImage? {
    guard let file = CGImageSourceCreateWithData(data as CFData, nil),
      let info = CGImageSourceCopyPropertiesAtIndex(file, 0, nil) as? [CFString: Any],
      let wide = info[kCGImagePropertyPixelWidth] as? Double, let tall = info[kCGImagePropertyPixelHeight] as? Double, wide > 0, tall > 0 else { return nil }
    let most = Peek.size.height * 2
    guard tall >= wide * 2 else { return await unpack(data, most: Int(most)) }
    let across = Peek.size.width * 2
    guard let long = await unpack(data, most: Int(min(8192, across * tall / wide))) else { return nil }
    let high = min(long.height, Int(CGFloat(long.width) * most / across))
    // Drawn again, because a cut piece keeps hold of the whole.
    guard let space = long.colorSpace, let paper = CGContext(data: nil, width: long.width, height: high, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: long.bitmapInfo.rawValue) else { return nil }
    paper.draw(long, in: CGRect(x: 0, y: high - long.height, width: long.width, height: long.height))
    return paper.makeImage()
  }
}
