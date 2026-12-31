// Words from a real PDF, through the picture it becomes and back, and what a drag across them chooses. No app and no library.
import AppKit
import PDFKit

@main struct CheckWords {
  static func pdf(_ file: URL, turned: Bool) {
    var media = CGRect(x: 0, y: 0, width: 400, height: 600)
    let pdf = CGContext(file as CFURL, mediaBox: &media, nil)!
    pdf.beginPDFPage(nil)
    func write(_ text: String, _ y: CGFloat) {
      let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [.font: NSFont(name: "Helvetica", size: 20)!]))
      pdf.textPosition = CGPoint(x: 40, y: y)
      CTLineDraw(line, pdf)
    }
    write("The tide went out", 500)
    write("and took the boat.", 470)
    write("The tide went out", 100)
    pdf.endPDFPage()
    pdf.closePDF()
    if turned {
      let document = PDFDocument(url: file)!
      document.page(at: 0)!.rotation = 90
      precondition(document.write(to: file))
    }
  }
  static func near(_ a: CGFloat, _ b: CGFloat, _ by: CGFloat = 150) -> Bool { abs(a - b) <= by }

  // A real mouse on the real Mac view, away from the screen.
  @MainActor static func mouse(_ image: CGImage, _ words: PageWords) {
    _ = NSApplication.shared
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 500, height: 600), styleMask: [], backing: .buffered, defer: false)
    let stage = DeskStage(frame: NSRect(x: 0, y: 0, width: 500, height: 600))
    window.contentView = stage
    stage.desk.layer.words = words
    stage.picture = image
    stage.layoutSubtreeIfNeeded()
    var lit = "", dots = 0, chosen: String?
    stage.desk.lit = { quote, _ in lit = quote }
    stage.desk.drew = { dots = $0.count }
    stage.desk.chose = { chosen = $0 }
    // The page is 400 wide in the middle of 500, and a window counts up from the bottom.
    func event(_ kind: NSEvent.EventType, _ n: Int) -> NSEvent {
      let box = words.all[n].box
      return NSEvent.mouseEvent(with: kind, location: NSPoint(x: 50 + box.midX / 25, y: 600 - box.midY * 0.06), modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
    }
    stage.mouseDown(with: event(.leftMouseDown, 1)); stage.mouseDragged(with: event(.leftMouseDragged, 2)); stage.mouseUp(with: event(.leftMouseUp, 3))
    precondition(lit == "tide went out", lit)
    stage.mouseDown(with: event(.leftMouseDown, 1)); stage.mouseUp(with: event(.leftMouseUp, 1))
    precondition(chosen == "")
    stage.desk.tool = .pen
    stage.mouseDown(with: event(.leftMouseDown, 0)); stage.mouseDragged(with: event(.leftMouseDragged, 2)); stage.mouseUp(with: event(.leftMouseUp, 5))
    precondition(dots == 3, "\(dots)")
  }
  /// Makes a comic from a PDF for a trial of the whole app, and says where some of its words are.
  static func make(_ shelf: URL, _ root: URL) async throws {
    let file = root.appending(path: "Low Tide.pdf")
    pdf(file, turned: false)
    _ = try await addComics([file], into: shelf, copies: false) { _, _ in false }
    let words = PageWords.read(try Data(contentsOf: shelf.appending(path: "Low Tide/0001.jpg")))
    print(words.boxes(0...5).flatMap { [$0.minX, $0.minY, $0.width, $0.height] }.map { String(Int($0)) }.joined(separator: " "))
  }

  @MainActor static func main() async throws {
    let root = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: root) }
    if CommandLine.arguments.count > 1 { return try await make(URL(filePath: CommandLine.arguments[1]), root) }
    for turned in [false, true] {
      let file = root.appending(path: turned ? "Turned.pdf" : "Tide.pdf"), shelf = root.appending(path: "Shelf")
      pdf(file, turned: turned)
      _ = try await addComics([file], into: shelf, copies: false) { _, _ in false }
      let page = try Data(contentsOf: shelf.appending(path: turned ? "Turned/0001.jpg" : "Tide/0001.jpg"))
      let words = PageWords.read(page)
      precondition(words.all.map(\.text) == "The tide went out and took the boat. The tide went out".split(separator: " ").map(String.init), "\(words.all)")
      let image = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithData(page as CFData, nil)!, 0, nil)!
      precondition((image.width > image.height) == turned)
      if turned { continue }
      // Forty points in from the left of four hundred, and a hundred down from the top of six hundred.
      let the = words.all[0].box
      precondition(near(the.minX, 1000) && near(the.maxY, 10000 * 100 / 600), "\(the)")
      // The ink really is under the box, and there's none beside it.
      func dark(_ box: CGRect) -> Bool {
        let cut = image.cropping(to: CGRect(x: box.minX * CGFloat(image.width) / 10000, y: box.minY * CGFloat(image.height) / 10000, width: box.width * CGFloat(image.width) / 10000, height: box.height * CGFloat(image.height) / 10000))!
        let dots = NSBitmapImageRep(cgImage: cut)
        return (0..<dots.pixelsWide).contains { x in (0..<dots.pixelsHigh).contains { dots.colorAt(x: x, y: $0)!.brightnessComponent < 0.4 } }
      }
      precondition(words.all.allSatisfy { dark($0.box) } && !dark(CGRect(x: 6500, y: 1000, width: 3000, height: 700)))

      mouse(image, words)
      let desk = Desk()
      desk.layer.words = words
      var lit: (String, [CGRect])?, chosen: String?, drawn: [CGPoint] = []
      desk.lit = { lit = ($0, $1) }
      desk.chose = { chosen = $0 }
      desk.drew = { drawn = $0 }
      func middle(_ n: Int) -> CGPoint { CGPoint(x: words.all[n].box.midX, y: words.all[n].box.midY) }
      desk.began(middle(1)); desk.moved(middle(3)); desk.ended(middle(5), tapped: false)
      precondition(lit?.0 == "tide went out and took" && lit?.1.count == 2, "\(String(describing: lit))")
      // Backwards is the same words.
      desk.began(middle(5)); desk.ended(middle(1), tapped: false)
      precondition(lit?.0 == "tide went out and took")
      // From where there are no words, it's a box.
      desk.began(CGPoint(x: 1000, y: 4000)); desk.ended(CGPoint(x: 500, y: 5000), tapped: false)
      precondition(lit?.0 == "" && lit?.1 == [CGRect(x: 500, y: 4000, width: 500, height: 1000)])
      // Past the edge stops at the edge.
      desk.tool = .pen
      desk.began(CGPoint(x: 9000, y: 9000)); desk.moved(CGPoint(x: 9500, y: 9200)); desk.ended(CGPoint(x: 12000, y: 9300), tapped: false)
      precondition(drawn == [CGPoint(x: 9000, y: 9000), CGPoint(x: 9500, y: 9200), CGPoint(x: 10000, y: 9300)])

      // The second time these words are on the page is another place, and the nearest one wins.
      let first = words.boxes(0...3), second = words.boxes(8...11)
      precondition(words.find("The tide went out", near: first[0]) == first && words.find("The tide went out", near: second[0]) == second)
      precondition(words.find("The tide came in", near: first[0]) == nil)
      // Somebody fixed the page and the words moved down. The highlight goes with them.
      var fixed = words
      for n in fixed.all.indices { fixed.all[n].box.origin.y += 300 }
      var mark = PageMark(id: "a", page: 1, quote: "and took the boat.")
      mark.boxes = words.boxes(4...7).map { [$0.minX, $0.minY, $0.width, $0.height].map { Double($0) } }
      precondition(mark.placed(fixed) == fixed.boxes(4...7) && mark.placed(PageWords()) == mark.rects)
      desk.tool = .light
      desk.show([mark], again: true)
      desk.began(middle(5)); desk.ended(middle(5), tapped: true)
      precondition(chosen == "a")
      desk.began(CGPoint(x: 5000, y: 5000)); desk.ended(CGPoint(x: 5000, y: 5000), tapped: true)
      precondition(chosen == "")
    }
    precondition(PageWords.read(Data([0xFF, 0xD8, 0xFF, 0xFE, 0xFF, 0xFF])) == PageWords() && PageWords.read(Data()) == PageWords())
    print("Words from a PDF, highlights, boxes and lines checked.")
  }
}
