import CoreGraphics
import Foundation

/// How close you are to a page. 1 is the page as it fits, whichever fit you chose.
enum Near {
  /// A page is never smaller than the screen it's on. A strip can be, and then you see more of it at once.
  static let book: ClosedRange<CGFloat> = 1...4, strip: ClosedRange<CGFloat> = 0.5...4
  /// Where a key stops on the way.
  static let stops: [CGFloat] = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4]
  /// A double click, where there's no better answer.
  static let twice: CGFloat = 2

  /// Anything else counts as the fit.
  static func off(_ near: CGFloat) -> Bool { abs(near - 1) > 0.01 }
  static func held(_ near: CGFloat, _ all: ClosedRange<CGFloat>) -> CGFloat { min(all.upperBound, max(all.lowerBound, near)) }
  /// The next stop that way, from wherever your fingers left it.
  static func stop(_ near: CGFloat, closer: Bool, _ all: ClosedRange<CGFloat>) -> CGFloat {
    let next = closer ? stops.first { $0 > near * 1.01 } : stops.last { $0 < near * 0.99 }
    return held(next ?? near, all)
  }
  /// Let go of nearly at the fit, it's the fit. It's never pulled there while you're still moving.
  static func rest(_ near: CGFloat) -> CGFloat { abs(near - 1) < 0.06 ? 1 : near }
  /// Command and a wheel. A wheel with notches goes a tenth closer for each, and a trackpad follows your fingers.
  static func rolled(_ near: CGFloat, by far: CGFloat, fine: Bool, _ all: ClosedRange<CGFloat>) -> CGFloat {
    held(near * (fine ? exp(far * 0.005) : pow(1.1, min(3, max(-3, far)))), all)
  }
  /// How close this has to be to fill the screen with a little room round it, and what you see then. That's never past the
  /// edges of the screen it's on.
  static func look(at place: CGRect, in room: CGSize, most: CGFloat = 4) -> (near: CGFloat, seen: CGRect) {
    let near = held(min(most, min(room.width / max(1, place.width), room.height / max(1, place.height)) * 0.94), book)
    let size = CGSize(width: room.width / near, height: room.height / near)
    let start = CGPoint(x: min(max(0, place.midX - size.width / 2), room.width - size.width), y: min(max(0, place.midY - size.height / 2), room.height - size.height))
    return (near, CGRect(origin: start, size: size))
  }
}
