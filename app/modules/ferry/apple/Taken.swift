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
  private let strip = Strip()
  private lazy var stride = Stride(strip)
  private var presses: Double?
  override var view: ExactNativeView { strip.slip }
  #if os(macOS)
  private nonisolated(unsafe) var hand: Any?
  private var asked: Double?
  private lazy var haul = Haul(strip, stride)
  private lazy var closer = Closer(strip)
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    closer.neared = { [weak self] in try? self?.emitNeared(Nearness(percent: $0, aloud: $1)) }
    haul.twice = { [weak self] event in self.map { $0.closer.twice($0.strip.slip.list($0.strip.list)?.convert(event.locationInWindow, from: nil)) } }
    hand = NSEvent.addLocalMonitorForEvents(matching: [.magnify, .smartMagnify, .scrollWheel]) { [weak self] event in
      self?.closer.felt(event) == true ? nil : event
    }
  }
  deinit { hand.map(NSEvent.removeMonitor) }
  override func destroy() { closer.end() }
  #endif
  override func update(_ props: Props) {
    guard props.list != "" else { return Taken.fade() }
    (strip.list, strip.page, strip.share, strip.paper) = (props.list, Int(props.page), props.share / 100, Paint.read(props.paper, dark: false))
    #if os(macOS)
    closer.begin()
    if let asked, asked != props.near_asks { closer.act(props.near_ask) }
    asked = props.near_asks
    if let presses, presses != props.presses { closer.free() }
    #endif
    if let presses, presses != props.presses { stride.press(props.step) }
    presses = props.presses
    Taken.open(on: strip)
  }
}

/// A strip that's being read: a list of pages down the middle of the reader.
@MainActor final class Strip {
  let slip = Slip()
  var list = "", page = 0, share: CGFloat = 1, paper = CGColor(gray: 0, alpha: 1)
  /// What you can see of it, where that is, and how far down it your page starts.
  struct View { var picture: CGImage, frame: CGRect, top: CGFloat = 0 }

  /// How wide its pages are on the screen.
  private func wide(_ all: Scroller) -> CGFloat { min(all.seen.width, all.seen.width * share * all.bigger) }
  /// The pages as they are now.
  func view(in table: ExactNativeView) -> View? {
    guard let all = slip.list(list), let drawn = all.drawn() else { return nil }
    return view(drawn, all, table)
  }
  /// The same, once it's at your page and everything you'd see there has come.
  func settled(in table: ExactNativeView) -> View? {
    guard let all = slip.list(list), let here = all.find("page-\(page)"), here.bounds.height > 1 else { return nil }
    let window = all.seen, top = here.convert(here.bounds, to: all).minY - window.minY
    guard abs(top) < 2 || all.ended && top > 0, let drawn = all.drawn() else { return nil }
    let wide = wide(all), middle = CGRect(x: window.midX - wide / 2, y: window.minY, width: wide, height: window.height)
    for page in all.all(named: "page-") {
      let at = page.convert(page.bounds, to: all), part = CGRect(x: middle.minX, y: at.minY, width: wide, height: at.height).intersection(middle)
      if part.height >= 1, !part.isNull, !Self.full(drawn, part.offsetBy(dx: -window.minX, dy: -window.minY), of: window.size) { return nil }
    }
    var found = view(drawn, all, table)
    found?.top = top
    return found
  }
  private func view(_ drawn: CGImage, _ all: Scroller, _ table: ExactNativeView) -> View? {
    let window = all.seen, scale = CGFloat(drawn.width) / window.width
    // Whole dots, so that it's as sharp as the strip itself.
    let wide = (wide(all) * scale).rounded(), left = ((CGFloat(drawn.width) - wide) / 2).rounded(.down)
    guard wide >= 1, let space = CGColorSpace(name: CGColorSpace.sRGB),
      let sheet = CGContext(data: nil, width: Int(wide), height: drawn.height, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
    else { return nil }
    sheet.setFillColor(paper)
    sheet.fill(CGRect(x: 0, y: 0, width: Int(wide), height: drawn.height))
    sheet.draw(drawn, in: CGRect(x: -Int(left), y: 0, width: drawn.width, height: drawn.height))
    let frame = CGRect(x: window.minX + left / scale, y: window.minY, width: wide / scale, height: window.height)
    return sheet.makeImage().map { View(picture: $0, frame: all.convert(frame, to: table)) }
  }
  /// Whether all of this part has something drawn on it. A page that hasn't come yet is clear.
  private static func full(_ drawn: CGImage, _ part: CGRect, of size: CGSize) -> Bool {
    let scale = CGFloat(drawn.width) / size.width, side = 12
    var dots = [UInt8](repeating: 0, count: side * side)
    guard let piece = drawn.cropping(to: part.insetBy(dx: min(2, part.width / 4), dy: min(2, part.height / 4)).applying(.init(scaleX: scale, y: scale))) else { return false }
    return dots.withUnsafeMutableBytes { all in
      guard let sheet = CGContext(data: all.baseAddress, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue) else { return false }
      sheet.draw(piece, in: CGRect(x: 0, y: 0, width: side, height: side))
      return all.allSatisfy { $0 > 250 }
    }
  }
}

extension ExactNativeView {
  /// Everything inside this view whose name starts like this.
  func all(named start: String) -> [ExactNativeView] {
    subviews.flatMap { child -> [ExactNativeView] in
      #if os(macOS)
      let called = child.accessibilityIdentifier()
      #else
      let called = child.accessibilityIdentifier ?? ""
      #endif
      return (called.hasPrefix(start) ? [child] : []) + child.all(named: start)
    }
  }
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
  static func inside(_ view: ExactNativeView) -> Slip? { all.allObjects.first { $0.isDescendant(of: view) } }
  /// The newest one that's really there. The shelf is still behind a series, with the same cover on it.
  static func find(_ cover: String) -> Slip? {
    all.allObjects.filter { $0.cover == cover && $0.seen }.max { $0.came < $1.came }
  }
}

/// A book taken off the shelf, or on its way back. It lies over everything while what's underneath gets ready, opens at your
/// page or closes from it, and goes. Whatever happens it takes itself away, and nothing ever waits for it.
@MainActor final class Taken: NSObject, MTKViewDelegate {
  private static var now: Taken?
  static var flying: Bool { now != nil }
  /// Who has the pages, for when they're put back. It's a book or a strip.
  private static weak var reader: Stage?
  private static weak var strip: Strip?
  /// How wide the last cover was for its height, where it was taken from.
  private static var shape: CGFloat = 0.667

