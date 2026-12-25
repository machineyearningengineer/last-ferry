import AppKit
import ExactAppModules

/// Turns pages on a Mac: a click at the side, the arrow keys, space, or two fingers on the trackpad.
/// Paper that curls is made by a phone, so here it slides.
final class Book: LocalFerry_BookPages {
  private let stage = Stage()
  override var view: ExactNativeView { stage }

  override init(events: ExactNativeEvents) {
    super.init(events: events)
    stage.turned = { [weak self] at, last in try? self?.emitTurned(Spot(at: Double(at), last: Double(last))) }
    stage.beyond = { [weak self] way in try? self?.emitBeyond(Double(way)) }
    stage.middle = { [weak self] in try? self?.emitMiddle("") }
  }
  override func update(_ props: Props) {
    stage.show(
      Stage.Look(rows: props.rows, base: props.base, rtl: props.rtl, wide: props.wide, turn: props.turn, end: props.end, paper: props.paper, before: props.before, after: props.after),
      taps: props.taps, go: (Int(props.page), props.jump))
  }
  override func destroy() { stage.close() }
}

/// A view that counts down from the top, like everything else here.
class Sheet: NSView {
  override var isFlipped: Bool { true }
}
/// Two fingers turn the page, until you've zoomed in. Then they move around it.
private final class Zoom: NSScrollView {
  var swiped: (NSEvent) -> Void = { _ in }
  var near: Bool { magnification > 1.01 }
  override func scrollWheel(with event: NSEvent) { if near { super.scrollWheel(with: event) } else { swiped(event) } }
}

final class Stage: ExactNativeView {
  /// Everything that changes how the book is made. The rest can change while it's open.
  struct Look: Equatable {
    var rows = "", base = "", rtl = false, wide = false, turn = "", end = "", paper = "", before = false, after = false
  }
  var turned: (Int, Int) -> Void = { _, _ in }
  var beyond: (Int) -> Void = { _ in }
  var middle: () -> Void = {}

  private var look = Look()
  private var taps = true
  private var jump = -1.0
  /// The first page you can see.
  private var at = 1
  private var here = 0
  private var leaves: [Leaf] = []
  private let pages = Pages()
  private let zoom = Zoom()
  private let table = Sheet()
  private var shown: LeafView?
  /// The leaf that's coming in beside it, and which way it was asked for.
  private var coming: LeafView?
  private var busy = false
  private var waiting = 0
  /// How far two fingers have pulled the page, and how fast. Nothing, if they aren't.
  private var pull: CGFloat?
  private var speed: CGFloat = 0
  private var pressed: NSPoint?
  private var once: Task<Void, Never>?

  override init(frame: CGRect) {
    super.init(frame: frame)
    wantsLayer = true
    layer?.masksToBounds = true
    zoom.allowsMagnification = true
    (zoom.minMagnification, zoom.maxMagnification) = (1, 4)
    (zoom.drawsBackground, zoom.automaticallyAdjustsContentInsets) = (false, false)
    zoom.documentView = table
    zoom.swiped = { [weak self] in self?.swiped($0) }
    addSubview(zoom)
  }
  required init?(coder: NSCoder) { nil }

  func show(_ new: Look, taps: Bool, go: (page: Int, jump: Double)) {
    self.taps = taps
    // Another chapter always starts where it's told to. New settings keep your page.
    let moved = go.jump != jump || new.rows != look.rows
    if moved { (at, jump) = (go.page, go.jump) }
    if new != look {
      look = new
      build()
    } else if moved {
      turn(to: leaf(with: at), animated: false)
    }
  }
  func close() {
    once?.cancel()
    table.subviews.forEach { $0.removeFromSuperview() }
    (shown, coming) = (nil, nil)
  }
  private func build() {
    close()
    layer?.backgroundColor = paper
    let rows = (try? JSONDecoder().decode([[Page]].self, from: Data(look.rows.utf8))) ?? []
    guard !rows.isEmpty else { return }
    pages.base = look.base
    leaves = Leaf.all(rows, wide: look.wide, sides: false, rtl: look.rtl, before: look.before, after: look.after)
    (busy, waiting, pull) = (false, 0, nil)
    zoom.magnification = 1
    turn(to: leaf(with: at), animated: false)
    Taken.open(on: self)
  }
  /// What's on the screen, if it's pages and you haven't zoomed in on them.
  var spread: Spread? {
    guard leaves.indices.contains(here), !zoom.near, case .pages(let slots) = leaves[here].kind else { return nil }
    return Spread(slots: slots, leaves: leaves, rtl: look.rtl, light: look.paper == "white", base: look.base)
  }
  var there: Bool { window != nil && !isHiddenOrHasHiddenAncestor }
  private var paper: CGColor { CGColor(gray: look.paper == "white" ? 1 : 0, alpha: 1) }

