#if !STREAM_TEST
  import FerryDoor
#endif
import CoreGraphics
import Foundation

/// Going by panels: the places to stop on the pages in front of you, and which one you're at. The pages do the moving.
struct Panels {
  /// One place to stop. Page 0 is everything on the screen, and no number is a page it isn't sure about, shown whole.
  struct Stop: Equatable {
    var page = 0, part = Trim.whole, number = 0, of = 0
    var says: String { number > 0 ? "Panel \(number) of \(of)" : "" }
  }
  private(set) var on = false
  private(set) var stops: [Stop] = []
  private var at = 0
  /// The pictures those stops are on.
  private var pictures: [String] = []
  /// Which way you came, so going back starts at the last one.
  var way = 1
  /// You came to these pages backwards.
  private var back = false
  /// The last one a screen reader was told about.
  var said: Stop?
  var stop: Stop? { on && stops.indices.contains(at) ? stops[at] : nil }

  mutating func start(_ all: [Stop], at first: Int, on pictures: [String]) {
    (on, stops, at, self.pictures, way) = (true, all, first, pictures, 1)
    back = false
  }
  /// Says whether there was a panel to leave.
  mutating func leave() -> Bool {
    defer { (on, stops, at, said) = (false, [], 0, nil) }
    return (stop?.number ?? 0) > 0
  }
  /// Another page, or the same one made again, which keeps your place.
  mutating func come(_ all: [Stop], on pictures: [String]) {
    if pictures == self.pictures { return learn(all) }
    back = way < 0
    (stops, self.pictures, at) = (all, pictures, back ? all.count - 1 : 0)
    way = 1
  }
  /// More is known about the same pages. A page you were shown whole starts at its first panel after all, or its last if you
  /// were going back.
  mutating func learn(_ all: [Stop]) {
    let was = stop
    stops = all
    let same = all.indices.filter { all[$0].page == was?.page }
    at = all.firstIndex { $0 == was } ?? (back ? same.last ?? all.count - 1 : same.first ?? 0)
  }
  /// Says no when there isn't another one that way, so the page has to turn.
  mutating func pass(_ by: Int) -> Bool {
    guard on, stops.indices.contains(at + by) else { return false }
    at += by
    return true
  }
}

extension Panels {
  #if !STREAM_TEST
    /// Shares of the page, first to read first. None means show all of it.
    @Sendable nonisolated static func find(_ image: CGImage, rtl: Bool) -> [CGRect] {
      let (wide, tall) = (image.width, image.height)
      guard let dots = gray(image), let answer = ferry_panels(dots, wide, tall, rtl) else { return [] }
      defer { ferry_free(answer) }
      let found = try? JSONDecoder().decode([[CGFloat]].self, from: Data(String(cString: answer).utf8))
      return (found ?? []).filter { $0.count == 4 }.map { CGRect(x: $0[0], y: $0[1], width: $0[2] - $0[0], height: $0[3] - $0[1]) }
    }
  #endif
  /// As big as it came. What finds the panels makes it smaller itself, the same way for everybody.
  nonisolated static func gray(_ image: CGImage) -> [UInt8]? {
    let (wide, tall) = (image.width, image.height)
    guard wide > 0, tall > 0 else { return nil }
    var dots = [UInt8](repeating: 255, count: wide * tall)
    let drawn = dots.withUnsafeMutableBytes { room in
      guard let paper = CGContext(data: room.baseAddress, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return false }
      // Where a picture is clear, you see white.
      paper.setFillColor(gray: 1, alpha: 1)
      paper.fill(CGRect(x: 0, y: 0, width: wide, height: tall))
      paper.draw(image, in: CGRect(x: 0, y: 0, width: wide, height: tall))
      return true
    }
    return drawn ? dots : nil
  }
}

