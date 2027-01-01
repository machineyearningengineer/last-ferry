import CoreGraphics
import CoreText
import Foundation
import QuartzCore

/// The scroll bar of a strip. It's thin and plain while you read. Once you reach for it, it's wider and shows what you kept and
/// where. A strip has no screens to count, so a place on it is a page and how far down that page.
@MainActor final class Shore {
  struct Place: Equatable { var page = 1, part: CGFloat = 0 }
  struct Look: Equatable { var pale: CGColor, night: CGColor, font: CTFont, scale: CGFloat = 2 }
  /// Go to this page, this far down it in points. The last one of a drag says so.
  var slid: (_ page: Int, _ down: CGFloat, _ done: Bool) -> Void = { _, _, _ in }
  /// The handle has caught on something you kept.
  var caught: () -> Void = {}
  var calm: () -> Bool = { false }
  /// Nothing moves until you let go, because every page that goes past would be asked for.
  var patient = false

  let root = CALayer()
  private let marks = CAShapeLayer(), bar = CALayer()
  private let tag = CALayer(), number = CATextLayer()
  /// It's this far from the left of a view this wide.
  nonisolated static let wide: CGFloat = 36, line: CGFloat = 25

  /// How tall each page is, and how much of them shows at once.
  private var tall: [CGFloat] = [], starts: [CGFloat] = [], room: CGFloat = 0
  /// Pages that were measured while the handle was held. It would have moved under your hand.
  private var later: ([CGFloat], CGFloat)?
  private var stars: [Place] = [], kept: [Place] = []
  private var now: CGFloat = 0, held: CGFloat?, grip: CGFloat = 0, stuck: Place?
  private var size = CGSize.zero, look: Look?
  private(set) var shown = false, close = false

  init() {
    bar.borderWidth = 1
    marks.lineWidth = 1
    (number.alignmentMode, number.truncationMode) = (.center, .none)
    tag.addSublayer(number)
    for part in [marks, bar, tag] { root.addSublayer(part) }
    (root.opacity, tag.opacity, marks.opacity) = (0, 0, 0)
  }

  // MARK: where things are

  /// How far there is to go. At the end, the last page is at the bottom of the screen and not at the top.
  private var whole: CGFloat { (starts.last ?? 0) + (tall.last ?? 0) - room }
  var works: Bool { whole > 1 && size.height > 120 }
  var holding: Bool { held != nil }
  /// As long as the part of the strip you can see, and never too short to take.
  private var long: CGFloat { whole > 1 ? max(44, size.height * room / (whole + room)) : 44 }
  private var low: CGFloat { long / 2 }
  private var high: CGFloat { max(low, size.height - low) }
  private func along(_ place: Place) -> CGFloat {
    guard whole > 1, tall.indices.contains(place.page - 1) else { return 0 }
    return min(1, max(0, (starts[place.page - 1] + place.part * tall[place.page - 1]) / whole))
  }
  private func y(_ along: CGFloat) -> CGFloat { low + (high - low) * along }
  func y(of place: Place) -> CGFloat { y(along(place)) }
  /// The middle of the handle.
  var middle: CGFloat { held ?? y(now) }
  func place(at y: CGFloat) -> Place {
    guard works, high > low else { return Place() }
    let down = min(1, max(0, (y - low) / (high - low))) * whole
    let page = max(0, (starts.firstIndex { $0 > down } ?? starts.count) - 1)
    return Place(page: page + 1, part: tall[page] > 0 ? min(1, (down - starts[page]) / tall[page]) : 0)
  }

  // MARK: what it's told

