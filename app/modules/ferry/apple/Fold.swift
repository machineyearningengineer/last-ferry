import ExactAppModules
import QuartzCore
#if os(macOS)
import AppKit
#else
import UIKit
#endif

/// Where the big heading of a page ends. It draws nothing.
final class FoldMark: LocalFerry_FoldMark {
  private let mark = Turn()
  override var view: ExactNativeView { mark }
  override func update(_ props: Props) {}
}

/// Brings the small heading down as the big one goes up, a point for a point. It moves in the same frame as the page, because
/// it's told by the page itself and not by the screen that drew it. Whatever it's inside is what it moves.
final class FoldBar: LocalFerry_FoldBar {
  private let crease = Crease()
  override var view: ExactNativeView { crease }
  override func update(_ props: Props) {
    crease.turned = { [weak self] on in try? self?.emitFolded(on) }
    (crease.list, crease.calm) = (props.list, props.calm)
    crease.follow()
  }
}

enum Fold {
  /// How much of the small heading shows. `gone` is how far the big one has gone past the top, or nothing if it isn't drawn.
  static func part(gone: CGFloat?, scrolled: CGFloat, height: CGFloat, calm: Bool) -> CGFloat {
    guard scrolled > 1, height > 0 else { return 0 }
    guard let gone else { return 1 }
    if calm { return gone > 0 ? 1 : 0 }
    return min(1, max(0, gone / height))
  }
}

final class Turn: ExactNativeView {
  private static let all = NSHashTable<Turn>.weakObjects()
  static func inside(_ page: ExactNativeView) -> Turn? { all.allObjects.first { $0.window != nil && $0.isDescendant(of: page) } }
  #if os(macOS)
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); setAccessibilityElement(false); if window != nil { Self.all.add(self) } }
  #else
  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
  override func didMoveToWindow() { super.didMoveToWindow(); if window != nil { Self.all.add(self) } }
  #endif
}

final class Crease: ExactNativeView {
  var list = "", calm = false
  var turned: (Bool) -> Void = { _ in }
  private var folded = false
  private weak var moved: ExactNativeView?

  #if os(macOS)
  typealias Page = NSScrollView
  private var slide: ExactNativeView? { superview?.superview }
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    setAccessibilityElement(false)
    NotificationCenter.default.removeObserver(self)
    guard window != nil else { leave(); return }
    // Every page says when it moves. The list may not be there yet, and may be another one later.
    NotificationCenter.default.addObserver(self, selector: #selector(slid), name: NSView.boundsDidChangeNotification, object: nil)
    follow()
  }
  override func layout() { super.layout(); follow() }
  @objc private func slid(_ note: Notification) {
    guard let clip = note.object as? NSClipView, clip.window === window, let page = clip.superview as? NSScrollView, page.accessibilityIdentifier() == list else { return }
    follow(page)
  }
  private func scrolled(_ page: Page) -> CGFloat { page.contentView.bounds.minY + page.contentInsets.top }
  #else
  typealias Page = UIScrollView
  private var slide: ExactNativeView? { superview?.superview }
  private var watch: NSKeyValueObservation?
  private weak var watched: Page?
  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    if window == nil { watch = nil; watched = nil; leave() } else { follow() }
  }
  override func layoutSubviews() { super.layoutSubviews(); follow() }
  private func scrolled(_ page: Page) -> CGFloat { page.contentOffset.y + page.adjustedContentInset.top }
  #endif

  /// This goes first when you leave a page, while the page is still sliding away, so what it moved stays where it is until that
  /// has gone too. Then it's put back, because it may be used again for something else.
  private func leave() {
    guard let moved else { return }
    let first = moved.subviews.first
    Task { @MainActor [weak self, weak moved, weak first] in
      for _ in 0..<120 {
        guard let moved, moved.window != nil, moved.subviews.first === first, self?.window == nil else { break }
        try? await Task.sleep(for: .milliseconds(16))
      }
      guard let moved, self?.moved !== moved || self?.window == nil else { return }
      #if os(macOS)
      let layer = moved.layer
      #else
      let layer: CALayer? = moved.layer
      #endif
      layer?.sublayerTransform = CATransform3DIdentity
    }
  }
  func follow() {
    var above = superview
    while let here = above {
      if let page = find(in: here) {
        #if !os(macOS)
        if watched !== page {
          watched = page
          watch = page.observe(\.contentOffset) { [weak self] page, _ in MainActor.assumeIsolated { self?.follow(page) } }
        }
        #endif
        return follow(page)
      }
      above = here.superview
    }
    show(0)
  }
  private func find(in view: ExactNativeView) -> Page? {
    for child in view.subviews {
      #if os(macOS)
      let called = child.accessibilityIdentifier()
      #else
      let called = child.accessibilityIdentifier
      #endif
      if let page = child as? Page, called == list { return page }
      if let page = find(in: child) { return page }
    }
    return nil
  }
  private func follow(_ page: Page) {
    guard let slide else { return }
    var gone: CGFloat?
    if let mark = Turn.inside(page) { gone = -mark.convert(CGPoint(x: 0, y: mark.bounds.maxY), to: slide).y }
    show(Fold.part(gone: gone, scrolled: scrolled(page), height: slide.bounds.height, calm: calm))
  }
  private func show(_ part: CGFloat) {
    guard let slide else { return }
    #if os(macOS)
    guard let layer = slide.layer else { return }
    #else
    let layer = slide.layer
    #endif
    moved = slide
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    layer.sublayerTransform = CATransform3DMakeTranslation(0, (part - 1) * slide.bounds.height, 0)
    CATransaction.commit()
    if (part == 1) != folded {
      folded = part == 1
      turned(folded)
    }
  }
}
