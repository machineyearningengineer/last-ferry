import ExactAppModules
import QuartzCore
#if os(macOS)
import AppKit
#else
import UIKit
#endif

/// Says what the thing it's in is, to the heading that folds. It draws nothing.
final class FoldMark: LocalFerry_FoldMark {
  private let mark = Turn()
  override var view: ExactNativeView { mark }
  override func update(_ props: Props) { mark.what = props.what }
}

/// Turns the big heading of a page into the small one in the bar as you scroll, and back. It moves in the same frame as the page,
/// because it's told by the page itself and not by the screen that drew it. What it's inside is the bar.
final class FoldBar: LocalFerry_FoldBar {
  private let crease = Crease()
  override var view: ExactNativeView { crease }
  override func update(_ props: Props) {
    crease.turned = { [weak self] on in try? self?.emitFolded(on) }
    (crease.list, crease.title, crease.calm) = (props.list, props.title, props.calm)
    (crease.paper, crease.rule, crease.round) = (props.paper, props.rule, CGFloat(Double(props.round.dropLast(2)) ?? 0))
    crease.follow()
  }
}

/// Where everything is, from how far the page has gone and nothing else. So it's the same going back.
struct Fold: Equatable {
  /// How tall the bar is, and how far the page goes while the button and the route come in.
  static let bar: CGFloat = 64, last: CGFloat = 24
  /// From the big heading to the small one, then the button and the route.
  var part: CGFloat = 0, late: CGFloat = 0

  /// `cover` and `button` are where the big ones end before you scroll, and `small` is where the small cover ends. The foot of the
  /// cover goes up with the page until it's there. The button in the bar waits until the big one has gone under it.
  init(scrolled: CGFloat, cover: CGFloat, button: CGFloat?, small: CGFloat, calm: Bool) {
    guard scrolled > 0 else { return }
    let run = max(1, cover - small), gone = max(run, (button ?? 0) - Self.bar)
    if calm {
      (part, late) = scrolled > gone ? (1, 1) : (0, 0)
    } else {
      (part, late) = (min(1, scrolled / run), min(1, max(0, (scrolled - gone) / Self.last)))
    }
  }
  func mix(_ a: CGFloat, _ b: CGFloat) -> CGFloat { a + (b - a) * part }
  func mix(_ a: CGRect, _ b: CGRect) -> CGRect {
    CGRect(x: mix(a.minX, b.minX), y: mix(a.minY, b.minY), width: mix(a.width, b.width), height: mix(a.height, b.height))
  }
  /// How far it is between two places on the way.
  func from(_ a: CGFloat, to b: CGFloat) -> Float { Float(min(1, max(0, (part - a) / (b - a)))) }
}

/// Where a cover is while something else is drawing it, and how round it is there.
struct Stand {
  weak var on: ExactNativeView?
  var at: CGRect, round: CGFloat
}

final class Turn: ExactNativeView {
  private static let all = NSHashTable<Turn>.weakObjects()
  static func inside(_ page: ExactNativeView) -> [String: Turn] {
    var found: [String: Turn] = [:]
    for one in all.allObjects where one.what != "" && one.window != nil && one.isDescendant(of: page) { found[one.what] = one }
    return found
  }
  var what = "" { didSet { if what != oldValue { show(1) } } }
  /// What it marks. Exact puts this view in a box of its own.
  var box: ExactNativeView? { superview?.superview }
  private weak var changed: ExactNativeView?

  /// How much of what it marks can be seen. It keeps its place on the page, and can still be found there.
  func show(_ part: CGFloat) {
    guard let box, part < 1 || changed != nil else { return }
    changed = part < 1 ? box : nil
    Self.show(part, box)
  }
  private static func show(_ part: CGFloat, _ box: ExactNativeView) {
    box.away = part <= 0
    let much = part <= 0 ? 1 : part
    #if os(macOS)
    if box.alphaValue != much { box.alphaValue = much }
    #else
    if box.alpha != much { box.alpha = much }
    #endif
  }
  #if os(macOS)
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); setAccessibilityElement(false); moved() }
  #else
  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
  override func didMoveToWindow() { super.didMoveToWindow(); moved() }
  #endif
  private func moved() {
    guard window == nil else { Self.all.add(self); return }
    guard let changed else { return }
    self.changed = nil
    changed.whenGone { Self.show(1, $0) }
  }
}

#if os(macOS)
typealias Scroller = NSScrollView
#else
typealias Scroller = UIScrollView
#endif

