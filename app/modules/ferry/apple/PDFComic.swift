import CoreGraphics
import Foundation
import ImageIO
import PDFKit
import UniformTypeIdentifiers

/// A PDF becomes one ordinary folder of numbered pictures. Keep all the work off the drawing thread.
nonisolated func addComics(
  _ files: [URL], into shelf: URL, copies: Bool,
  progress: @escaping @Sendable (String) -> Void = { _ in }, saved: @escaping @Sendable (String) -> Void = { _ in }, other: @escaping @Sendable (URL, URL) -> Bool
) async throws -> Int64 {
  let task = Task.detached(priority: .userInitiated) {
    var budget = PDFComic()
    var archives = ArchiveComic()
    var added: Int64 = 0
    var skipped: Error?
    var reasons = [String]()
    var missed = [String]()
    func failed(_ file: URL, _ error: Error) {
      skipped = error
      let reason = (error as? LocalizedError)?.errorDescription ?? CopyFailure().localizedDescription
      if !reasons.contains(reason) { reasons.append(reason) }
      if missed.count < 3 {
        let name = file.lastPathComponent.components(separatedBy: .controlCharacters).joined(separator: " ")
        missed.append(String(name.prefix(60)) + (name.count > 60 ? "…" : ""))
      }
    }
    defer { progress("") }
    for (index, file) in files.enumerated() {
      if !Task.isCancelled { progress("Copying \(index + 1) of \(files.count)") }
      let kind = file.pathExtension.lowercased()
      if ["pdf", "cbr", "cb7"].contains(kind) && !file.hasDirectoryPath {
        // The phone's file chooser made a disposable copy. A Mac opens the original in place.
        defer { if copies { try? FileManager.default.removeItem(at: file) } }
        do {
          if kind == "pdf" { saved(try budget.add(file, into: shelf)) }
          else { saved(try archives.add(file, into: shelf)) }
          added += 1
        } catch {
          failed(file, error)
        }
      } else if !Task.isCancelled {
        if other(file, shelf) { added += 1 }
        else { failed(file, CopyFailure()) }
      }
    }
    try Task.checkCancellation()
    if let skipped {
      if files.count == 1 { throw skipped }
      throw ImportSummary(added: added, total: files.count, reasons: reasons, missed: missed)
    }
    return added
  }
  return try await withTaskCancellationHandler { try await task.value } onCancel: { task.cancel() }
}

struct ImportSummary: LocalizedError {
  let added: Int64
  let total: Int
  let reasons: [String]
  let missed: [String]
  var errorDescription: String? {
    let more = total - Int(added) - missed.count
    let names = missed.joined(separator: ", ") + (more > 0 ? " and \(more) more" : "")
    let next = added == 0 ? "Your originals are safe." : "Retry only the files that failed."
    return "Added \(added) of \(total). Couldn’t add \(names). \(next) " + reasons.joined(separator: " ")
  }
}

private struct CopyFailure: LocalizedError {
  var errorDescription: String? { "Some files couldn’t be copied. Your originals are safe. Check the space on this device and try again." }
}

struct PDFComic {
  enum Trouble: LocalizedError {
    case unreadable, large, locked, write
    var errorDescription: String? {
      switch self {
      case .unreadable: "A PDF couldn’t be read. Try another copy."
      case .large: "Too much for one import. Try a smaller PDF or choose fewer files."
      case .locked: "A PDF is locked. Choose a copy you can open and copy pages from."
      case .write: "Couldn’t save the PDF pages. Check the space on your device."
      }
    }
  }

