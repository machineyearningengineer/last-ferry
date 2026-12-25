import ExactAppModules
import MetalKit

/// Says where a cover is, so its book can be taken from there. It draws nothing.
final class CoverPlace: LocalFerry_CoverPlace {
  private let slip = Slip()
  override var view: ExactNativeView { slip }
  override func update(_ props: Props) { (slip.cover, slip.round) = (props.cover, CGFloat(Double(props.round.dropLast(2)) ?? 0)) }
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

/// A book taken off the shelf. It lies over everything while the reader gets ready underneath, opens at your page, and
/// goes. Whatever happens it takes itself away, and nothing ever waits for it.
@MainActor final class Taken: NSObject, MTKViewDelegate {
  private static var now: Taken?

  private let press: Press
  private let table: Table
  private var book: Riffle
  private var pictures: [MTLTexture?]
  private let began = CACurrentMediaTime()
  private var opened: Double?
  private var ready = false, plain = false, over = false
  private var coming: Task<Void, Never>?

  /// No, if somebody can't see it or doesn't want it, or the cover isn't on the screen.
  static func take(_ cover: String) async -> Bool {
    guard now == nil, !Table.calm, Slips.find(cover) != nil, let press = await Slips.press.value, let picture = await Self.picture(cover, most: 1400, press.chip)?.texture else { return false }
    // It may have been scrolled away since.
    guard now == nil, let slip = Slips.find(cover), let table = Table(over: slip, chip: press.chip) else { return false }
    let taken = Taken(press, table, slip, picture)
    now = taken
    table.board.delegate = taken
    table.pressed = { [weak taken] in taken?.finish() }
    return true
  }
  private init(_ press: Press, _ table: Table, _ slip: Slip, _ picture: MTLTexture) {
    (self.press, self.table, pictures) = (press, table, [picture])
    book = Riffle()
    book.room = table.bounds.size
    book.slot = slip.convert(slip.bounds, to: table)
    book.corner = slip.round
    book.hole = table.beside(book.slot)
    book.cover = Riffle.Face(picture: 0, shape: CGFloat(picture.width) / CGFloat(max(picture.height, 1)))
  }

  /// The reader has found your place. `slots` is what's on the screen, from left to right.
  static func open(_ slots: [Leaf.Slot], of leaves: [Leaf], rtl: Bool, light: Bool, base: String, on stage: ExactNativeView) {
    guard let now, now.opened == nil else { return }
    now.coming?.cancel()
    now.coming = Task { [weak stage] in
      // It has no size until it's been laid out.
      while let stage, stage.window == nil || stage.bounds.width < 1, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(8)) }
      guard let stage, !Task.isCancelled else { return }
      await now.meet(slots, leaves, rtl: rtl, light: light, base: base, stage.convert(stage.bounds, to: now.table))
    }
  }
  /// There's no book to open, so it goes as soon as it's up.
  static func fade() { now?.plain = true }
  private func meet(_ slots: [Leaf.Slot], _ leaves: [Leaf], rtl: Bool, light: Bool, base: String, _ room: CGRect) async {
    var slots = slots
    // A drawing right across an open book is folded down the middle.
    if slots.count == 1, room.width > room.height, let page = slots[0].page, slots[0].half == nil, page.wide >= page.tall {
      slots = [Leaf.Slot(page: page, half: .left, hug: .right), Leaf.Slot(page: page, half: .right, hug: .left)]
    }
    let across = room.width / CGFloat(max(slots.count, 1))
    let frames = slots.enumerated().map { i, slot in slot.frame(in: CGRect(x: room.minX + across * CGFloat(i), y: room.minY, width: across, height: room.height)) }
    guard let some = frames.compactMap({ $0 }).first else { return finish() }

    var wanted: [(print: String, most: Int)] = []
    func face(_ page: Page?, half: Side? = nil, part: CGRect = CGRect(x: 0, y: 0, width: 1, height: 1), most: Int) -> Riffle.Face {
      guard let page, page.tall > 0, wanted.count + 1 < Press.pictures else { return Riffle.Face() }
      wanted.append((page.print, most))
      return Riffle.Face(picture: wanted.count, part: part, shape: CGFloat(page.wide / page.tall) * (half == nil ? 1 : 0.5))
    }
    // A side with nothing on it is as big as the side beside it.
    let sides = zip(slots, frames).map { slot, frame in
      Riffle.Landing(frame: frame ?? CGRect(x: 2 * room.midX - some.maxX, y: some.minY, width: some.width, height: some.height), face: face(slot.page, half: slot.half, part: slot.part, most: 2200))
    }
    let first = slots.compactMap { $0.page?.at }.min() ?? 1
    let cover = table.cover
    var before: [Page] = []
    for case .pages(let slots) in leaves.map(\.kind) { before += slots.compactMap(\.page).filter { $0.at < first && $0.tall > $0.wide && !cover.hasSuffix($0.print) } }
    // A few from all the way through what you've read. A book you've just started still has a blank page to turn.
    let count = min(3, max(1, (before.count + 1) / 2)), few = min(before.count, count * 2)
    let passing = (0..<count * 2).map { face($0 < few ? before[$0 * before.count / few] : nil, most: 900) }

    let chip = press.chip
    let tasks = wanted.map { one in Task { await Self.picture("\(base)/f/\(one.print)", most: one.most, chip) } }
    var all = [pictures.first ?? nil]
    for task in tasks { all.append(await task.value?.texture) }
    guard !over, !Task.isCancelled else { return }
    // Without the page itself there's nothing to open at. The others are only passing.
    guard sides.allSatisfy({ $0.face.picture.map { all[$0] != nil } ?? true }) else { return finish() }
    pictures = all
    func known(_ face: Riffle.Face) -> Riffle.Face { face.picture.map { all[$0] != nil } ?? true ? face : Riffle.Face() }
    book.turning = (0..<count).map { (known(passing[$0 * 2]), known(passing[$0 * 2 + 1])) }
    (book.rtl, book.paper) = (rtl, light ? 1 : 0)
    if sides.count > 1 { (book.near, book.far) = rtl ? (sides[0], sides[1]) : (sides[1], sides[0]) } else { book.near = sides.first }
    ready = true
  }
  /// Nothing writes to it once it's made, so it can go anywhere.
  private struct Print: @unchecked Sendable { let texture: MTLTexture }
  private nonisolated static func picture(_ at: String, most: Int, _ chip: MTLDevice) async -> Print? {
    guard let url = URL(string: at), let data = try? await URLSession.shared.data(from: url).0, let image = await unpack(data, most: most) else { return nil }
    return (try? await MTKTextureLoader(device: chip).newTexture(cgImage: image, options: [.SRGB: false, .generateMipmaps: true])).map(Print.init)
  }

  /// Shows what's underneath, from wherever it had got to.
  private func finish() {
    guard !over else { return }
    over = true
    coming?.cancel()
    Self.now = nil
    table.leave(Riffle.fade)
  }

  func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}
  func draw(in view: MTKView) {
    let time = CACurrentMediaTime(), up = time - began
    if opened == nil, ready, up > Riffle.lift { opened = time }
    // A chapter that has to come from somewhere else has its own way of saying so.
    if opened == nil, up > Riffle.lift + (plain ? 0 : 1.2) { finish() }
    let open = opened.map { min(time - $0, Riffle.open) }
    guard let pass = view.currentRenderPassDescriptor, let drawable = view.currentDrawable else { return }
    press.draw(book.scene(lifted: up, opened: open), pictures, into: pass) { $0.present(drawable) }
    if open == Riffle.open { finish() }
  }
}
