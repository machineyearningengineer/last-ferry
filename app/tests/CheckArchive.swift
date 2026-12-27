import Foundation

@main struct CheckArchive {
  static func main() async throws {
    let root = URL(filePath: CommandLine.arguments[1], directoryHint: .isDirectory)
    let fm = FileManager.default
    let shelf = root.appending(path: "Shelf", directoryHint: .isDirectory)
    let night = root.appending(path: "Night.CBR"), day = root.appending(path: "Day.cb7")
    let (saved, record) = AsyncStream<String>.makeStream()
    let count = try await addComics([night, day, night, root.appending(path: "Dusk.cbr")], into: shelf, copies: false, saved: { record.yield($0) }) { _, _ in false }
    record.finish()
    var destinations = [String]()
    for await name in saved { destinations.append(name) }
    precondition(destinations == ["Night", "Day", "Night 2", "Dusk"])
    precondition(count == 4 && fm.fileExists(atPath: night.path) && fm.fileExists(atPath: day.path))
    for title in ["Night", "Day", "Night 2", "Dusk"] {
      let book = shelf.appending(path: title)
      let names = try fm.contentsOfDirectory(atPath: book.path).sorted()
      precondition(names == ["0001.png", "0002.png"])
      for (saved, original) in zip(names, ["2.png", "10.png"]) {
        let got = try Data(contentsOf: book.appending(path: saved))
        let wanted = try Data(contentsOf: root.appending(path: original))
        precondition(got == wanted)
      }
    }
    let solid = root.appending(path: "Solid.cbr")
    let original = try Data(contentsOf: solid)
    do {
      _ = try await addComics([solid], into: shelf, copies: false) { _, _ in false }
      // A newer system reader might support solid RAR4.
      try fm.removeItem(at: shelf.appending(path: "Solid"))
    } catch let error as ArchiveComic.Trouble {
      precondition(error.localizedDescription.contains("solid RAR") && error.localizedDescription.contains("CBZ"))
      precondition(!fm.fileExists(atPath: shelf.appending(path: "Solid").path))
    }
    let after = try Data(contentsOf: solid)
    precondition(original == after)
    for name in ["Traversal.cbr", "Damaged.cbr", "TooMany.cbr", "Empty.cbr", "Duplicate.cbr",
                 "BadCRC.cbr", "Linked.cb7", "Wrong.cbr", "Large.cb7"] {
      let file = root.appending(path: name)
      do {
        _ = try await addComics([file], into: shelf, copies: true) { _, _ in false }
        preconditionFailure("Accepted \(name)")
      } catch is ArchiveComic.Trouble {}
      precondition(!fm.fileExists(atPath: file.path))
      let books = try fm.contentsOfDirectory(atPath: shelf.path).sorted()
      precondition(books == ["Day", "Dusk", "Night", "Night 2"])
    }
    precondition(!fm.fileExists(atPath: root.appending(path: "escaped.png").path))
    print("CBR and CB7 passed. Order, bytes, originals, collisions, limits, unsafe names, links, damage and cleanup checked.")
  }
}
