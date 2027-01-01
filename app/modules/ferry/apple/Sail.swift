import CoreGraphics

/// How far the ferry has sailed between two stops, from where they are on the screen and nothing else. So it's the same going
/// back, and it stands wherever you stop.
nonisolated enum Sail {
  /// How big the ferry is, and how much room there is under the next stop when no chapter is laid there.
  static let size: CGFloat = 36, room: CGFloat = 200

  /// `start` is where it casts off, from the top of the screen. `way` is how far it goes, and `tall` is how tall the screen is.
  /// With the next chapter `joined`, it ties up as the stop nears the middle. Without one you can't scroll that far, so it's
  /// there sooner.
  static func part(start: CGFloat, way: CGFloat, tall: CGFloat, joined: Bool) -> CGFloat {
    let from = tall * 0.84, to = (joined ? tall * 0.56 : max(0, tall - room)) - way - size
    guard way > 0, from > to else { return 0 }
    return CGFloat(Move.swell.at(Float((from - start) / (from - to))))
  }
}

/// A page going into the colour beside it, in squares: fewer, then more. Each square has its own place in the order, so it's the
/// same drawing every time.
nonisolated enum Grain {
  static let square: CGFloat = 2, deep = 12
  private static let order = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
  /// Whether there's a square here. `down` goes from the page, at 0, to its edge.
  static func on(_ across: Int, _ down: Int) -> Bool {
    Double(order[down % 4][across % 4]) + 0.5 < Double(down + 1) / Double(deep + 1) * 16
  }
}