  private let press: Press
  private let table: Table
  private var book: Riffle
  private var pictures: [MTLTexture?]
  private let began = CACurrentMediaTime()
  private var opened: Double?
  private var ready = false, plain = false, over = false
  /// The window is changing shape round it, so it stays shut. And how long it has waited for that.
  private var still = false, waited = 0.0
  private var coming: Task<Void, Never>?
  /// Only for a book on its way back: how much has been drawn, when it began to close, when the reader was gone, and when it
  /// was shut.
  private let back: Bool
  private var drawn = 0, closing: Double?, gone: Double?, shut: Double?
  private var home: Slip?
  /// How long the cover waits for the page under it. A server takes longer than a disk.
  private var patience: Double { table.cover.hasPrefix(Prints.own) ? 2.5 : 1.2 }

  /// No, if somebody can't see it or doesn't want it, or the cover isn't on the screen.
  static func take(_ cover: String) async -> Bool {
    guard now == nil, !Table.calm, Slips.find(cover) != nil, let (press, print) = await Self.printed(cover, within: .milliseconds(600)) else { return false }
    // It may have been scrolled away since.
    guard now == nil, let slip = Slips.find(cover), let table = Table(over: slip, cover: cover, back: false, chip: press.chip) else { return false }
    let taken = Taken(press, table, print.texture)
    taken.lie(in: slip)
    taken.finish(after: Riffle.lift + taken.patience + Riffle.open + 1.5)
    shape = taken.book.slot.width / max(taken.book.slot.height, 1)
    return true
  }
  /// Closes the book that's being read. Once this has answered, what's underneath can change without being seen.
  static func put(_ cover: String) async -> Bool {
    guard now == nil, !Table.calm, reader?.spread != nil || strip?.there == true, let (press, print) = await Self.printed(cover, within: .milliseconds(350)) else { return false }
    guard now == nil, let under: ExactNativeView = reader ?? strip?.slip, let table = Table(over: under, cover: cover, back: true, chip: press.chip) else { return false }
    let taken = Taken(press, table, print.texture)
    taken.finish(after: 2 + Riffle.lift + 0.5)
    let size = CGSize(width: 200 * shape, height: 200)
    taken.book.slot = CGRect(x: table.bounds.midX - size.width / 2, y: table.bounds.midY - size.height / 2, width: size.width, height: size.height)
    taken.coming = Task {
      if let reader, let spread = reader.spread {
        taken.ready = await taken.lay(spread, reader.convert(reader.bounds, to: table))
      } else if let strip, let view = strip.view(in: table) {
        taken.ready = await taken.lay(view, paper: strip.paper)
      }
    }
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
    (book.slot, book.corner) = (place(of: slip), slip.stand?.round ?? slip.round)
    book.hole = table.beside(book.slot, of: slip)
  }

  private func place(of slip: Slip) -> CGRect {
    if let stand = slip.stand, let on = stand.on { return on.convert(stand.at, to: table) }
    return slip.convert(slip.bounds, to: table)
  }

