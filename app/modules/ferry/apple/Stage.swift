import CoreGraphics
import Foundation

/// Reader behaviour shared by the Mac and phone stages.
extension Stage {
  /// A key from the list. What isn't about turning or looking closer is the screen's to do.
  func press(_ key: BookKey, repeated: Bool = false) {
    guard !repeated || BookKey.holds.contains(key.act) else { return }
    if key.act == "leave", unzoom() { return }
    // Leaving never waits for a page that's turning.
    if !does(key.act), still || key.act == "leave" { shortcut(key.act == "tenth" ? key.chord : key.act) }
  }
  /// What a page can do by itself, or no.
  func does(_ act: String) -> Bool {
    switch act {
    case "turn-left": if !pan(-1, 0) { step(look.rtl ? 1 : -1) }
    case "turn-right": if !pan(1, 0) { step(look.rtl ? -1 : 1) }
    case "read-on": read(1)
    case "read-back": read(-1)
    case "chapter-left": if still { chapterKey(right: false) }
    case "chapter-right": if still { chapterKey(right: true) }
    case "zoom": if !unzoom() { closest() }
    case "fit": _ = unzoom()
    case "closer": closer(true)
    case "further": if !panels.on || !unzoom() { closer(false) }
    case "bars": middle("")
    default: return false
    }
    return true
  }

  /// Says how close you are, when that's another whole number. A page you've only just turned to has nothing to say `aloud`.
  func tell(_ near: CGFloat, aloud: Bool = true) {
    let now = Int((max(1, near) * 100).rounded())
    guard now != told else { return }
    told = now
    neared(now, aloud)
  }

  func show(_ new: Look, keys told: String, taps: Bool, go: (page: Int, jump: Double)) {
    self.taps = taps
    if told != keyed { (keyed, keys) = (told, BookKey.all(told)) }
    // Another chapter always starts where it's told to. Folding and new settings keep your page.
    let moved = go.jump != jump || (new.rows != look.rows && Self.prints(new.rows) != Self.prints(look.rows))
    if moved { (at, jump) = (go.page, go.jump) }
    if new != look {
      look = new
      build()
    } else if moved {
      turn(to: leaf(with: at), animated: false)
    }
  }

  /// The pages without how they're paired. Pairing them another way isn't another chapter.
  private static func prints(_ rows: String) -> [String] {
    ((try? JSONDecoder().decode([[Page]].self, from: Data(rows.utf8))) ?? []).flatMap { $0 }.map(\.print)
  }

  // Shift follows the same physical direction as a page turn. Previous chapter
  // uses the toolbar action (-2), not a swipe onto its final page (-1).
  func chapterKey(right: Bool) {
    guard !leaves.isEmpty else { return }
    if right != look.rtl {
      if look.after { beyond(1) }
    } else if look.before {
      beyond(-2)
    }
  }

  /// Waits until the shapes and edges of what's on the screen are known. A server's pages may pair up another way once they are.
  func known() async {
    while let page = spread?.slots.compactMap(\.page).first(where: { $0.opens && StreamPages.online($0.print) && Shapes.shared[$0.print] == nil }) {
      guard !Task.isCancelled, await pages.get(page.print) != nil else { return }
    }
    guard look.trim, let page = spread?.slots.first?.page, page.opens else { return }
    _ = await pages.get(page.print)
  }

  // Leaves are numbered in reading order. Right to left, the next one is on the left.
  func leaf(with page: Int) -> Int { leaves.firstIndex { $0.pages.contains(page) } ?? leaves.firstIndex { !$0.pages.isEmpty } ?? 0 }

  // A quarter at each side turns the page, and the half between shows the controls. That's room enough for a thumb that isn't
  // aiming, and it keeps the crease of an open Duo in the middle.
  func zone(_ x: CGFloat) -> Int {
    guard taps, bounds.width > 0 else { return 0 }
    let edge = 0.25
    let part = x / bounds.width
    return part < edge ? -1 : part > 1 - edge ? 1 : 0
  }
}
