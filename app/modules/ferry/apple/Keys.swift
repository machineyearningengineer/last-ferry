import Foundation

/// One key the pages answer to, from the list in `screens/keys.contract`. `chord` is written the way that list writes it.
struct BookKey: Equatable {
  let chord: String, act: String, says: String

  static func all(_ told: String) -> [BookKey] {
    told.split(separator: "\n").compactMap { line in
      let bits = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
      return bits.count == 3 ? BookKey(chord: bits[0], act: bits[1], says: bits[2]) : nil
    }
  }
  /// The key for what was pressed: where it is first, then what it types, then what an American keyboard types there.
  /// The same order as `key_for` in the list.
  static func find(_ keys: [BookKey], chord: String, spot: String) -> BookKey? {
    let usual = spot.isEmpty ? "" : spot.hasPrefix("Shift+") ? String(spot.suffix(1)) : spot.suffix(1).lowercased()
    for one in [spot, chord, usual] where !one.isEmpty {
      if let key = keys.first(where: { $0.chord == one }) { return key }
    }
    return nil
  }
  /// The key by itself, and what's held down with it. A plus can be the key.
  var parts: (key: String, held: Set<String>) {
    var held: Set<String> = [], rest = chord
    for one in ["Control", "Alt", "Meta", "Shift"] where rest.hasPrefix(one + "+") {
      held.insert(one)
      rest.removeFirst(one.count + 1)
    }
    return (rest, held)
  }
  /// These carry on for as long as they're held.
  static let holds: Set<String> = ["read-on", "read-back", "turn-left", "turn-right"]
}
