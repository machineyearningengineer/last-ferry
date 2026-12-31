#if !STREAM_TEST
  import FerryDoor
#endif
import Foundation

/// Where you are in chapters you read from a server without keeping them. The engine's own places belong to chapters it has,
/// so these are in a small file beside them, on this device only.
actor OnlinePlaces {
  #if !STREAM_TEST
    static let shared = OnlinePlaces {
      // Only the engine knows which of a Mac's two folders is in use. A new file in the other one would make the next start
      // choose it, and open an empty shelf.
      guard let answer = ferry_ask("home", "{}") else { throw CocoaError(.fileNoSuchFile) }
      defer { ferry_free(answer) }
      let home = try JSONDecoder().decode(String.self, from: Data(String(cString: answer).utf8))
      return URL(filePath: home).appending(path: "online.json")
    }
  #endif

  private struct Chapter: Codable, Equatable {
    var page = 1, count = 0
    var marks: [Int] = []
    /// The series it was opened from, and how its first page looked: down for a strip, ltr for a page.
    var series = "", looks = ""
    var when = Date(timeIntervalSince1970: 0)
  }
  private struct Book: Codable {
    var version = 1
    var chapters: [String: Chapter] = [:]
    /// Which way a series reads, once you've chosen.
    var ways: [String: String] = [:]
  }
  /// Enough for years of reading, and small enough to write in one go.
  private static let most = 5000
  private let place: @Sendable () throws -> URL
  private var open: (file: URL, book: Book)?
  init(_ place: @escaping @Sendable () throws -> URL) { self.place = place }

  private struct Told: Decodable {
    let id: String, page: Int?, count: Int?, way: String?, off: Bool?, series: String?, looks: String?
  }
  private struct State: Encodable { let page: Int, marks: [Int], way: String, looks: String }

  /// `id` is `online/AT/BOOK`. With nothing else but a `count`, it answers where to start. Otherwise it writes down a `page`,
  /// a bookmark if there's an `off` too, a `way` to read the series, or how a chapter `looks`.
  func answer(_ told: String) throws -> String {
    let asked = try JSONDecoder().decode(Told.self, from: Data(told.utf8))
    // The same book can be listed in several places on a server, and it has one place in all of them.
    let parts = asked.id.split(separator: "/")
    guard parts.count == 3, parts[0] == "online", let server = parts[1].split(separator: ".").first else { throw URLError(.badURL) }
    let id = "\(server)/\(parts[2])"
    var book = try read()
    var chapter = book.chapters[id] ?? Chapter()
    let was = chapter
    let group = chapter.series.isEmpty ? id : "\(server)/\(chapter.series)"
    if let way = asked.way {
      guard ["auto", "ltr", "rtl", "down"].contains(way) else { throw URLError(.badURL) }
      book.ways[group] = way == "auto" ? nil : way
      try save(book)
      return "true"
    }
    if let looks = asked.looks {
      chapter.looks = looks
      book.chapters[id] = chapter
      try save(book)
      return "true"
    }
    if let page = asked.page {
      guard page > 0 else { throw URLError(.badURL) }
      if let off = asked.off {
        chapter.marks.removeAll { $0 == page }
        if !off { chapter.marks = (chapter.marks + [page]).sorted() }
      } else {
        chapter.page = page
      }
      chapter.when = .now
      book.chapters[id] = chapter
      try save(book)
      return asked.off == nil ? "true" : try say(chapter.marks)
    }
    chapter.count = asked.count ?? chapter.count
    chapter.series = asked.series ?? chapter.series
    if chapter != was {
      chapter.when = .now
      book.chapters[id] = chapter
      try save(book)
    }
    // Somebody who finished it is reading it again. The reader says the last page once the last spread is showing.
    let start = chapter.page >= chapter.count ? 1 : chapter.page
    let now = chapter.series.isEmpty ? id : "\(server)/\(chapter.series)"
    // One strip is enough to know the series is drawn as strips. One ordinary page isn't, because a strip can open with a cover.
    let strips = chapter.looks.isEmpty && !chapter.series.isEmpty
      && book.chapters.contains { $0.key.hasPrefix("\(server)/") && $0.value.series == chapter.series && $0.value.looks == "down" }
    return try say(State(page: start, marks: chapter.marks, way: book.ways[now] ?? "auto", looks: strips ? "down" : chapter.looks))
  }
  private func say(_ value: some Encodable) throws -> String { String(decoding: try JSONEncoder().encode(value), as: UTF8.self) }

  private func read() throws -> Book {
    if let open { return open.book }
    let file = try place()
    var found = Book()
    do {
      let raw = try Data(contentsOf: file)
      if let kept = try? JSONDecoder().decode(Book.self, from: raw), kept.version == 1 {
        found = kept
      } else {
        // Written by something newer, or damaged. It's set aside, never written over.
        try FileManager.default.moveItem(at: file, to: file.deletingPathExtension().appendingPathExtension("\(UUID().uuidString).json"))
      }
    } catch CocoaError.fileReadNoSuchFile {}
    open = (file, found)
    return found
  }
  private func save(_ new: Book) throws {
    guard let file = open?.file else { throw CocoaError(.fileNoSuchFile) }
    var new = new
    if new.chapters.count > Self.most {
      let old = new.chapters.filter { $0.value.marks.isEmpty }.sorted { $0.value.when < $1.value.when }
      for (id, _) in old.prefix(new.chapters.count - Self.most) { new.chapters[id] = nil }
    }
    // It's small, so it's written each time. Then quitting never loses a page, and a full disk is reported.
    try JSONEncoder().encode(new).write(to: file, options: .atomic)
    // What you read is nobody else's business.
    try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    open = (file, new)
  }
}