  func fit(pages: [CGFloat], room new: CGFloat) {
    guard held == nil else { later = (pages, new); return }
    guard pages != tall || new != room else { return }
    let was = place(at: middle), worked = works
    (tall, room) = (pages, new)
    var sum: CGFloat = 0
    starts = pages.map { page in
      defer { sum += page }
      return sum
    }
    if worked { now = along(was) }
    rule()
  }
  func fit(_ new: CGSize) {
    guard new != size else { return }
    size = new
    rule()
  }
  func mark(stars new: [Place], kept also: [Place]) {
    guard new != stars || also != kept else { return }
    (stars, kept) = (new, also)
    rule()
  }
  func paint(_ new: Look) {
    guard new != look else { return }
    look = new
    plainly {
      tag.backgroundColor = new.night
      number.foregroundColor = new.pale
      // It lies over any picture, so it's dark with a light edge.
      (bar.backgroundColor, bar.borderColor) = (new.night.copy(alpha: 0.6), new.pale.copy(alpha: 0.6))
      (marks.fillColor, marks.strokeColor) = (new.pale, new.night)
      (number.font, number.fontSize) = (new.font, 15)
      for part in [marks, bar, tag, number] { part.contentsScale = new.scale }
    }
  }
  /// The strip has moved. A hand on the handle knows better.
  func follow(_ place: Place) {
    guard held == nil else { return }
    now = along(place)
    draw()
  }
  func show(_ yes: Bool) {
    guard yes != shown else { return }
    shown = yes
    glide(yes) { root.opacity = yes ? 1 : 0 }
  }
  /// Somebody is reaching for it.
  func reach(_ yes: Bool) {
    guard yes != close else { return }
    close = yes
    glide(yes) {
      marks.opacity = yes ? 1 : 0
      stand()
    }
  }
  private func glide(_ yes: Bool, _ work: () -> Void) {
    CATransaction.begin()
    let move = yes ? Move.dock : Move.cast
    CATransaction.setAnimationDuration(calm() ? 0 : move.time)
    CATransaction.setAnimationTimingFunction(move.curve)
    work()
    CATransaction.commit()
  }

  // MARK: a hand on it

  /// Taken by the handle, it stays where it is under your hand. Anywhere else, the handle comes to you.
  func press(_ y: CGFloat) {
    guard works else { return }
    let off = middle - y
    grip = abs(off) <= long / 2 + 4 ? off : 0
    held = middle
    stuck = nil
    plainly { tag.opacity = 1 }
    if grip == 0 { move(y) } else { draw() }
  }
  func move(_ y: CGFloat) {
    guard held != nil else { return }
    let to = min(high, max(low, y + grip))
    let near = (stars + kept).min { abs(self.y(of: $0) - to) < abs(self.y(of: $1) - to) }.flatMap { abs(self.y(of: $0) - to) <= 5 ? $0 : nil }
    if let near, near != stuck { caught() }
    stuck = near
    held = near.map { self.y(of: $0) } ?? to
    draw()
    if !patient { say(done: false) }
  }
  func release() {
    guard let at = held else { return }
    say(done: true)
    now = high > low ? (at - low) / (high - low) : 0
    (held, stuck) = (nil, nil)
    tag.opacity = 0
    if let (pages, new) = later { later = nil; fit(pages: pages, room: new) }
    draw()
  }
  private var here: Place { stuck ?? place(at: middle) }
  private func say(done: Bool) {
    let here = here
    slid(here.page, (here.part * tall[here.page - 1]).rounded(), done)
  }

  // MARK: drawing it

  private func plainly(_ work: () -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    work()
    CATransaction.commit()
  }
  private func rule() {
    plainly {
      root.isHidden = !works
      // A dot for a page with a star, and a dash for something you wrote or drew.
      let path = CGMutablePath()
      for place in kept where works { path.addRoundedRect(in: CGRect(x: Self.line - 5, y: y(of: place) - 1.5, width: 10, height: 3), cornerWidth: 1.5, cornerHeight: 1.5) }
      for place in stars where works { path.addEllipse(in: CGRect(x: Self.line - 3.5, y: y(of: place) - 3.5, width: 7, height: 7)) }
      marks.path = path
    }
    draw()
  }
  private func stand() {
    let wide: CGFloat = close ? 10 : 6
    bar.frame = CGRect(x: Self.line - wide / 2, y: middle - long / 2, width: wide, height: long)
    bar.cornerRadius = wide / 2
  }
  private func draw() {
    plainly {
      stand()
      guard held != nil, works else { return }
      number.string = "\(here.page)"
      let across = max(28, number.preferredFrameSize().width + 20), high = number.preferredFrameSize().height
      tag.frame = CGRect(x: Self.line - 16 - across, y: middle - 14, width: across, height: 28)
      tag.cornerRadius = tag.bounds.height / 2
      number.frame = CGRect(x: 0, y: (28 - high) / 2, width: across, height: high)
    }
  }
}