  /// The reader has found your place.
  static func open(on stage: Stage) {
    (reader, strip) = (stage, nil)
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
  /// A strip is there. It goes to your page by itself, and then it's opened like a book with one page: what you can see of it.
  static func open(on new: Strip) {
    (reader, strip) = (nil, new)
    guard let now, !now.back, now.opened == nil, !now.ready else { return }
    now.coming?.cancel()
    now.coming = Task { [weak new, weak now] in
      var last: Strip.View?
      while let strip = new, let taken = now, !taken.over, !Task.isCancelled {
        if let view = strip.settled(in: taken.table) {
          // It has to have stopped.
          if let last, last.frame == view.frame, abs(last.top - view.top) < 0.5 {
            if await taken.lay(view, paper: strip.paper) { taken.ready = true }
            return
          }
          last = view
        } else { last = nil }
        try? await Task.sleep(for: .milliseconds(24))
      }
    }
  }
  #if os(macOS)
  /// The window is about to take the page's shape. A book that hasn't opened waits in the middle for that. One that has lands first.
  static func hold() async {
    if let now, !now.back, now.opened == nil {
      now.still = true
      while !now.over, CACurrentMediaTime() - now.began < Riffle.lift { try? await Task.sleep(for: .milliseconds(8)) }
      if !now.over { now.table.giving = true }
    }
    while let now, !now.still { try? await Task.sleep(for: .milliseconds(16)) }
  }
  /// The window has its shape. What's under the book is measured again, once it has been laid out as wide as that.
  static func go() async {
    guard let now, now.still else { return }
    let late = CACurrentMediaTime() + 0.3
    func wide() -> CGFloat { reader?.bounds.width ?? strip.flatMap { $0.slip.list($0.list)?.seen.width } ?? 0 }
    while !now.over, abs(wide() - now.table.bounds.width) > 1, CACurrentMediaTime() < late { try? await Task.sleep(for: .milliseconds(8)) }
    (now.still, now.ready, now.table.giving) = (false, false, false)
    now.waited = max(0, CACurrentMediaTime() - now.began - Riffle.lift)
    if let reader { open(on: reader) } else if let strip { open(on: strip) }
  }
  /// The gap it left is part of the picture, which fills the window whatever shape that is.
  private func follow() {
    let room = table.bounds.size, was = book.room
    guard table.giving, room != was, was.width > 0, was.height > 0 else { return }
    let from = first ?? (was, book.slot), by = max(room.width / from.0.width, room.height / from.0.height)
    first = from
    book.slot = CGRect(
      x: room.width / 2 + (from.1.minX - from.0.width / 2) * by, y: room.height / 2 + (from.1.minY - from.0.height / 2) * by,
      width: from.1.width * by, height: from.1.height * by)
    book.room = room
  }
  /// How big the window was, and where the gap was in it.
  private var first: (CGSize, CGRect)?
  #endif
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
    (book.rtl, book.paper) = (rtl, SIMD3(repeating: spread.light ? 1 : 0))
    if sides.count > 1 { (book.near, book.far) = rtl ? (sides[0], sides[1]) : (sides[1], sides[0]) } else { book.near = sides.first }
    return true
  }
  private func lay(_ view: Strip.View, paper: CGColor) async -> Bool {
    guard let print = await Self.print(view.picture, press.chip), !over, !Task.isCancelled else { return false }
    pictures = [pictures.first ?? nil, print.texture]
    book.near = Riffle.Landing(frame: view.frame, face: Riffle.Face(picture: 1, shape: view.frame.width / max(view.frame.height, 1)))
    book.turning = [(Riffle.Face(), Riffle.Face()), (Riffle.Face(), Riffle.Face())]
    let part = (paper.components ?? []).map { Float($0) }
    book.paper = part.count > 3 ? SIMD3(part[0], part[1], part[2]) : SIMD3(repeating: part.first ?? 0)
    return true
  }
  /// Nothing writes to it once it's made, so it can go anywhere.
  private struct Print: @unchecked Sendable { let texture: MTLTexture }
  private nonisolated static func picture(_ at: String, most: Int, tint: CoverTint? = nil, _ chip: MTLDevice) async -> Print? {
    guard let data = await Prints.bytes(at), let image = await unpack(data, most: most) else { return nil }
    return await print(tint.flatMap { $0.print(image) } ?? image, chip)
  }
  private nonisolated static func print(_ image: CGImage, _ chip: MTLDevice) async -> Print? {
    (try? await MTKTextureLoader(device: chip).newTexture(cgImage: image, options: [.SRGB: false, .generateMipmaps: true])).map(Print.init)
  }

  /// A cover and what draws it, if they come in time. After that the page changes without its book.
  private static func printed(_ cover: String, within limit: Duration) async -> (Press, Print)? {
    let both = await Waiting.within(limit) { () -> (Press, Print)? in
      guard let press = await Slips.press.value, let print = await picture(cover, most: 1400, tint: CoverTint.now, press.chip) else { return nil }
      return (press, print)
    }
    return both ?? nil
  }
  /// Drawing is what takes it away. If nothing gets drawn, this does.
  private func finish(after seconds: Double) {
    Task { try? await Task.sleep(for: .seconds(seconds)); finish() }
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
    #if os(macOS)
    follow()
    #endif
    let time = CACurrentMediaTime(), up = time - began
    if opened == nil, ready, !still, up > Riffle.lift { opened = time }
    // A chapter that has to come from somewhere else has its own way of saying so.
    if opened == nil, !still, up > Riffle.lift + (plain ? 0 : patience + waited) { finish() }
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
      if gone == nil, !(Self.reader?.there ?? Self.strip?.there ?? false) { gone = time }
      if closing == nil, home != nil || time - began > 0.6 { closing = time }
      if let home { if book.hole.w == 0 || place(of: home) != book.slot { lie(in: home) } }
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
