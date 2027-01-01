import ExactAppModules
import MetalKit

/// A Finder destination follows its pile even when the shelf rearranges.
final class PilePlace: LocalFerry_PilePlace {
  #if os(macOS)
  private let spot = PileSpot()
  override func update(_ props: Props) { spot.pile = props.pile }
  #else
  private let spot = ExactNativeView()
  override func update(_ props: Props) {}
  #endif
  override var view: ExactNativeView { spot }
}

/// Says where a cover is, so its book can be taken from there. It draws nothing.
final class CoverPlace: LocalFerry_CoverPlace {
  private let slip = Slip()
  override var view: ExactNativeView { slip }
  override func update(_ props: Props) { (slip.round, slip.cover) = (CGFloat(Double(props.round.dropLast(2)) ?? 0), props.cover) }
}

/// Says a strip is there. It draws nothing either.
final class StripPlace: LocalFerry_StripPlace {
  private let slip = Slip()
  override var view: ExactNativeView { slip }
  override func update(_ props: Props) { Taken.fade() }
}

/// Every cover on the screen, and the order they came in.
@MainActor enum Slips {
  private static let all = NSHashTable<Slip>.weakObjects()
  private static var count = 0
  /// Drawing the first book needs its shader, which takes a moment to make. It's made before anybody asks.
  static let press = Task.detached(priority: .utility) { Press(samples: 4) }

  static func came(_ slip: Slip) {
    count += 1
    slip.came = count
    all.add(slip)
    _ = press
  }
  /// The newest one that's really there. The shelf is still behind a series, with the same cover on it.
  static func find(_ cover: String) -> Slip? {
    all.allObjects.filter { $0.cover == cover && $0.seen }.max { $0.came < $1.came }
  }
}

/// A book taken off the shelf, or on its way back. It lies over everything while what's underneath gets ready, opens at your
/// page or closes from it, and goes. Whatever happens it takes itself away, and nothing ever waits for it.
@MainActor final class Taken: NSObject, MTKViewDelegate {
  private static var now: Taken?
  /// Who has the pages, for when they're put back.
  private static weak var reader: Stage?
  /// How wide the last cover was for its height, where it was taken from.
  private static var shape: CGFloat = 0.667

  private let press: Press
  private let table: Table
  private var book: Riffle
  private var pictures: [MTLTexture?]
  private let began = CACurrentMediaTime()
  private var opened: Double?
  private var ready = false, plain = false, over = false
  private var coming: Task<Void, Never>?
  /// Only for a book on its way back: how much has been drawn, when it began to close, when the reader was gone, and when it
  /// was shut.
  private let back: Bool
  private var drawn = 0, closing: Double?, gone: Double?, shut: Double?
  private var home: Slip?
  /// How long the cover waits for the page under it. A server takes longer than a disk.
  private var patience: Double { table.cover.hasPrefix(Self.kept) ? 2.5 : 1.2 }

  /// No, if somebody can't see it or doesn't want it, or the cover isn't on the screen.
  static func take(_ cover: String) async -> Bool {
    guard now == nil, !Table.calm, Slips.find(cover) != nil, let press = await Slips.press.value, let picture = await Self.picture(cover, most: 1400, press.chip)?.texture else { return false }
    // It may have been scrolled away since.
    guard now == nil, let slip = Slips.find(cover), let table = Table(over: slip, cover: cover, back: false, chip: press.chip) else { return false }
    let taken = Taken(press, table, picture)
    taken.lie(in: slip)
    // It's a picture of where you were, and drawing is what takes it away. If nothing gets drawn, what you opened still shows.
    Task { try? await Task.sleep(for: .seconds(Riffle.lift + taken.patience + Riffle.open + 0.5)); taken.finish() }
    shape = taken.book.slot.width / max(taken.book.slot.height, 1)
    return true
  }
  /// Closes the book that's being read. Once this has answered, what's underneath can change without being seen.
  static func put(_ cover: String) async -> Bool {
    guard now == nil, !Table.calm, reader?.spread != nil, let press = await Slips.press.value, let picture = await Self.picture(cover, most: 1400, press.chip)?.texture else { return false }
    guard now == nil, let reader, let spread = reader.spread, let table = Table(over: reader, cover: cover, back: true, chip: press.chip) else { return false }
    let taken = Taken(press, table, picture)
    let size = CGSize(width: 200 * shape, height: 200)
    taken.book.slot = CGRect(x: table.bounds.midX - size.width / 2, y: table.bounds.midY - size.height / 2, width: size.width, height: size.height)
    taken.coming = Task { taken.ready = await taken.lay(spread, reader.convert(reader.bounds, to: table)) }
    // The first picture is the page exactly as it was. Going back is never held up for longer than you'd notice.
    let late = CACurrentMediaTime() + 0.35
    while taken.drawn < 2, !taken.over, CACurrentMediaTime() < late { try? await Task.sleep(for: .milliseconds(8)) }
    if taken.drawn < 2 { taken.finish() }
    return !taken.over
  }
  private init(_ press: Press, _ table: Table, _ picture: MTLTexture) {
    (self.press, self.table, pictures, back) = (press, table, [picture], table.back)
    book = Riffle()
    book.room = table.bounds.size
    book.cover = Riffle.Face(picture: 0, shape: CGFloat(picture.width) / CGFloat(max(picture.height, 1)))
    super.init()
    Self.now = self
    table.board.delegate = self
    table.pressed = { [weak self] in self?.finish() }
  }
  private func lie(in slip: Slip) {
    (book.slot, book.corner) = (slip.convert(slip.bounds, to: table), slip.round)
    book.hole = table.beside(book.slot, of: slip)
  }

