import AppKit

extension NSView { func list(_ name: String) -> NSScrollView? { window?.contentView?.subviews.compactMap { $0 as? NSScrollView }.first } }
extension NSScrollView {
  /// Three pages: short, very tall, short.
  static let starts: [CGFloat] = [0, 1000, 9000]
  var place: Shore.Place? {
    let y = contentView.bounds.minY, page = Self.starts.lastIndex { $0 <= y } ?? 0
    return Shore.Place(page: page + 1, part: (y - Self.starts[page]) / [1000, 8000, 1000][page])
  }
  /// The route's outline has a check of its own.
  var span: ClosedRange<Double>? { nil }
}
final class Long: NSView { override var isFlipped: Bool { true } }

/// The scroll bar goes where the hand goes, and the strip's place is where the handle is.
@main @MainActor struct CheckShore {
  static func main() {
    NSApplication.shared.setActivationPolicy(.prohibited)
    let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 500, height: 600), styleMask: [.borderless], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    let all = window.contentView!, pages = NSScrollView(frame: all.bounds), side = ShoreView(frame: CGRect(x: 464, y: 100, width: 36, height: 400))
    pages.documentView = Long(frame: CGRect(x: 0, y: 0, width: 500, height: 10_000))
    [pages, side].forEach(all.addSubview)
    var said: [(page: Int, down: CGFloat, done: Bool)] = []
    side.shore.slid = { said.append(($0, $1, $2)) }
    side.share = 1
    side.shapes = [2, 16, 2]
    side.show(pale: "pale", night: "night", font: "")
    side.layoutSubtreeIfNeeded()
    let shore = side.shore, line = NSPoint(x: 464 + Shore.line, y: 300)
    func taken(_ at: NSPoint) -> Bool {
      ShoreView.under(NSEvent.mouseEvent(with: .leftMouseDown, location: at, modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!, list: "strip") === side
    }
    side.list = "strip"
    precondition(shore.works && !taken(line), "it takes nothing while it's hidden")
    side.mouseEntered(with: NSEvent())
    precondition(taken(line) && !taken(NSPoint(x: 499, y: 300)) && !taken(NSPoint(x: 466, y: 300)), "it can be taken, and so can the window's edge")

    // 9400 is as far as it goes, and the bar is 44 long, so its middle goes from 22 to 378.
    func y(_ down: CGFloat) -> CGFloat { 22 + 356 * down / 9400 }
    pages.contentView.scroll(to: NSPoint(x: 0, y: 5000))
    precondition(abs(shore.middle - y(5000)) < 0.1, "half way down a tall page is half way down the line: \(shore.middle)")
    shore.press(y(5000) + 6)
    precondition(abs(shore.middle - y(5000)) < 0.1, "taken by its edge, it doesn't jump")
    shore.move(y(7000) + 6)
    precondition(said.last!.page == 2 && abs(said.last!.down - 6000) < 2 && !said.last!.done, "\(said.last!)")
    side.shapes = [2, 30, 2]
    precondition(abs(shore.middle - y(7000)) < 0.1, "a page that's measured now doesn't pull it out of your hand")
    shore.release()
    precondition(said.last!.done && shore.place(at: shore.middle).page == 2, "\(said.last!)")
    side.shapes = [2, 16, 2]

    shore.press(378)
    precondition(said.last!.page == 3 && abs(said.last!.down - 400) < 2, "the end is the last screen: \(said.last!)")
    shore.release()
    shore.press(22)
    precondition(said.last!.page == 1 && said.last!.down == 0, "and the top is the top")
    shore.release()

    var caught = 0
    shore.caught = { caught += 1 }
    shore.mark(stars: [.init(page: 3)], kept: [.init(page: 2, part: 0.5)])
    shore.press(y(8000))
    shore.move(y(9000) - 3)
    precondition(caught == 1 && said.last!.page == 3 && said.last!.down == 0, "it catches on a star: \(said.last!)")
    shore.move(y(5000) + 3)
    precondition(caught == 2 && said.last!.page == 2 && said.last!.down == 4000, "and on a note")
    shore.release()

    shore.patient = true
    let before = said.count
    shore.press(100)
    shore.move(200)
    precondition(said.count == before, "a server isn't asked for what goes past")
    shore.release()
    precondition(said.count == before + 1)

    side.mouseExited(with: NSEvent())
    side.up = true
    precondition(!shore.shown, "the controls and the scroll bar aren't up together")
    side.up = false
    precondition(shore.shown && !shore.close, "it's thin again, and it's still there for a moment")
    print("ok   the scroll bar of a strip")
  }
}
