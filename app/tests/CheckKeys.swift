import AppKit

@main struct CheckKeys {
  static func main() {
    precondition(ComicDrop.accepts(URL(fileURLWithPath: "/book.CB7")))
    precondition(ComicDrop.accepts(URL(fileURLWithPath: "/comic", isDirectory: true)))
    precondition(!ComicDrop.accepts(URL(fileURLWithPath: "/notes.txt")))
    precondition(!ComicDrop.accepts(URL(string: "https://example.org/book.pdf")!))
    _ = NSApplication.shared
    let window = NSWindow(contentRect: NSMakeRect(0, 0, 400, 400), styleMask: [.borderless], backing: .buffered, defer: false)
    let stack = PileSpot(frame: NSMakeRect(10, 10, 80, 120))
    stack.pile = "weekend"
    window.contentView!.addSubview(stack)
    let point = NSPoint(x: 20, y: 20)
    precondition(PileSpot.at(point, in: window)?.pile == "weekend")
    precondition(PileSpot.at(NSPoint(x: 100, y: 20), in: window) == nil)
    precondition(stack.hitTest(point) == nil)
    stack.isHidden = true
    precondition(PileSpot.at(point, in: window) == nil)
    stack.isHidden = false
    stack.removeFromSuperview()
    precondition(PileSpot.at(point, in: window) == nil)
    print("Finder file types and pile hit testing passed")
  }
}
