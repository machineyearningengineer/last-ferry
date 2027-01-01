import Foundation

/// How wide and tall the pages of online chapters are. A server doesn't say, so each is known once it's been here. Kept until
/// the app closes, so a chapter you open again is laid out right from the start.
final class Shapes: @unchecked Sendable {
  static let shared = Shapes()
  struct Shape: Equatable { let wide: Int, tall: Int }
  /// Far more than anybody reads in one go.
  private static let most = 50_000
  private let lock = NSLock()
  private var all: [String: Shape] = [:]

  /// Whether that's news.
  @discardableResult func add(_ print: String, wide: Int, tall: Int) -> Bool {
    guard print.hasPrefix("online/"), wide > 0, tall > 0 else { return false }
    return lock.withLock {
      if all.count >= Self.most { all.removeAll() }
      return all.updateValue(Shape(wide: wide, tall: tall), forKey: print) != Shape(wide: wide, tall: tall)
    }
  }
  subscript(_ print: String) -> Shape? { lock.withLock { all[print] } }
  /// The ones of a chapter, for the screens: each page, how wide it is and how tall.
  func answer(_ chapter: String) throws -> String {
    let known = lock.withLock { all.filter { $0.key.hasPrefix(chapter + "/") } }
    let pages = known.compactMap { one in Int(one.key.dropFirst(chapter.count + 1)).map { [$0, one.value.wide, one.value.tall] } }
    return String(decoding: try JSONEncoder().encode(pages), as: UTF8.self)
  }
}

extension Page {
  /// The same page in its real shape, if that's been learnt since.
  var known: Page {
    guard let shape = Shapes.shared[print] else { return self }
    return Page(at: at, print: print, wide: Double(shape.wide), tall: Double(shape.tall), opens: opens, alt: alt)
  }
}

/// Which pages of an online chapter sit side by side, asked again as their shapes become known. The core decides, and it
/// never moves what you've already seen.
struct Pairing {
  /// Asks the core. It answers at once.
  var ask: (String) -> String? = { _ in nil }
  private var pages: [Page] = [], shift = "", about = ""
  /// Where each row that's been on the screen starts, and how many pages it has.
  private var seen: [Int: Int] = [:]
  private struct Told: Encodable { let pages: [[Int]], kept: [[Int]], shift: String }
  private struct Said: Decodable { let rows: [Int] }

  init() {}
  /// A chapter from the shelf comes with its shapes, so its rows are right already.
  mutating func open(_ rows: [[Page]], shift: String) -> [[Page]] {
    let all = rows.flatMap { $0 }
    // The screen only pairs them again when you ask for something, and then what you saw can move.
    let now = shift + all.map { "\($0.print) \($0.wide)x\($0.tall)" }.joined() + "\(rows.map(\.count))"
    if now != about { (about, seen) = (now, [:]) }
    (pages, self.shift) = (all.first?.print.hasPrefix("online/") == true ? all : [], shift)
    return again() ?? rows
  }
  mutating func saw(_ numbers: [Int]) {
    if !pages.isEmpty, let first = numbers.min() { seen[first - 1] = numbers.count }
  }
  mutating func again() -> [[Page]]? {
    guard !pages.isEmpty else { return nil }
    pages = pages.map(\.known)
    let told = Told(pages: pages.map { [Int($0.wide), Int($0.tall)] }, kept: seen.map { [$0.key, $0.value] }, shift: shift)
    guard let raw = try? JSONEncoder().encode(told), let said = ask(String(decoding: raw, as: UTF8.self)),
          let counts = try? JSONDecoder().decode(Said.self, from: Data(said.utf8)).rows,
          counts.allSatisfy({ $0 > 0 }), counts.reduce(0, +) == pages.count else { return nil }
    var from = 0
    return counts.map { count in
      defer { from += count }
      return Array(pages[from..<from + count])
    }
  }
}
