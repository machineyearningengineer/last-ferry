// A wholly local PDF, with a portrait red page and a landscape blue page. No internet, app data or test downloads.
import CoreGraphics
import Foundation
import ImageIO

@main struct CheckPDF {
  static func make(_ file: URL, count: Int = 2, badLast: Bool = false, locked: Bool = false) {
    var media = CGRect(x: 0, y: 0, width: 60, height: 100)
    let options = locked ? [kCGPDFContextUserPassword: "test", kCGPDFContextOwnerPassword: "owner"] as CFDictionary : nil
    let pdf = CGContext(file as CFURL, mediaBox: &media, options)!
    for n in 1...count {
      var box = n == 1 ? media : CGRect(x: 10, y: 20, width: badLast ? 16000 : 100, height: 60)
      pdf.beginPage(mediaBox: &box)
      pdf.setFillColor(red: n == 1 ? 1 : 0, green: 0, blue: n == 1 ? 0 : 1, alpha: 1)
      pdf.fill(box)
      pdf.endPage()
    }
    pdf.closePDF()
  }

  static func check(_ image: URL, red: Bool) {
    let source = CGImageSourceCreateWithURL(image as CFURL, nil)!
    let page = CGImageSourceCreateImageAtIndex(source, 0, nil)!
    precondition((page.width, page.height) == (red ? (180, 300) : (300, 180)))
    let canvas = CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                           space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    // The page fills its picture, all the way into the corners.
    for (x, y) in [(page.width / 2, page.height / 2), (3, 3), (page.width - 4, page.height - 4)] {
      canvas.draw(page, in: CGRect(x: -x, y: -y, width: page.width, height: page.height))
      let pixel = canvas.data!.assumingMemoryBound(to: UInt8.self)
      precondition(pixel[red ? 0 : 2] > 220 && pixel[1] < 20 && pixel[red ? 2 : 0] < 20)
    }
  }

  // CI has already built the reader. Ask it to open the generated pictures in a fresh shelf.
  static func readBack(_ root: URL, _ comic: URL) throws {
    let fm = FileManager.default
    let cli = URL(fileURLWithPath: fm.currentDirectoryPath).deletingLastPathComponent().appending(path: "target/release/ferry")
    guard fm.isExecutableFile(atPath: cli.path) else { return }
    let shelf = root.appending(path: "Check")
    try fm.createDirectory(at: shelf, withIntermediateDirectories: false)
    try fm.copyItem(at: comic, to: shelf.appending(path: "Harbour"))
    func ask(_ name: String) throws -> Data {
      let process = Process(), output = Pipe()
      process.executableURL = cli
      process.arguments = [name, shelf.path, "--data", root.appending(path: "Index").path, "--json"]
      process.standardOutput = output
      try process.run()
      let data = output.fileHandleForReading.readDataToEndOfFile()
      process.waitUntilExit()
      precondition(process.terminationStatus == 0)
      return data
    }
    _ = try ask("look")
    let list = try JSONSerialization.jsonObject(with: ask("shelf")) as! [String: Any]
    let works = list["works"] as! [[String: Any]]
    precondition(works.count == 1 && works[0]["title"] as? String == "Harbour" && works[0]["pages"] as? Int == 2)
    print("Ferry opened one comic with two pages.")
  }

  static func main() async throws {
    let fm = FileManager.default
    let root = fm.temporaryDirectory.appending(path: UUID().uuidString)
    try fm.createDirectory(at: root, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    defer { try? fm.removeItem(at: root) }
    let shelf = root.appending(path: "Shelf")
    let file = root.appending(path: "Harbour.PDF")
    make(file)
    let original = try Data(contentsOf: file)
    let (messages, report) = AsyncStream<String>.makeStream()
    let (saved, record) = AsyncStream<String>.makeStream()
    let count = try await addComics([file, file], into: shelf, copies: false, progress: { report.yield($0) }, saved: { record.yield($0) }) { _, _ in false }
    record.finish()
    var destinations = [String]()
    for await name in saved { destinations.append(name) }
    precondition(destinations == ["Harbour", "Harbour 2"])
    report.finish()
    var steps = [String]()
    for await message in messages { steps.append(message) }
    precondition(steps == ["Copying 1 of 2", "Copying 2 of 2", ""])
    let after = try Data(contentsOf: file)
    precondition(count == 2 && after == original)
    for name in ["Harbour", "Harbour 2"] {
      let comic = shelf.appending(path: name)
      let pages = try fm.contentsOfDirectory(atPath: comic.path).sorted()
      precondition(pages == ["0001.jpg", "0002.jpg"])
      check(comic.appending(path: pages[0]), red: true)
      check(comic.appending(path: pages[1]), red: false)
    }

    try readBack(root, shelf.appending(path: "Harbour"))
    let damaged = root.appending(path: "Damaged.pdf")
    let many = root.appending(path: "Many.pdf")
    let locked = root.appending(path: "Locked.pdf")
    let huge = root.appending(path: "Huge.pdf")
    let good = root.appending(path: "Good.pdf")
    make(damaged, badLast: true)
    make(many, count: 501)
    make(locked, locked: true)
    precondition(CGPDFDocument(locked as CFURL)?.isUnlocked == false)
    make(good)
    try Data([0]).write(to: huge)
    let handle = try FileHandle(forWritingTo: huge)
    try handle.truncate(atOffset: 128 * 1024 * 1024 + 1)
    try handle.close()
    let copies = [damaged, many, locked, huge, good]
    do {
      _ = try await addComics(copies, into: shelf, copies: true) { _, _ in false }
      preconditionFailure("A rejected book must be reported")
    } catch let report as ImportSummary {
      precondition(report.added == 1 && report.total == 5)
      precondition(report.reasons.count == 3)
      precondition(report.missed == ["Damaged.pdf", "Many.pdf", "Locked.pdf"])
      precondition(report.localizedDescription.contains("and 1 more"))
      precondition(report.localizedDescription.contains("Retry only"))
      precondition(!report.localizedDescription.contains(root.path))
    }
    precondition(copies.allSatisfy { !fm.fileExists(atPath: $0.path) })
    let left = try fm.contentsOfDirectory(atPath: shelf.path).sorted()
    precondition(left == ["Good", "Harbour", "Harbour 2"])
    print("PDF import passed. Pages, colours, order, original, name collisions, limits, locked books and cleanup checked.")
  }
}