  // A single selection shares these limits. Never hold two rendered pages at once.
  private var pages = 500
  private var pixels = 1_200_000_000
  private var output = 384 * 1024 * 1024
  private var input = 256 * 1024 * 1024
  nonisolated mutating func add(_ file: URL, into shelf: URL) throws -> String {
    try Task.checkCancellation()
    let info = try file.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey, .isSymbolicLinkKey])
    guard info.isRegularFile == true, info.isSymbolicLink != true, let size = info.fileSize, size > 0 else { throw Trouble.unreadable }
    guard size <= min(input, 128 * 1024 * 1024), pages > 0 else { throw Trouble.large }
    input -= size
    guard let document = CGPDFDocument(file as CFURL) else { throw Trouble.unreadable }
    guard document.isUnlocked, document.allowsCopying else { throw Trouble.locked }
    // The words go in with the pages, so they can be highlighted.
    let text = PDFDocument(url: file)
    let count = document.numberOfPages
    guard count > 0 else { throw Trouble.unreadable }
    guard count <= pages else { throw Trouble.large }
    pages -= count

    let fm = FileManager.default
    try fm.createDirectory(at: shelf, withIntermediateDirectories: true)
    // A private temporary directory on the shelf's volume lets one move publish the complete comic.
    let stage = try fm.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: shelf, create: true)
    defer { try? fm.removeItem(at: stage) }
    let book = stage.appending(path: "pages", directoryHint: .isDirectory)
    try fm.createDirectory(at: book, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    for number in 1...count {
      try Task.checkCancellation()
      try autoreleasepool {
        guard let page = document.page(at: number) else { throw Trouble.unreadable }
        let bytes = try render(page, text?.page(at: number - 1))
        guard bytes.count <= output else { throw Trouble.large }
        output -= bytes.count
        try bytes.write(to: book.appending(path: String(format: "%04d.jpg", number)), options: .withoutOverwriting)
      }
    }
    try Task.checkCancellation()
    let name = file.deletingPathExtension().lastPathComponent
    let title = name.hasPrefix(".") || name == "__MACOSX" || name.isEmpty ? "Comic" : name
    for n in 1...99 {
      let destination = shelf.appending(path: n == 1 ? title : "\(title) \(n)", directoryHint: .isDirectory)
      do {
        try fm.moveItem(at: book, to: destination)
        return destination.lastPathComponent
      } catch CocoaError.fileWriteFileExists { continue }
    }
    throw Trouble.write
  }

  private nonisolated mutating func render(_ page: CGPDFPage, _ text: PDFPage?) throws -> Data {
    let crop = page.getBoxRect(.cropBox).intersection(page.getBoxRect(.mediaBox))
    let longest = max(crop.width, crop.height)
    guard !crop.isNull, !crop.isInfinite, crop.minX.isFinite, crop.minY.isFinite,
      longest <= 14400, min(crop.width, crop.height) >= 1 else { throw Trouble.unreadable }
    let rotated = page.rotationAngle % 180 != 0
    let scale = min(3, 2560 / longest)
    let width = Int(((rotated ? crop.height : crop.width) * scale).rounded(.up))
    let height = Int(((rotated ? crop.width : crop.height) * scale).rounded(.up))
    guard width * height <= pixels else { throw Trouble.large }
    pixels -= width * height
    guard let canvas = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
    else { throw Trouble.write }
    let rect = CGRect(x: 0, y: 0, width: width, height: height)
    canvas.setFillColor(gray: 1, alpha: 1)
    canvas.fill(rect)
    // Apple only ever makes a page smaller this way, so it's placed at its own size first and then made bigger.
    let own = CGRect(x: 0, y: 0, width: rotated ? crop.height : crop.width, height: rotated ? crop.width : crop.height)
    let drawn = page.getDrawingTransform(.cropBox, rect: own, rotate: 0, preserveAspectRatio: true)
      .concatenating(CGAffineTransform(scaleX: rect.width / own.width, y: rect.height / own.height))
    canvas.concatenate(drawn)
    canvas.drawPDFPage(page)
    let bytes = NSMutableData()
    guard let image = canvas.makeImage(), let sink = CGImageDestinationCreateWithData(bytes, UTType.jpeg.identifier as CFString, 1, nil)
    else { throw Trouble.write }
    CGImageDestinationAddImage(sink, image, [kCGImageDestinationLossyCompressionQuality: 0.92] as CFDictionary)
    guard CGImageDestinationFinalize(sink) else { throw Trouble.write }
    guard let text else { return bytes as Data }
    return PageWords.of(text, drawn: drawn, size: rect.size).kept(in: bytes as Data)
  }
}
