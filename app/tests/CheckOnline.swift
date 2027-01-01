import AppKit

// Only what the two files under test ask of the app around them.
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
  @MainActor static func main() async throws {
    try await places(URL(filePath: CommandLine.arguments[1]))
    try await earlier(URL(filePath: CommandLine.arguments[1]))
    header()
  }

  static func places(_ folder: URL) async throws {
    let file = folder.appending(path: "online.json")
    // Written before a series had a name or a next chapter.
    try Data(#"{"version":1,"ways":{},"chapters":{"online/s.a/b1":{"page":6,"count":6,"done":true,"marks":[2],"title":"Chapter 1","series":"Attic","when":10}}}"#.utf8).write(to: file)
    let shelf = OnlinePlaces { file }
    func ask(_ told: String) async throws -> Any { try JSONSerialization.jsonObject(with: Data(try await shelf.answer(told).utf8), options: .fragmentsAllowed) }
    func rows() async throws -> [[String: Any]] { try await ask(#"{"list":true}"#) as! [[String: Any]] }
    var all = try await rows()
    precondition(all.count == 1 && all[0]["series"] as? String == "Attic" && all[0]["at"] as? String == "" && all[0]["next"] == nil)

    _ = try await ask(#"{"id":"online/s.a/","home":{"at":"s.a","title":"Blue Hour"}}"#)
    all = try await rows()
    precondition(all[0]["series"] as? String == "Blue Hour")
    print("An older file still opens, and its series gets its own name.")
    _ = try await ask(#"{"id":"online/s.a/","home":{"at":"s.a","title":""}}"#)
    all = try await rows()
    precondition(all[0]["series"] as? String == "Blue Hour", "A page with no name took the series' name away")
    let bare = folder.appending(path: "bare.json")
    try Data(#"{"version":1,"ways":{},"homes":{"s.a":{"at":"s.a","title":""},"s.a.more":{"at":"s.a","title":""},"s.z":{"at":"s.z","title":""}},"chapters":{"s/b1":{"at":"s.a","page":3,"count":29,"done":false,"marks":[],"title":"Chapter 2","series":"Tide","when":10}}}"#.utf8).write(to: bare)
    let found = try await OnlinePlaces { bare }.answer(#"{"list":true}"#)
    let mended = try JSONSerialization.jsonObject(with: Data(found.utf8)) as! [[String: Any]]
    precondition(mended.count == 1 && mended[0]["series"] as? String == "Tide" && mended[0]["at"] as? String == "s.a", "A series kept with no name didn't get it back")
    print("A name is never replaced by nothing, and one that was lost comes back from its chapters.")

    // The last chapter of one page of the list goes on to the next page, which is the same series.
    _ = try await ask(#"{"id":"online/s.a/b2","count":20,"title":"Chapter 2","series":"Attic","next":"online.b3.s.a.more","nextTitle":"Chapter 3"}"#)
    _ = try await ask(#"{"id":"online/s.a/b2","page":7}"#)
    all = try await rows()
    precondition(all[0]["id"] as? String == "online/s.a/b2" && all[0]["page"] as? Int == 7 && all[0]["done"] as? Bool == false && all[0]["next"] as? String == "online.b3.s.a.more")
    _ = try await ask(#"{"id":"online/s.a.more/b3","count":9,"title":"Chapter 3","series":"Attic"}"#)
    all = try await rows()
    precondition(all[0]["at"] as? String == "s.a" && all[0]["series"] as? String == "Blue Hour")
    print("A place is kept with what comes next, and a second page of chapters is the same series.")

    _ = try await ask(#"{"id":"online/s.a/b2","done":false}"#)
    _ = try await ask(#"{"id":"online/s.a/b1","done":false}"#)
    all = try await rows()
    precondition(!all.contains { $0["id"] as? String == "online/s.a/b2" })
    let marked = all.first { $0["id"] as? String == "online/s.a/b1" }
    precondition(marked?["done"] as? Bool == false && marked?["when"] as? Double == 0, "Unread lost a bookmark, or still counts as started")
    _ = try await ask(#"{"id":"online/s.a/b4","done":true,"count":12,"title":"Chapter 4"}"#)
    let again = OnlinePlaces { file }
    let kept = try await again.answer(#"{"list":true}"#)
    precondition(kept.contains("b4") && kept.contains("Blue Hour"))
    // Moving the pairs is for the whole series, and is kept beside its direction.
    _ = try await again.answer(#"{"id":"online/s.a/b2","count":20,"series":"Attic"}"#)
    _ = try await again.answer(#"{"id":"online/s.a/b2","way":"rtl"}"#)
    _ = try await again.answer(#"{"id":"online/s.a/b2","pairs":"plain"}"#)
    let third = OnlinePlaces { file }
    func opened(_ id: String) async throws -> [String: Any] { try JSONSerialization.jsonObject(with: Data(try await third.answer("{\"id\":\"\(id)\",\"count\":9,\"series\":\"Attic\"}").utf8)) as! [String: Any] }
    var other = try await opened("online/s.a/b9")
    precondition(other["pairs"] as? String == "plain" && other["way"] as? String == "rtl")
    other = try await opened("online/t.z/b9")
    precondition(other["pairs"] as? String == "")
    _ = try await third.answer(#"{"id":"online/s.a/b2","pairs":""}"#)
    other = try await opened("online/s.a/b9")
    precondition(other["pairs"] as? String == "" && other["way"] as? String == "rtl")
    print("Read and unread are kept, and unread keeps your bookmarks.")
  }

  /// Earlier versions wrote the same file in two ways. Whichever it was, nothing you had is lost.
  static func earlier(_ folder: URL) async throws {
    func open(_ text: String, _ name: String) throws -> OnlinePlaces {
      let file = folder.appending(path: name)
      try Data(text.utf8).write(to: file)
      return OnlinePlaces { file }
    }
    func ask(_ shelf: OnlinePlaces, _ told: String) async throws -> [String: Any] { try JSONSerialization.jsonObject(with: Data(try await shelf.answer(told).utf8)) as! [String: Any] }

    // Once for each book, and a direction by the name of its series.
    var shelf = try open(#"{"version":1,"ways":{"s/Tide":"rtl"},"chapters":{"s/b1":{"page":7,"count":12,"marks":[3],"series":"Tide","looks":"ltr","when":20},"s/b2":{"page":5,"count":5,"marks":[],"series":"Tide","looks":"","when":10}}}"#, "book.json")
    let none = try await shelf.answer(#"{"list":true}"#)
    precondition(none == "[]", "It isn't known where it was listed until it's opened again")
    var now = try await ask(shelf, #"{"id":"online/s.a/b1","count":12,"series":"Tide","title":"Chapter 1"}"#)
    precondition(now["page"] as? Int == 7 && now["marks"] as? [Int] == [3] && now["way"] as? String == "rtl" && now["looks"] as? String == "ltr")
    _ = try await shelf.answer(#"{"id":"online/s.a/","home":{"at":"s.a","title":"Tide"}}"#)
    var rows = try JSONSerialization.jsonObject(with: Data(try await shelf.answer(#"{"list":true}"#).utf8)) as! [[String: Any]]
    precondition(rows.count == 1 && rows[0]["id"] as? String == "online/s.a/b1" && rows[0]["at"] as? String == "s.a")

    // Once for each list, and a direction by the list.
    shelf = try open(#"{"version":1,"ways":{"online/s.a":"down"},"pairs":{"online/s.a":"plain"},"homes":{"s.a":{"at":"s.a","title":"Tide"}},"chapters":{"online/s.a/b1":{"page":4,"count":9,"done":false,"marks":[2],"title":"Chapter 1","series":"Tide","when":10},"online/s.new/b1":{"page":6,"count":9,"done":false,"marks":[5],"title":"Tide 1","series":"New","when":30},"online/s.a/b2":{"page":9,"count":9,"done":true,"marks":[],"title":"Chapter 2","series":"Tide","when":20,"next":"online.b3.s.a.more","nextTitle":"Chapter 3"}}}"#, "list.json")
    rows = try JSONSerialization.jsonObject(with: Data(try await shelf.answer(#"{"list":true}"#).utf8)) as! [[String: Any]]
    precondition(rows.map { $0["id"] as? String } == ["online/s.a/b1", "online/s.a/b2"] && rows.allSatisfy { $0["at"] as? String == "s.a" })
    precondition(rows[0]["page"] as? Int == 6 && rows[1]["next"] as? String == "online.b3.s.a.more" && rows[1]["done"] as? Bool == true)
    now = try await ask(shelf, #"{"id":"online/s.a/b1","count":9,"series":"Tide"}"#)
    precondition(now["page"] as? Int == 6 && now["marks"] as? [Int] == [2, 5] && now["way"] as? String == "down" && now["pairs"] as? String == "plain")
    now = try await ask(shelf, #"{"id":"online/s.a.more/b3","count":9,"series":"Tide"}"#)
    precondition(now["way"] as? String == "down", "A direction is for the series, on every page of its list")
    // Met again in a list of what's new, it's still a chapter of its series.
    now = try await ask(shelf, #"{"id":"online/s.new/b1","count":9,"series":"","title":"Tide 1","next":"online.z.s.new"}"#)
    rows = try JSONSerialization.jsonObject(with: Data(try await shelf.answer(#"{"list":true}"#).utf8)) as! [[String: Any]]
    let same = rows.first { $0["id"] as? String == "online/s.a/b1" }
    precondition(now["page"] as? Int == 6 && now["way"] as? String == "down" && same?["next"] == nil && same?["at"] as? String == "s.a")
    print("Both of the ways places were kept before still open, and a chapter has one place wherever it's listed.")
  }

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