  /// The reader has found your place.
  static func open(on stage: Stage) {
    reader = stage
    guard let now, !now.back, now.opened == nil, stage.spread != nil else { return }
    now.coming?.cancel()
    now.coming = Task { [weak stage] in
      // It has no size until it's been laid out.
      while let stage, stage.window == nil || stage.bounds.width < 1, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(8)) }
      // Its edges have to be known before the book can open onto it.
      await stage?.known()
      guard let stage, let spread = stage.spread, !Task.isCancelled else { return }
      let laid = await now.lay(spread, stage.convert(stage.bounds, to: now.table))
      if laid { now.ready = true } else if !Task.isCancelled { now.finish() }
    }
  }
  /// There's no book to open, so it goes as soon as it's up.
  static func fade() { now?.plain = true }
  /// Prints the pages. No, if the ones on the screen can't be had: without those there's nothing to open at. The others are
  /// only passing.
  private func lay(_ spread: Spread, _ room: CGRect) async -> Bool {
    var slots = spread.slots.map { slot in
      var slot = slot
      slot.page = slot.page?.known
      return slot
    }
    let rtl = spread.rtl
    // A drawing right across an open book is folded down the middle.
    if slots.count == 1, room.width > room.height, let page = slots[0].page, slots[0].half == nil, page.wide >= page.tall {
      slots = [Leaf.Slot(page: page, half: .left, hug: .right), Leaf.Slot(page: page, half: .right, hug: .left)]
    }
    let across = room.width / CGFloat(max(slots.count, 1))
    let frames = slots.enumerated().map { i, slot in slot.frame(in: CGRect(x: room.minX + across * CGFloat(i), y: room.minY, width: across, height: room.height)) }
    guard let some = frames.compactMap({ $0 }).first else { return false }

    var wanted: [(print: String, most: Int)] = []
    func face(_ page: Page?, shape: CGFloat? = nil, part: CGRect = Trim.whole, most: Int) -> Riffle.Face {
      guard let page, page.opens, page.tall > 0, wanted.count + 1 < Press.pictures else { return Riffle.Face() }
      wanted.append((page.print, most))
      return Riffle.Face(picture: wanted.count, part: part, shape: shape ?? CGFloat(page.wide / page.tall))
    }
    // A side with nothing on it is as big as the side beside it.
    let sides = zip(slots, frames).map { slot, frame in
      Riffle.Landing(frame: frame ?? CGRect(x: 2 * room.midX - some.maxX, y: some.minY, width: some.width, height: some.height), face: face(slot.page, shape: slot.shape, part: slot.part, most: 2200))
    }
    let first = slots.compactMap { $0.page?.at }.min() ?? 1
    let cover = table.cover
    var before: [Page] = []
    // A server isn't asked for pages nobody will read.
    for case .pages(let slots) in spread.leaves.map(\.kind) where !slots.contains(where: { StreamPages.online($0.page?.print ?? "") }) { before += slots.compactMap(\.page).filter { $0.opens && $0.at < first && $0.tall > $0.wide && !cover.hasSuffix($0.print) } }
    // A few from all the way through what you've read. A book you've just started still has a blank page to turn.
    let count = min(3, max(1, (before.count + 1) / 2)), few = min(before.count, count * 2)
    // The last sheet lands on the open spread, which already supplies its back.
    let passing = (0..<count * 2).map { face($0 < few && $0 < count * 2 - 1 ? before[$0 * before.count / few] : nil, most: 900) }

    let chip = press.chip
    let tasks = wanted.map { one in Task { await Self.picture(StreamPages.online(one.print) ? one.print : "\(spread.base)/f/\(one.print)", most: one.most, chip) } }
    var all = [pictures.first ?? nil]
    for task in tasks { all.append(await task.value?.texture) }
    guard !over, !Task.isCancelled, sides.allSatisfy({ $0.face.picture.map { all[$0] != nil } ?? true }) else { return false }
    pictures = all
    func known(_ face: Riffle.Face) -> Riffle.Face { face.picture.map { all[$0] != nil } ?? true ? face : Riffle.Face() }
    book.turning = (0..<count).map { (known(passing[$0 * 2]), known(passing[$0 * 2 + 1])) }
    (book.rtl, book.paper) = (rtl, spread.light ? 1 : 0)
    if sides.count > 1 { (book.near, book.far) = rtl ? (sides[0], sides[1]) : (sides[1], sides[0]) } else { book.near = sides.first }
    return true
  }
  /// Nothing writes to it once it's made, so it can go anywhere.
  private struct Print: @unchecked Sendable { let texture: MTLTexture }
  /// A cover that came from a server is a file the app keeps for its screens, and the engine doesn't have it.
  private nonisolated static let kept = "app:/tmp/"
  private nonisolated static func bytes(_ at: String) async -> Data? {
    if StreamPages.online(at) { return try? await StreamPages.shared.bytes(at) }
    guard at.hasPrefix(kept) else {
      guard let url = URL(string: at) else { return nil }
      return try? await URLSession.shared.data(from: url).0
    }
    let file = URL(filePath: NSTemporaryDirectory()).appending(path: Bundle.main.bundleIdentifier ?? "page.lastferry.app").appending(path: at.dropFirst(kept.count))
    return await Waiting.run { try? Data(contentsOf: file) }
  }
  private nonisolated static func picture(_ at: String, most: Int, _ chip: MTLDevice) async -> Print? {
    guard let data = await bytes(at), let image = await unpack(data, most: most) else { return nil }
    return (try? await MTKTextureLoader(device: chip).newTexture(cgImage: image, options: [.SRGB: false, .generateMipmaps: true])).map(Print.init)
  }

  /// Shows what's underneath, from wherever it had got to.
  private func finish() {
    guard !over else { return }
    over = true
    coming?.cancel()
    Self.now = nil
    table.leave()
  }

  func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}
  func draw(in view: MTKView) {
    if back { return drawBack(view) }
    let time = CACurrentMediaTime(), up = time - began
    if opened == nil, ready, up > Riffle.lift { opened = time }
    // A chapter that has to come from somewhere else has its own way of saying so.
    if opened == nil, up > Riffle.lift + (plain ? 0 : patience) { finish() }
    let open = opened.map { min(time - $0, Riffle.open) }
    guard let pass = view.currentRenderPassDescriptor, let drawable = view.currentDrawable else { return }
    press.draw(book.scene(lifted: up, opened: open), pictures, into: pass) { $0.present(drawable) }
    if open == Riffle.open { finish() }
  }
  /// The same picture with the time running backwards, and quicker: you're on your way somewhere else.
  private func drawBack(_ view: MTKView) {
    guard ready, let pass = view.currentRenderPassDescriptor, let drawable = view.currentDrawable else { return }
    let time = CACurrentMediaTime(), quick = 1.5
    if drawn >= 2 {
      if home?.seen != true { home = Slips.find(table.cover) }
      if gone == nil, !(Self.reader?.there ?? false) { gone = time }
      if closing == nil, home != nil || time - began > 0.6 { closing = time }
      if let home { if book.hole.w == 0 || home.convert(home.bounds, to: table) != book.slot { lie(in: home) } }
    }
    let open = max(0, Riffle.open - (closing.map { time - $0 } ?? 0) * quick)
    if open == 0, shut == nil, home != nil, gone != nil { shut = time }
    // Its place on the shelf may have scrolled away.
    if open == 0, shut == nil, time - began > 2 { finish() }
    let up = max(0, Riffle.lift - (shut.map { time - $0 } ?? 0) * quick)
    var scene = book.scene(lifted: up, opened: open)
    // Nobody sees the screens change places underneath.
    scene.air.dark.w = max(scene.air.dark.w, 1 - Float(Riffle.ease((gone.map { time - $0 } ?? 0) / 0.35)))
    press.draw(scene, pictures, into: pass) { $0.present(drawable) }
    drawn += 1
    if up == 0 { finish() }
  }
}