  override func layout() {
    super.layout()
    guard zoom.frame.size != bounds.size else { return }
    zoom.magnification = 1
    zoom.frame = bounds
    table.frame = bounds
    shown?.frame = table.bounds
    // A page that was half way in when the window changed starts from its own place again.
    coming?.frame.size = table.bounds.size
  }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    window?.makeFirstResponder(self)
  }

  private func leaf(with page: Int) -> Int { leaves.firstIndex { $0.pages.contains(page) } ?? leaves.firstIndex { !$0.pages.isEmpty } ?? 0 }
  private func make(_ index: Int) -> LeafView? {
    guard leaves.indices.contains(index) else { return nil }
    let leaf = LeafView(leaf: leaves[index], index: index, pages: pages, words: look.end, dark: look.paper != "white")
    leaf.frame = table.bounds
    table.addSubview(leaf)
    return leaf
  }
  /// Which side the leaf at `index` comes in from: 1 is the right.
  private func side(_ index: Int) -> CGFloat { (index > here) == look.rtl ? -1 : 1 }

  private func turn(to index: Int, animated: Bool) {
    guard !leaves.isEmpty else { return }
    let index = min(max(0, index), leaves.count - 1)
    guard animated, index != here, shown != nil, let next = make(index) else {
      // At the very first or last leaf there's nowhere to go.
      if animated { return }
      close()
      shown = make(index)
      here = index
      return settled()
    }
    let still = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    coming = next
    if look.turn == "none" { return land(index) }
    if look.turn == "fade" || still {
      next.alphaValue = 0
      move(0.15, { next.animator().alphaValue = 1 }) { self.land(index) }
    } else {
      next.frame.origin.x = side(index) * (table.bounds.width + Self.gap)
      slide(index, 0.3)
    }
  }
  private static let gap: CGFloat = 16
  private func slide(_ index: Int, _ long: TimeInterval) {
    let way = side(index)
    move(long, {
      self.coming?.animator().setFrameOrigin(.zero)
      self.shown?.animator().setFrameOrigin(NSPoint(x: -way * (self.table.bounds.width + Self.gap), y: 0))
    }) { self.land(index) }
  }
  private func move(_ long: TimeInterval, _ what: @escaping () -> Void, then: @escaping @MainActor @Sendable () -> Void) {
    busy = true
    let mine = look
    NSAnimationContext.runAnimationGroup { how in
      (how.duration, how.timingFunction) = (long, CAMediaTimingFunction(controlPoints: 0.22, 0.8, 0.3, 1))
      what()
    } completionHandler: {
      // A new chapter may have been opened while the last page was still turning.
      MainActor.assumeIsolated { if self.look == mine, self.busy { then() } }
    }
  }
  private func land(_ index: Int) {
    guard let next = coming else { return }
    shown?.removeFromSuperview()
    (shown, coming, here, busy) = (next, nil, index, false)
    (next.frame, next.alphaValue) = (table.bounds, 1)
    settled()
    let more = waiting
    waiting = 0
    if more != 0 { turn(to: here + more, animated: false) }
  }
  /// Somebody pressing quickly is never held up. What they pressed while a page was turning happens at once afterwards.
  private func step(_ by: Int) {
    zoom.magnification = 1
    if busy { waiting += by } else if pull == nil { turn(to: here + by, animated: true) }
  }
  private func settled() {
    if case .beyond(let way) = leaves[here].kind { return beyond(way) }
    let numbers = leaves[here].pages
    if let first = numbers.min(), let last = numbers.max() {
      at = first
      turned(first, last)
    }
    pages.soon(leaves[max(0, here - 2)..<min(leaves.count, here + 6)].flatMap(\.prints))
  }

  /* Two fingers. The page follows them, and lets go when they do. */
  private func swiped(_ event: NSEvent) {
    // What's left of a push after the fingers have gone.
    guard event.momentumPhase.isEmpty else { return }
    if event.phase == .began || event.phase == .changed, pull == nil {
      guard !busy, abs(event.scrollingDeltaX) > abs(event.scrollingDeltaY) else { return }
      pull = 0
    }
    guard var far = pull else { return }
    if event.phase == .ended || event.phase == .cancelled { return letGo(event.phase == .ended) }
    far += event.scrollingDeltaX
    speed = speed * 0.6 + event.scrollingDeltaX * 0.4
    pull = far
    let way = far < 0 ? 1 : -1, index = here + (look.rtl ? -way : way)
    if far != 0, coming?.index != index {
      coming?.removeFromSuperview()
      coming = make(index)
    }
    // It gives a little where there's nothing more, so you can feel that's the end.
    let shift = coming == nil ? far * 0.25 : far
    shown?.setFrameOrigin(NSPoint(x: shift, y: 0))
    coming?.setFrameOrigin(NSPoint(x: shift + CGFloat(way) * (table.bounds.width + Self.gap), y: 0))
  }
  private func letGo(_ meant: Bool) {
    guard let far = pull else { return }
    let quick = abs(speed) > 6 && (speed < 0) == (far < 0)
    pull = nil
    speed = 0
    if meant, let index = coming?.index, quick || abs(far) > table.bounds.width * 0.3 { return slide(index, 0.22) }
    let back = (far < 0 ? 1 : -1) * (table.bounds.width + Self.gap)
    move(0.22, {
      self.shown?.animator().setFrameOrigin(.zero)
      self.coming?.animator().setFrameOrigin(NSPoint(x: back, y: 0))
    }) {
      self.coming?.removeFromSuperview()
      (self.coming, self.busy) = (nil, false)
      let more = self.waiting
      self.waiting = 0
      if more != 0 { self.turn(to: self.here + more, animated: false) }
    }
  }

  /* The sides turn the page, and the middle shows the controls. */
  private func zone(_ x: CGFloat) -> Int {
    guard taps, bounds.width > 0 else { return 0 }
    let edge = look.wide ? 0.25 : 0.3, part = x / bounds.width
    return part < edge ? -1 : part > 1 - edge ? 1 : 0
  }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { false }
  override func mouseDown(with event: NSEvent) {
    guard bounds.contains(convert(event.locationInWindow, from: nil)) else { return }
    window?.makeFirstResponder(self)
    pressed = event.locationInWindow
  }
  /// Zoomed in, the page goes where you drag it.
  override func mouseDragged(with event: NSEvent) {
    guard zoom.near else { return }
    let clip = zoom.contentView, at = clip.bounds.origin
    let to = clip.constrainBoundsRect(CGRect(origin: NSPoint(x: at.x - event.deltaX / zoom.magnification, y: at.y - event.deltaY / zoom.magnification), size: clip.bounds.size))
    clip.scroll(to: to.origin)
    zoom.reflectScrolledClipView(clip)
  }
  override func mouseUp(with event: NSEvent) {
    guard let from = pressed else { return }
    pressed = nil
    let to = event.locationInWindow
    guard hypot(to.x - from.x, to.y - from.y) < 5 else { return }
    let point = convert(to, from: nil), side = zoom.near ? 0 : zone(point.x)
    if side != 0 { return step(look.rtl ? -side : side) }
    once?.cancel()
    if event.clickCount == 2 { return magnify(table.convert(to, from: nil)) }
    // Only the middle waits to see if a second click is coming, so a page turns the moment you ask.
    once = Task { [weak self] in
      try? await Task.sleep(for: .seconds(NSEvent.doubleClickInterval))
      if !Task.isCancelled { self?.middle() }
    }
  }
  private func magnify(_ point: NSPoint) { zoom.animator().setMagnification(zoom.near ? 1 : 2, centeredAt: point) }

  override var acceptsFirstResponder: Bool { true }
  override func keyDown(with event: NSEvent) {
    guard event.modifierFlags.isDisjoint(with: [.command, .control, .option]) else { return super.keyDown(with: event) }
    switch event.specialKey {
    case .leftArrow: step(look.rtl ? 1 : -1)
    case .rightArrow: step(look.rtl ? -1 : 1)
    case .pageDown, .downArrow: step(1)
    case .pageUp, .upArrow: step(-1)
    case _ where event.charactersIgnoringModifiers == " ": step(event.modifierFlags.contains(.shift) ? -1 : 1)
    default: super.keyDown(with: event)
    }
  }
}

