import AppKit

final class Back: NSObject, NSToolbarDelegate {
  let all = [NSToolbarItem.Identifier("back")]
  func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { all }
  func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { all }
  func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
    let item = NSToolbarItem(itemIdentifier: id); item.isNavigational = true; item.image = NSImage(systemSymbolName: "chevron.left", accessibilityDescription: "Back"); return item
  }
}
@main @MainActor struct CheckBar {
  static func main() {
    NSApplication.shared.setActivationPolicy(.prohibited)
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 600), styleMask: [.titled, .closable, .fullSizeContentView], backing: .buffered, defer: false)
    let back = Back(), bar = NSToolbar(identifier: "back"); bar.delegate = back
    var top: CGFloat { window.layoutIfNeeded(); return window.frame.height - window.contentLayoutRect.maxY }
    let bare = top
    window.toolbar = bar; precondition(bar.isVisible && top > bare, "a system bar does show on its own")
    window.toolbar = nil
    var told = 0
    let hold = TopBar.hide(in: window) { _ in told += 1 }
    for _ in 1...2 {
      window.toolbar = bar; precondition(!bar.isVisible && top == bare, "the system's Back shows")
      window.toolbar = nil; precondition(top == bare)
    }
    // A slow computer can take a while to get to the last one.
    let most = Date.now + 10
    while told < 4, .now < most { RunLoop.main.run(until: .now + 0.05) }
    RunLoop.main.run(until: .now + 0.2)
    precondition(told == 4, "the window's buttons are put back after each")
    hold.invalidate()
    print("the system's own Back never shows")
  }
}
