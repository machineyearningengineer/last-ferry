import ExactAppModules
import QuartzCore

#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// A Mac cuts a round-cornered box to its new size at once, while the box itself takes its time. Getting bigger, nobody can
/// tell. Getting smaller, the far edge is gone before the near one has moved. This keeps the cut out of the way until the box
/// is there, and the box's own corners do the cutting.
private final class Hold: ExactNativeView {
  var moves = false
  #if os(macOS)
    private var was = CGSize.zero
    override func setFrameSize(_ size: NSSize) {
      super.setFrameSize(size)
      defer { was = size }
      guard moves, size.width < was.width || size.height < was.height, !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else { return }
      var box = superview
      while let b = box, b.layer?.mask == nil { box = b.superview }
      guard let cut = box?.layer?.mask as? CAShapeLayer else { return }
      let all = CGPath(rect: CGRect(x: 0, y: 0, width: max(was.width, size.width), height: max(was.height, size.height)), transform: nil)
      let hold = CABasicAnimation(keyPath: "path")
      (hold.fromValue, hold.toValue, hold.duration) = (all, all, Move.cross.time)
      cut.add(hold, forKey: "ferry.hold")
    }
  #endif
}

final class ClipHold: LocalFerry_ClipHold {
  private let hold = Hold()
  override var view: ExactNativeView { hold }
  override func update(_ props: Props) { hold.moves = props.moves }
}
