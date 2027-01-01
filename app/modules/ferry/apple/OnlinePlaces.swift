#if !STREAM_TEST
  import FerryDoor
#endif
import Foundation

/// Where you are in what you read online, kept on this device. The shelf's own places belong to the engine, which only knows
/// chapters it has. The screens still decide what to do with it.
actor OnlinePlaces {
  #if !STREAM_TEST
    static let shared = OnlinePlaces { try home().appending(path: "online.json") }
    /// Only the engine knows which folder is in use. A new file in the other one would make it open an empty shelf.
    static func home() throws -> URL {
      guard let answer = ferry_ask("home", "{}") else { throw CocoaError(.fileNoSuchFile) }
      defer { ferry_free(answer) }
      return URL(filePath: try JSONDecoder().decode(String.self, from: Data(String(cString: answer).utf8)))
    }
  #endif

  struct Chapter: Codable, Equatable {
    /// The page of the server's list you know it from.
    var at = ""
    var page = 1, count = 0, done = false
    var marks: [Int] = []
    var title = "", series = ""
    /// How its first page looked, when nothing else said: down for a strip, ltr for a page.
    var looks = ""
    var when = Date(timeIntervalSince1970: 0)
    /// The one after it, and what it's called. Empty if it's the last. Nothing, if nobody has said.
    var next: String?, nextTitle: String?
  }
  /// The series a page of a server's list belongs to: its first page, and the name you opened it by.
  struct Home: Codable, Equatable { var at: String, title: String }
  struct Book: Codable {
    var version = 1
    /// By `SERVER/BOOK`. The same book can be listed in several places on a server, and it has one place in all of them.
    var chapters: [String: Chapter] = [:]
    /// Which way a series reads, once you've chosen. By `SERVER/SERIES`.
    var ways: [String: String] = [:]
    /// The same, for which pages sit side by side. The core says what to keep here.
    var pairs: [String: String]?
    /// By the page of the list a chapter is on. A long series has several.
    var homes: [String: Home]?
  }
  /// Enough for years of reading, and small enough to write in one go.
  private static let most = 5000
  private let place: @Sendable () throws -> URL
  private var open: (file: URL, book: Book)?
  init(_ place: @escaping @Sendable () throws -> URL) { self.place = place }

  private struct Told: Decodable {
    let id: String?, page: Int?, count: Int?, way: String?, off: Bool?, title: String?, series: String?, looks: String?, list: Bool?
    let done: Bool?, next: String?, nextTitle: String?, home: Home?, pairs: String?
  }
  private struct State: Encodable { let page: Int, marks: [Int], way: String, looks: String, series: String, pairs: String }
  private struct Row: Encodable { let id: String, page: Int, count: Int, done: Bool, title: String, series: String, when: Double, at: String, next: String?, nextTitle: String? }

  /// `id` is `online/AT/BOOK`, where `AT` is a page of a server's list.
  func answer(_ told: String) throws -> String {
    let asked = try JSONDecoder().decode(Told.self, from: Data(told.utf8))
    var book = try read()
    if asked.list == true {
      let rows = book.chapters.filter { $0.value.count > 0 && $0.value.at != "" }.sorted { $0.value.when > $1.value.when }
        .map { key, one in
          let home = book.homes?[one.at], id = "online/\(one.at)/\(key.split(separator: "/").last ?? "")"
          return Row(id: id, page: one.page, count: one.count, done: one.done, title: one.title, series: home?.title ?? one.series, when: one.when.timeIntervalSince1970, at: home?.at ?? "", next: one.next, nextTitle: one.nextTitle)
        }
      return try say(rows)
    }
    let parts = (asked.id ?? "").split(separator: "/").map(String.init)
    guard parts.count > 1, parts[0] == "online", let server = parts[1].split(separator: ".").first else { throw URLError(.badURL) }
    let at = parts[1]
    if var home = asked.home {
      // A page that doesn't know its name never takes away the one it has.
      if home.title == "" { home.title = book.name(home.at) }
      if home.title == "" { return "true" }
      if book.homes?[at] != home {
        book.homes = (book.homes ?? [:]).merging([at: home]) { $1 }
        try save(book)
      }
      return "true"
    }
    guard parts.count == 3 else { throw URLError(.badURL) }
    let id = "\(server)/\(parts[2])"
    var chapter = book.chapters[id] ?? Chapter()
    let was = chapter
    // It stays with its series when you meet it again somewhere else, such as in a list of what's new.
    if book.homes?[at] != nil || book.homes?[chapter.at] == nil { chapter.at = at }
    let known = chapter.at == at
    if known, let series = asked.series, series != "" { chapter.series = series }
    let series = chapter.series != "" ? chapter.series : book.homes?[chapter.at]?.title ?? ""
    let group = series == "" ? id : "\(server)/\(series)"
    if let way = asked.way {
      guard ["auto", "ltr", "rtl", "down"].contains(way) else { throw URLError(.badURL) }
      book.ways[group] = way == "auto" ? nil : way
      try save(book)
      return "true"
    }
    if let pairs = asked.pairs {
      book.pairs = (book.pairs ?? [:]).filter { $0.key != group }
      if !pairs.isEmpty { book.pairs?[group] = pairs }
      try save(book)
      return "true"
    }
    if let looks = asked.looks {
      chapter.looks = looks
      book.chapters[id] = chapter
      try save(book)
      return "true"
    }
    if asked.page.map({ $0 < 1 }) ?? (asked.off != nil) { throw URLError(.badURL) }
    if let off = asked.off, let page = asked.page {
      chapter.marks.removeAll { $0 == page }
      if !off { chapter.marks = (chapter.marks + [page]).sorted() }
      book.chapters[id] = chapter
      try save(book)
      return try say(chapter.marks)
    }
    if known {
      chapter.title = asked.title ?? chapter.title
      (chapter.next, chapter.nextTitle) = (asked.next ?? chapter.next, asked.nextTitle ?? chapter.nextTitle)
    }
    chapter.count = asked.count ?? chapter.count
    // Said from the list, without opening it. Unread is as if you never had, except for what you marked.
    if let done = asked.done {
      chapter.done = done
      chapter.page = done ? max(1, chapter.count) : 1
      chapter.when = done ? .now : Date(timeIntervalSince1970: 0)
      book.chapters[id] = done || !chapter.marks.isEmpty ? chapter : nil
      try save(book)
      return "true"
    }
    if let page = asked.page {
      chapter.page = page
      chapter.when = .now
      // The reader reports the last page once the last spread is showing.
      if chapter.count > 0, page >= chapter.count { chapter.done = true }
      book.chapters[id] = chapter
      try save(book)
      return "true"
    }
    if asked.count != nil { chapter.when = .now }
    if chapter != was {
      book.chapters[id] = chapter
      // The next one may be on the next page of the list. It's the same series.
      if known, let next = asked.next, let home = book.homes?[at], let page = Self.page(of: next), book.homes?[page] == nil { book.homes?[page] = home }
      try save(book)
    }
    // Somebody who finished it is reading it again.
    let start = chapter.page >= chapter.count ? 1 : max(1, chapter.page)
    // One strip is enough to know the series is drawn as strips. One ordinary page isn't, because a strip can open with a cover.
    let strips = chapter.looks == "" && series != ""
      && book.chapters.contains { $0.key.hasPrefix("\(server)/") && $0.value.series == series && $0.value.looks == "down" }
    return try say(State(page: start, marks: chapter.marks, way: book.ways[group] ?? "auto", looks: strips ? "down" : chapter.looks, series: book.homes?[chapter.at]?.title ?? "", pairs: book.pairs?[group] ?? ""))
  }
  /// Which page of a list it's on, from what a screen opens it by: `online.<book>.<page>`, where a page has dots of its own.
  private static func page(of release: String) -> String? {
    let parts = release.split(separator: ".", maxSplits: 2)
    return parts.count == 3 && parts[0] == "online" ? String(parts[2]) : nil
  }
  private func say(_ value: some Encodable) throws -> String { String(decoding: try JSONEncoder().encode(value), as: UTF8.self) }

  private func read() throws -> Book {
    if let open { return open.book }
    let file = try place()
    var found = Book()
    do {
      let raw = try Data(contentsOf: file)
      if let kept = try? JSONDecoder().decode(Book.self, from: raw), kept.version == 1 {
        found = kept.byBook().named()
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

extension OnlinePlaces.Chapter {
  /// Earlier files say less about a chapter.
  init(from decoder: Decoder) throws {
    let it = try decoder.container(keyedBy: CodingKeys.self)
    at = try it.decodeIfPresent(String.self, forKey: .at) ?? ""
    page = try it.decodeIfPresent(Int.self, forKey: .page) ?? 1
    count = try it.decodeIfPresent(Int.self, forKey: .count) ?? 0
    done = try it.decodeIfPresent(Bool.self, forKey: .done) ?? (count > 0 && page >= count)
    marks = try it.decodeIfPresent([Int].self, forKey: .marks) ?? []
    title = try it.decodeIfPresent(String.self, forKey: .title) ?? ""
    series = try it.decodeIfPresent(String.self, forKey: .series) ?? ""
    looks = try it.decodeIfPresent(String.self, forKey: .looks) ?? ""
    when = try it.decodeIfPresent(Date.self, forKey: .when) ?? Date(timeIntervalSince1970: 0)
    next = try it.decodeIfPresent(String.self, forKey: .next)
    nextTitle = try it.decodeIfPresent(String.self, forKey: .nextTitle)
  }
}
extension OnlinePlaces.Book {
  /// What the series at a page of a list is called, from its home, or else from the chapter of it you read last.
  fileprivate func name(_ at: String) -> String {
    if let title = homes?[at]?.title, title != "" { return title }
    return chapters.values.filter { $0.series != "" && ($0.at == at || homes?[$0.at]?.at == at) }.max { $0.when < $1.when }?.series ?? ""
  }
  /// A version on 1 January 2027 kept some series with no name. Their chapters still know it.
  fileprivate func named() -> Self {
    var new = self
    for (page, home) in homes ?? [:] where home.title == "" {
      let title = name(home.at)
      new.homes?[page] = title == "" ? nil : .init(at: home.at, title: title)
    }
    return new
  }
  /// Some files keep a chapter once for every list it was opened from, as `online/AT/BOOK`, and a direction by `online/AT`.
  fileprivate func byBook() -> Self {
    var new = self
    var names: [String: String] = [:]
    for (key, one) in chapters.sorted(by: { $0.value.when < $1.value.when }) {
      let parts = key.split(separator: "/").map(String.init)
      guard parts.count == 3, parts[0] == "online", let server = parts[1].split(separator: ".").first else { continue }
      let id = "\(server)/\(parts[2])", other = new.chapters[id]
      // The one you read last says where you are.
      var one = one
      one.at = homes?[parts[1]] == nil && other.map { homes?[$0.at] != nil } == true ? other!.at : parts[1]
      one.marks = Set(one.marks + (other?.marks ?? [])).sorted()
      (new.chapters[key], new.chapters[id]) = (nil, one)
      if one.series != "" { names[parts[1]] = one.series }
    }
    func moved(_ all: [String: String]) -> [String: String] {
      var new = all
      for (key, value) in all where key.hasPrefix("online/") {
        let at = String(key.dropFirst(7))
        new[key] = nil
        if let server = at.split(separator: ".").first, let name = names[at] ?? homes?[at]?.title { new["\(server)/\(name)"] = value }
      }
      return new
    }
    (new.ways, new.pairs) = (moved(ways), pairs.map(moved))
    return new
  }
}