extension ExactNativeView {
  /// The list with this name that's nearest to this view.
  func list(_ name: String) -> Scroller? {
    var above = superview
    while let here = above {
      if let found = here.find(name, where: { $0 is Scroller }) as? Scroller { return found }
      above = here.superview
    }
    return nil
  }
  /// Something inside this view, by the name tests know it by.
  func find(_ name: String, where fits: (ExactNativeView) -> Bool = { _ in true }) -> ExactNativeView? {
    for child in subviews {
      #if os(macOS)
      let called = child.accessibilityIdentifier()
      #else
      let called = child.accessibilityIdentifier
      #endif
      if called == name, fits(child) { return child }
      if let found = child.find(name, where: fits) { return found }
    }
    return nil
  }
}

private extension ExactNativeView {
  /// Out of sight, with everything in it. Exact never sets this itself, and it takes no layout.
  var away: Bool {
    get { paint?.sublayerTransform.m41 ?? 0 != 0 }
    set { if newValue != away { paint?.sublayerTransform = newValue ? CATransform3DMakeTranslation(-20_000, 0, 0) : CATransform3DIdentity } }
  }
  var paint: CALayer? { layer }
  /// The marks go first when you leave a page, while the page is still sliding away, so what they changed stays as it is until that
  /// has gone too. Then it's put back, because Exact may use it again for something else.
  func whenGone(_ back: @escaping @MainActor (ExactNativeView) -> Void) {
    let first = subviews.first
    Task { @MainActor [weak self, weak first] in
      for _ in 0..<120 {
        guard let self, self.window != nil, self.subviews.first === first else { break }
        try? await Task.sleep(for: .milliseconds(16))
      }
      if let self { back(self) }
    }
  }
}

/// The name as it's drawn, and the part of it with ink on.
private struct Words {
  let image: CGImage, ink: CGRect
  /// Nothing, if it hasn't been drawn yet.
  @MainActor init?(_ view: ExactNativeView) {
    guard let image = Self.picture(view) else { return nil }
    let (wide, tall) = (image.width, image.height)
    var dots = [UInt8](repeating: 0, count: wide * tall)
    let drawn = dots.withUnsafeMutableBytes { all in
      guard let sheet = CGContext(data: all.baseAddress, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue) else { return false }
      sheet.draw(image, in: CGRect(x: 0, y: 0, width: wide, height: tall))
      return true
    }
    var (left, right, top, foot) = (wide, -1, tall, -1)
    guard drawn else { return nil }
    for y in 0..<tall { for x in 0..<wide where dots[y * wide + x] > 40 { (left, right, top, foot) = (min(left, x), max(right, x), min(top, y), max(foot, y)) } }
    guard right >= left else { return nil }
    let (across, down) = (view.bounds.width / CGFloat(wide), view.bounds.height / CGFloat(tall))
    self.image = image
    ink = CGRect(x: CGFloat(left) * across, y: CGFloat(top) * down, width: CGFloat(right - left + 1) * across, height: CGFloat(foot - top + 1) * down)
  }
  @MainActor static func picture(_ view: ExactNativeView) -> CGImage? {
    guard view.bounds.width >= 1, view.bounds.height >= 1 else { return nil }
    #if os(macOS)
    guard let sheet = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return nil }
    view.cacheDisplay(in: view.bounds, to: sheet)
    return sheet.cgImage
    #else
    return UIGraphicsImageRenderer(bounds: view.bounds).image { view.layer.render(in: $0.cgContext) }.cgImage
    #endif
  }
}

final class Crease: ExactNativeView {
  var list = "", title = "", paper = "", rule = "", round: CGFloat = 0, calm = false
  var turned: (Bool) -> Void = { _ in }
  private var folded = false
  private weak var moved: ExactNativeView?
  /// On its way from the big heading to the small one there's only this: the cover, and the name.
  private let sheet = CALayer(), cover = CALayer(), print = CALayer(), before = CALayer(), name = CALayer(), small = CALayer()
  private var big: Words?, little: Words?, taken = "", asking = false, tries = 0

  private func make() {
    guard sheet.superlayer == nil, let paint else { return }
    for one in [print, before, name, small] { (one.minificationFilter, one.contentsGravity) = (.trilinear, .resize) }
    (print.contentsGravity, cover.masksToBounds) = (.resizeAspectFill, true)
    for one in [print, before] { cover.addSublayer(one) }
    for one in [sheet, name, small, cover] { paint.addSublayer(one) }
  }

