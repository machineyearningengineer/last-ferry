import AppKit

// Only what the file under test asks of the app around them.
typealias ExactNativeView = NSView
@MainActor class LocalFerry_FoldMark { struct Props { var what: String }; var view: ExactNativeView { NSView() }; func update(_ props: Props) {} }
@MainActor class LocalFerry_FoldBar {
  struct Props { var list: String, title: String, paper: String, rule: String, round: String, calm: Bool }
  var view: ExactNativeView { NSView() }
  func update(_ props: Props) {}
  func emitFolded(_ on: Bool) throws {}
}

enum Paint { static func read(_ said: String, dark: Bool) -> CGColor { .black } }

final class Slip: NSView { var unseen = false, stand: Stand? }
@MainActor enum Slips { static func inside(_ view: NSView) -> Slip? { view.subviews.lazy.compactMap { $0 as? Slip ?? inside($0) }.first } }

final class Page: NSView { override var isFlipped: Bool { true } }
/// Moves the page while it's being drawn, as a Mac does when a page isn't on a whole pixel.
final class Nudge: NSView {
  var move: (() -> Void)?
  override func draw(_ dirty: NSRect) { let now = move; move = nil; now?() }
}

@main struct CheckOnline {
  @MainActor static func main() { header() }

  /// A page scrolled a pixel at a time, there and back. Everything has to be where the page is before anything is drawn.
  @MainActor static func header() {
    _ = NSApplication.shared
    for (calm, button, drawn) in [(false, true, true), (false, false, true), (true, true, true), (false, true, false)] {
      let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 500), styleMask: [.borderless], backing: .buffered, defer: false)
      let root = Page(frame: NSRect(x: 0, y: 0, width: 600, height: 500)), top: CGFloat = 52
      window.contentView = root
      let scroll = NSScrollView(frame: NSRect(x: 0, y: top, width: 600, height: 448)), page = Page(frame: NSRect(x: 0, y: 0, width: 600, height: 4000))
      scroll.documentView = page; scroll.setAccessibilityIdentifier("chapters"); scroll.contentView.postsBoundsChangedNotifications = true
      let slide = Page(frame: NSRect(x: 0, y: top, width: 600, height: 70)), holder = Page(frame: slide.bounds), crease = Crease(frame: slide.bounds)
      for one in [scroll, slide] { root.addSubview(one) }
      slide.wantsLayer = true; slide.addSubview(holder); holder.addSubview(crease)
      @discardableResult func put(_ what: String, _ frame: NSRect, in view: NSView, says: String = "", size: CGFloat = 0) -> NSView {
        let box = Page(frame: frame), around = Page(frame: NSRect(x: 0, y: 0, width: 1, height: 1)), mark = Turn(frame: around.bounds)
        box.wantsLayer = true; view.addSubview(box)
        if says != "" { let words = NSTextField(labelWithString: says); (words.font, words.frame) = (.boldSystemFont(ofSize: size), box.bounds); box.addSubview(words) }
        box.addSubview(around); around.addSubview(mark); mark.what = what
        if what == "cover" { box.addSubview(Slip(frame: box.bounds)) }
        return box
      }
      var high: Slip?
      if drawn {
        high = Slips.inside(put("cover", NSRect(x: 24, y: 8, width: 180, height: 264), in: page))
        put("title", NSRect(x: 228, y: 8, width: 340, height: 40), in: page, says: "Northbound", size: 30)
        if button { put("button", NSRect(x: 228, y: 90, width: 200, height: 56), in: page) }
      }
      let low = Slips.inside(put("cover", NSRect(x: 24, y: 8, width: 32, height: 47), in: slide))!
      let name = put("title", NSRect(x: 68, y: 20, width: 340, height: 24), in: slide, says: "Northbound", size: 15)
      let pill = put("button", NSRect(x: 480, y: 12, width: 96, height: 40), in: slide)
      var told: [Bool] = []
      crease.turned = { told.append($0) }; (crease.list, crease.title, crease.calm) = ("chapters", "Northbound", calm)
      crease.follow()
      let moving = crease.layer!.sublayers!.last!
      struct Seen: Equatable { var away: Bool, cover: CGRect?, name: Bool, pill: CGFloat }
      func at(_ y: CGFloat) -> Seen {
        scroll.contentView.scroll(to: NSPoint(x: 0, y: y))
        let away = slide.layer!.sublayerTransform.m41 != 0
        // A book is only ever taken from the cover you can see.
        precondition(low.unseen == away && (high?.unseen ?? true) != away || !drawn && away, "At \(y) a book would come from the wrong cover")
        precondition(low.stand?.at == (away || moving.isHidden ? nil : moving.frame), "At \(y) a book would come from the wrong place")
        return Seen(away: away, cover: away || moving.isHidden ? nil : moving.frame, name: !away && name.layer!.sublayerTransform.m41 == 0, pill: away || pill.layer!.sublayerTransform.m41 != 0 ? 0 : pill.alphaValue)
      }
      precondition(at(0).away, "It shows before you've scrolled")
      let step = 1 / max(1, window.backingScaleFactor), places = Array(stride(from: CGFloat(0), through: 400, by: step)), down = places.map(at)
      precondition(told == [true], "The screen was told \(told.count) times on the way down")
      precondition(Array(places.reversed().map(at).reversed()) == down, "It doesn't go back the way it came")
      precondition(told == [true, false])
      for (y, now) in zip(places, down) where y > (drawn ? 0 : 1) {
        // The big cover's foot is 272 down and the small one's is 55, so it's 217 from one to the other.
        if calm || !drawn {
          precondition(now.cover == nil, "Something is on its way at \(y)")
          precondition(now.away == (drawn && y <= 217) && now.name != now.away, "At \(y) there are two names, or none")
        } else if y < 217 {
          precondition(abs(now.cover!.maxY - (272 - y)) < 0.001, "At \(y) the cover isn't where the page is")
          precondition(!now.name && now.pill == 0, "At \(y) something shows twice")
        } else {
          precondition(now.cover == nil && now.name, "At \(y) the small one isn't there")
          precondition(abs(now.pill - min(1, max(0, (y - 217) / 24))) < 0.001, "At \(y) the button is \(now.pill)")
        }
      }
      if !calm && drawn {
        let first = down[1].cover!, end = down[places.lastIndex { $0 < 217 }!].cover!
        precondition(abs(first.width - 180) < 2 * step && abs(end.width - 32) < 2 * step && abs(end.minX - 24) < 0.001, "It jumps at one end")
      }
      precondition(moving.animationKeys() == nil, "Something is easing it as well")
      print(calm ? "With Reduce Motion the heading changes once, with nothing on its way." : !drawn ? "With the big heading too far away to be drawn, the small one is there." : "The heading folds with the page\(button ? "" : ", with no button"): \(places.count - 1) steps, the same going back.")
      if !calm && drawn {
        let nudge = Nudge(frame: NSRect(x: 0, y: 0, width: 4, height: 4))
        Turn.inside(page)["title"]!.box!.addSubview(nudge)
        nudge.move = { scroll.contentView.scroll(to: .zero) }
        scroll.contentView.scroll(to: NSPoint(x: 0, y: 100))
        precondition(nudge.move == nil && scroll.contentView.bounds.minY == 0, "The page never moved while it was being drawn")
        precondition(at(0).away && moving.superlayer != nil, "It's half folded after the page moved under it")
        print("A page that moves while it's being drawn still ends with one heading.")
      }
    }
  }
}