/// One leaf of the book, on a Mac.
final class LeafView: Sheet {
  let index: Int
  private var papers: [(slot: Leaf.Slot, view: NSView)] = []
  private var label: NSTextField?

  init(leaf: Leaf, index: Int, pages: Pages, words: String, dark: Bool) {
    self.index = index
    super.init(frame: .zero)
    wantsLayer = true
    layer?.backgroundColor = CGColor(gray: dark ? 0 : 1, alpha: 1)
    switch leaf.kind {
    case .beyond: break
    case .end:
      let label = NSTextField(wrappingLabelWithString: words)
      (label.alignment, label.font, label.textColor) = (.center, .preferredFont(forTextStyle: .title2), dark ? .white : .black)
      addSubview(label)
      self.label = label
    case .pages(let slots):
      for slot in slots {
        let sheet = Sheet()
        sheet.wantsLayer = true
        addSubview(sheet)
        papers.append((slot, sheet))
        guard let page = slot.page else { continue }
        sheet.layer?.backgroundColor = CGColor(gray: dark ? 0.12 : 0.92, alpha: 1)
        sheet.layer?.contentsGravity = .resize
        sheet.layer?.minificationFilter = .trilinear
        sheet.layer?.contentsRect = slot.part
        sheet.setAccessibilityElement(true)
        sheet.setAccessibilityRole(.image)
        sheet.setAccessibilityLabel(page.says)
        sheet.setAccessibilityIdentifier("page-\(page.at)")
        if !page.opens {
          _ = Self.words(Page.cant, on: sheet, dark: dark)
        } else if let image = pages.now(page.print) {
          sheet.layer?.contents = image
        } else {
          // The number holds its place until it's here.
          Task { [weak sheet, pages] in
            var number: NSTextField?
            let image = await pages.get(page.print, waits: { sheet != nil }, late: { if let sheet { number = Self.words("\(page.at)", on: sheet, dark: dark) } })
            guard let image else { return }
            sheet?.layer?.contents = image
            number?.removeFromSuperview()
          }
        }
      }
    }
  }
  required init?(coder: NSCoder) { nil }
  private static func words(_ words: String, on sheet: NSView, dark: Bool) -> NSTextField {
    let label = NSTextField(wrappingLabelWithString: words)
    (label.alignment, label.font, label.textColor) = (.center, .preferredFont(forTextStyle: .title2), NSColor(white: dark ? 0.6 : 0.4, alpha: 1))
    label.translatesAutoresizingMaskIntoConstraints = false
    sheet.addSubview(label)
    NSLayoutConstraint.activate([label.centerXAnchor.constraint(equalTo: sheet.centerXAnchor), label.centerYAnchor.constraint(equalTo: sheet.centerYAnchor), label.widthAnchor.constraint(lessThanOrEqualTo: sheet.widthAnchor, constant: -48)])
    return label
  }
  override func layout() {
    super.layout()
    if let label {
      let wide = min(480, bounds.width - 64), size = label.sizeThatFits(NSSize(width: wide, height: .greatestFiniteMagnitude))
      label.frame = NSRect(x: (bounds.width - wide) / 2, y: (bounds.height - size.height) / 2, width: wide, height: size.height)
    }
    let across = bounds.width / CGFloat(max(1, papers.count))
    for (i, (slot, sheet)) in papers.enumerated() {
      if let frame = slot.frame(in: CGRect(x: across * CGFloat(i), y: 0, width: across, height: bounds.height)) { sheet.frame = frame }
    }
  }
}
