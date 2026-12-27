import CoreGraphics

/// Reader behaviour shared by the Mac and phone stages.
extension Stage {
  // Local to the paged reader. Text fields keep their normal responder chain.
  static let readerKeys: [(input: String, command: Bool, action: String, title: String)] = [
    ("f", true, "contents", "Find a chapter"),
    ("g", true, "page", "Go to page"),
    ("\r", true, "return", "Return after a jump"),
  ] + (0...9).map { (String($0), false, String($0), "Go to \($0 * 10)%") }


  func show(_ new: Look, taps: Bool, go: (page: Int, jump: Double)) {
    self.taps = taps
    // Another chapter always starts where it's told to. Folding and new settings keep your page.
    let moved = go.jump != jump || new.rows != look.rows
    if moved { (at, jump) = (go.page, go.jump) }
    if new != look {
      look = new
      build()
    } else if moved {
      turn(to: leaf(with: at), animated: false)
    }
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

  /// Waits until the edges of what's on the screen are known.
  func known() async {
    guard look.trim, let page = spread?.slots.first?.page, page.opens else { return }
    _ = await pages.get(page.print)
  }

  // Leaves are numbered in reading order. Right to left, the next one is on the left.
  func leaf(with page: Int) -> Int { leaves.firstIndex { $0.pages.contains(page) } ?? leaves.firstIndex { !$0.pages.isEmpty } ?? 0 }

  // The sides turn the page, and the middle shows the controls. On an open Duo the middle is wider, so nobody has to tap
  // the crease.
  func zone(_ x: CGFloat) -> Int {
    guard taps, bounds.width > 0 else { return 0 }
    let edge = look.wide ? 0.25 : 0.3
    let part = x / bounds.width
    return part < edge ? -1 : part > 1 - edge ? 1 : 0
  }
}
