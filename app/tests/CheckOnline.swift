import AppKit

// Only what the two files under test ask of the app around them.
typealias ExactNativeView = NSView
@MainActor class LocalFerry_FoldMark { typealias Props = Void; var view: ExactNativeView { NSView() }; func update(_ props: Props) {} }
@MainActor class LocalFerry_FoldBar {
  struct Props { var list: String, calm: Bool }
  var view: ExactNativeView { NSView() }
  func update(_ props: Props) {}
  func emitFolded(_ on: Bool) throws {}
}

final class Page: NSView { override var isFlipped: Bool { true } }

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

  /// A page scrolled a point at a time. The header has to be where the page is before anything is drawn.
  @MainActor static func header() {
    _ = NSApplication.shared
    for calm in [false, true] {
      let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 500), styleMask: [.borderless], backing: .buffered, defer: false)
      let root = Page(frame: NSRect(x: 0, y: 0, width: 600, height: 500)), top: CGFloat = 52, height: CGFloat = 65
      window.contentView = root
      let scroll = NSScrollView(frame: NSRect(x: 0, y: top, width: 600, height: 448)), page = Page(frame: NSRect(x: 0, y: 0, width: 600, height: 4000))
      scroll.documentView = page; scroll.setAccessibilityIdentifier("chapters"); scroll.contentView.postsBoundsChangedNotifications = true
      root.addSubview(scroll)
      let mark = Turn(frame: NSRect(x: 0, y: 219, width: 1, height: 1)); page.addSubview(mark)
      let box = Page(frame: NSRect(x: 0, y: top, width: 600, height: height)), holder = Page(frame: NSRect(x: 0, y: 0, width: 1, height: 1)), crease = Crease(frame: holder.bounds)
      box.wantsLayer = true; root.addSubview(box); box.addSubview(holder)
      var told: [Bool] = []
      crease.turned = { told.append($0) }; (crease.list, crease.calm) = ("chapters", calm)
      holder.addSubview(crease); crease.follow()
      func at(_ y: CGFloat) -> CGFloat {
        scroll.contentView.scroll(to: NSPoint(x: 0, y: y))
        return box.layer!.sublayerTransform.m42 + height
      }
      var last = at(0), most: CGFloat = 0
      precondition(last == 0, "It shows before you've scrolled")
      for y in stride(from: CGFloat(0), through: 400, by: 0.5) {
        let now = at(y), wanted = calm ? (y > 220 ? height : 0) : min(height, max(0, y - 220))
        precondition(abs(now - wanted) < 0.001, "At \(y) it showed \(now), not \(wanted)")
        (most, last) = (max(most, abs(now - last)), now)
      }
      precondition(box.layer!.animationKeys() == nil, "Something is easing it as well")
      precondition(told == [true], "The screen was told \(told.count) times on the way down")
      _ = at(0)
      precondition(told == [true, false])
      print(calm ? "With Reduce Motion it changes once, with no slide." : "The header moves with the page: 800 half-point steps, never more than \(most) of a point in one, and nothing left easing.")
    }
  }
}
