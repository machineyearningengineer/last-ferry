import CoreGraphics

/// Reader behaviour shared by the Mac and phone stages.
extension Stage {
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