/// What a page that turns does about them, on a Mac and a phone.
extension Stage {
  /// The stops on a leaf, a page at a time in the order you read.
  private func stops(_ index: Int) -> [Panels.Stop] {
    var all: [Panels.Stop] = []
    let slots = spread(at: index)?.slots ?? []
    for page in look.rtl ? slots.reversed().compactMap(\.page) : slots.compactMap(\.page) where !all.contains(where: { $0.page == page.at }) {
      let found = pages.panels[page.print] ?? []
      if found.isEmpty { all.append(.init(page: page.at)) }
      for (n, part) in found.enumerated() { all.append(.init(page: page.at, part: part, number: n + 1, of: found.count)) }
    }
    return all.contains { $0.number > 0 } ? all : [.init()]
  }
  private func facing(_ index: Int) -> ArraySlice<Leaf> { leaves[index..<min(leaves.count, index + leafStep)] }
  private func pictures(_ index: Int) -> [String] { facing(index).flatMap { $0.pages.map(String.init) + $0.prints } }
  /// What you see at the stop you're at.
  private func sight(_ index: Int) -> (near: CGFloat, seen: CGRect) {
    let room = CGRect(origin: .zero, size: bounds.size)
    guard let stop = panels.stop, stop.page > 0, let spread = spread(at: index), let place = spread.place(of: stop.page, stop.part, in: room) else { return (1, room) }
    return Near.look(at: place, in: room.size, most: spread.stands(stop.page, in: room))
  }
  /// Goes to the stop you're at. Reading on puts the controls away, the way turning a page does.
  private func see(_ index: Int, animated: Bool, reading: Bool = false) {
    let to = sight(index)
    panelNear = to.near
    go(to, animated: animated)
    tell(to.near, aloud: false)
    if reading, to.near > 1 { neared(told, false) }
    hands()
    guard panels.stop != panels.said else { return }
    panels.said = panels.stop
    if let says = panels.stop?.says, !says.isEmpty { announce(says) }
  }

  /// Starts at the panel under a press, or at the first. Says no if it isn't sure about that page, or you're close up already.
  func enter(at point: CGPoint?) -> Bool {
    guard still, let spread else { return false }
    let index = leafHere, all = stops(index), room = CGRect(origin: .zero, size: bounds.size)
    let page = point.flatMap { spread.page(at: $0.x, of: room.width)?.at }
    let mine = all.indices.filter { all[$0].number > 0 && (point == nil || all[$0].page == page) }
    func far(_ n: Int) -> CGFloat {
      guard let point, let place = spread.place(of: all[n].page, all[n].part, in: room) else { return 0 }
      return hypot(max(place.minX - point.x, 0, point.x - place.maxX), max(place.minY - point.y, 0, point.y - place.maxY))
    }
    // Between two of them it's the nearer one.
    guard let first = mine.min(by: { far($0) < far($1) }) else { return false }
    panels.start(all, at: first, on: pictures(index))
    see(index, animated: true)
    // Looking closer says how close.
    neared(told, true)
    return true
  }
  /// To the next one on these pages. Says no when the page has to turn.
  func pass(_ by: Int, animated: Bool = true) -> Bool {
    guard panels.on else { return false }
    guard panels.pass(by) else {
      panels.way = by
      return false
    }
    see(leafHere, animated: animated, reading: true)
    return true
  }
  /// What was pressed while a page was turning, all at once.
  func skip(_ by: Int) {
    for _ in 0..<abs(by) where !pass(by.signum(), animated: false) {
      turn(to: leafHere + by.signum() * leafStep, animated: false)
      if leaves.indices.contains(leafHere), case .beyond = leaves[leafHere].kind { return }
    }
  }
  /// A leaf came in front of you, or is on its way. The chapter before or after is another page's to show.
  func arrive(_ index: Int, animated: Bool) {
    guard panels.on, leaves.indices.contains(index) else { return }
    if case .beyond = leaves[index].kind { return }
    panels.come(stops(index), on: pictures(index))
    see(index, animated: animated)
  }
  /// Its panels were found after it was shown. If you've moved around it since, it's left alone until you go on.
  func learned(_ print: String) {
    guard panels.on, still, leaves.indices.contains(leafHere), facing(leafHere).contains(where: { $0.prints.contains(print) }), !loose else { return }
    let was = panels.stop
    panels.learn(stops(leafHere))
    if panels.stop != was { see(leafHere, animated: true) }
  }
  /// You've come closer than the panel, so what's under your fingers moves the page and not the story. It's
  /// where you're going that counts, and not where a move has got to.
  var loose: Bool { panels.on && CGFloat(told) > panelNear * 102 + 1 }
  /// Fingers let go. Further out than the panel is a way to leave.
  func pinchedOut() -> Bool { panels.on && nearness < panelNear * 0.97 }
}