  #if os(macOS)
  typealias Page = Scroller
  private var dark: Bool { effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua }
  override var isFlipped: Bool { true }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    wantsLayer = true
    setAccessibilityElement(false)
    NotificationCenter.default.removeObserver(self)
    guard window != nil else { leave(); return }
    // Every page says when it moves. The list may not be there yet, and may be another one later.
    NotificationCenter.default.addObserver(self, selector: #selector(slid), name: NSView.boundsDidChangeNotification, object: nil)
    follow()
  }
  override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); again() }
  override func layout() { super.layout(); follow() }
  @objc private func slid(_ note: Notification) {
    guard let clip = note.object as? NSClipView, clip.window === window, let page = clip.superview as? NSScrollView, page.accessibilityIdentifier() == list else { return }
    follow(page)
  }
  private func scrolled(_ page: Page) -> CGFloat { page.contentView.bounds.minY + page.contentInsets.top }
  #else
  typealias Page = Scroller
  private var watch: NSKeyValueObservation?
  private weak var watched: Page?
  private var dark: Bool { traitCollection.userInterfaceStyle == .dark }
  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    if window == nil { watch = nil; watched = nil; leave() } else { follow() }
  }
  override func traitCollectionDidChange(_ old: UITraitCollection?) { super.traitCollectionDidChange(old); again() }
  override func layoutSubviews() { super.layoutSubviews(); follow() }
  private func scrolled(_ page: Page) -> CGFloat { page.contentOffset.y + page.adjustedContentInset.top }
  #endif
  private var slide: ExactNativeView? { superview?.superview }
  /// Everything else has to have changed colour first.
  private func again() { DispatchQueue.main.async { [weak self] in self?.follow() } }

  private func leave() {
    moved?.whenGone { [weak self] in if self?.moved !== $0 || self?.window == nil { $0.away = false } }
  }
  func follow() {
    guard let page = list(list) else { return still { rest([:]) } }
    #if !os(macOS)
    if watched !== page {
      watched = page
      watch = page.observe(\.contentOffset) { [weak self] page, _ in MainActor.assumeIsolated { self?.follow(page) } }
    }
    #endif
    follow(page)
  }
  private func still(_ change: () -> Void) {
    make()
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    change()
    CATransaction.commit()
  }

  /// Taking a picture can lay the page out, and that can move it. So it can be told of a move while it's still on the last one. It
  /// finishes that first, or the end of the old one would be drawn over the start of the new one.
  private var following = false, movedOn = false
  private func follow(_ page: Page) {
    movedOn = following
    guard !following else { return }
    following = true
    defer { following = false }
    for _ in 0..<4 {
      movedOn = false
      fold(page)
      if !movedOn { return }
    }
  }
  private func fold(_ page: Page) {
    guard window != nil, let slide, slide.bounds.width > 1 else { return }
    let here = Turn.inside(page), bar = Turn.inside(slide), gone = scrolled(page)
    still {
      // The big heading isn't drawn once it's far enough away.
      guard let top = here["cover"]?.box else { return gone > 1 ? settle(here, bar, late: 1) : rest(here) }
      guard gone > 0, let to = bar["cover"]?.box else { return rest(here) }
      // Nothing can be measured while it's away.
      (moved, slide.away) = (slide, false)
      /// Where it was before the page went anywhere.
      @MainActor func start(_ view: ExactNativeView) -> CGRect { view.convert(view.bounds, to: slide).offsetBy(dx: 0, dy: gone) }
      let from = start(top), into = to.convert(to.bounds, to: slide)
      // Somebody who's typing a new name keeps what they're typing in.
      let way = Fold(scrolled: gone, cover: from.maxY, button: here["button"]?.box.map { start($0).maxY }, small: into.maxY, calm: calm || here["title"] == nil)
      if way.part == 1 { return settle(here, bar, late: way.late) }
      guard way.part > 0, let heading = here["title"]?.box, let place = bar["title"]?.box else { return rest(here) }
      take(top, heading, place, here, bar)
      guard let big, let little else { return rest(here) }
      for one in here.values where one.what != "button" { one.show(0) }
      for one in bar.values { one.show(0) }

      cover.frame = way.mix(from, into)
      cover.cornerRadius = way.mix(round, min(round, 4))
      for one in [print, before] { one.frame = cover.bounds }
      // The pen on its corner is for the big one. With no cover there's only what stands in for it.
      before.opacity = print.contents == nil ? 1 : 1 - min(1, Float(gone / 40))

      let was = start(heading), ends = place.convert(place.bounds, to: slide)
      let a = big.ink.offsetBy(dx: was.minX, dy: was.minY), b = little.ink.offsetBy(dx: ends.minX, dy: ends.minY)
      // The same words on one line both times. If they aren't, one fades into the other.
      let across = b.width / a.width, down = b.height / a.height, same = abs(across / down - 1) < 0.12
      let scale = way.mix(1, same ? across : min(0.5, (Fold.bar - 4 - b.minY) / a.height)), at = CGPoint(x: way.mix(a.minX, b.minX), y: same ? way.mix(a.midY, b.midY) - a.height * scale / 2 : way.mix(a.minY, b.minY))
      name.frame = CGRect(x: at.x - big.ink.minX * scale, y: at.y - big.ink.minY * scale, width: was.width * scale, height: was.height * scale)
      if same {
        let over = scale / across
        small.frame = CGRect(x: at.x - little.ink.minX * over, y: at.y + a.height * scale / 2 - little.ink.midY * over, width: ends.width * over, height: ends.height * over)
        (small.opacity, name.opacity) = (way.from(0.8, to: 0.92), 1 - way.from(0.88, to: 1))
      } else {
        small.frame = CGRect(x: at.x - little.ink.minX, y: at.y - little.ink.minY, width: ends.width, height: ends.height)
        (small.opacity, name.opacity) = (way.from(0.42, to: 0.75), 1 - way.from(0.2, to: 0.5))
      }
      // What's under the name goes behind it.
      lay(way.mix(was.maxY, Fold.bar))
      for one in [cover, name, small] { one.isHidden = false }
      offer(here, bar, Stand(on: self, at: cover.frame, round: cover.cornerRadius))
      tell(false)
    }
  }
  /// Pictures of both names and the big cover, as they are on the screen. They last until you're back at the top.
  private func take(_ top: ExactNativeView, _ heading: ExactNativeView, _ place: ExactNativeView, _ here: [String: Turn], _ bar: [String: Turn]) {
    let now = "\(title)|\(paper)|\(dark)|\(top.bounds.size)|\(heading.bounds.size)|\(place.bounds.size)"
    guard taken != now || big == nil || little == nil else { return wait(top) }
    for one in [here["cover"], here["title"], bar["title"]] { one?.show(1) }
    (big, little, taken) = (Words(heading), Words(place), now)
    (name.contents, small.contents) = (big?.image, little?.image)
    before.contents = Words.picture(top)
    print.contents = Self.picture(in: top) ?? print.contents
    cover.backgroundColor = Paint.read(rule, dark: dark)
    tries = 0
    wait(top)
  }
  /// The cover may still be on its way.
  private func wait(_ top: ExactNativeView) {
    guard print.contents == nil else { return }
    print.contents = Self.picture(in: top)
    guard print.contents == nil, !asking, tries < 50 else { return }
    (asking, tries) = (true, tries + 1)
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { [weak self] in
      self?.asking = false
      self?.follow()
    }
  }
  /// The cover itself, as big as it came.
  private static func picture(in view: ExactNativeView) -> CGImage? {
    var left = view.paint.map { [$0] } ?? [], found: CGImage?, most: CGFloat = 0
    while let one = left.popLast() {
      left += one.sublayers ?? []
      let size = one.bounds.width * one.bounds.height
      if size > most, let it = one.contents, CFGetTypeID(it as CFTypeRef) == CGImage.typeID { (found, most) = ((it as! CGImage), size) }
    }
    return most > view.bounds.width * view.bounds.height / 2 ? found : nil
  }
  private func lay(_ foot: CGFloat) {
    sheet.backgroundColor = Paint.read(paper, dark: dark)
    sheet.frame = CGRect(x: 0, y: 0, width: slide?.bounds.width ?? 0, height: foot)
  }
  /// The page as it is before you scroll.
  private func rest(_ here: [String: Turn]) {
    for one in here.values { one.show(1) }
    if let slide { (moved, slide.away) = (slide, true) }
    (big, little, print.contents, before.contents, name.contents, small.contents) = (nil, nil, nil, nil, nil, nil)
    if let slide { offer(here, Turn.inside(slide), nil, big: true) }
    tell(false)
  }
  /// The bar has its own cover and name from here. The big ones have gone under it.
  private func settle(_ here: [String: Turn], _ bar: [String: Turn], late: CGFloat) {
    if let slide { (moved, slide.away) = (slide, false) }
    for one in [cover, name, small] { one.isHidden = true }
    lay(Fold.bar)
    for one in bar.values { one.show(one.what == "button" || one.what == "route" ? late : 1) }
    offer(here, bar, nil)
    tell(late == 1)
  }
  /// A book is taken from the cover you can see, and put back there. On the way from one to the other that's the one drawn here.
  private func offer(_ here: [String: Turn], _ bar: [String: Turn], _ stand: Stand?, big: Bool = false) {
    if let top = here["cover"]?.box.flatMap(Slips.inside) { (top.unseen, top.stand) = (!big, nil) }
    if let low = bar["cover"]?.box.flatMap(Slips.inside) { (low.unseen, low.stand) = (big, stand) }
  }
  private func tell(_ on: Bool) {
    guard on != folded else { return }
    folded = on
    turned(on)
  }
}
