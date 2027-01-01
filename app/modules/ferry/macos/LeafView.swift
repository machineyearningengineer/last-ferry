import AppKit

// Pass clicks through to the page when the ending fits without scrolling.
private final class Ending: NSScrollView {
  override func hitTest(_ point: NSPoint) -> NSView? {
    guard let documentView, documentView.frame.height > contentSize.height else { return nil }
    return super.hitTest(point)
  }
}

/// One leaf of the book, on a Mac.
final class LeafView: Sheet {
  /// Which leaf it is. The ones before it can change while it's on the screen.
  var index: Int
  private let leaf: Leaf, pages: Pages
  private var papers: [(slot: Leaf.Slot, view: NSView)] = []
  private var marks: [Int: LeafMarks] = [:]
  private var ending: (scroll: Ending, label: NSTextField)?

  init(leaf: Leaf, index: Int, pages: Pages, words: String, dark: Bool) {
    (self.index, self.leaf, self.pages) = (index, leaf, pages)
    super.init(frame: .zero)
    wantsLayer = true
    layer?.backgroundColor = CGColor(gray: dark ? 0 : 1, alpha: 1)
    switch leaf.kind {
    case .beyond: break
    case .end:
      let label = NSTextField(wrappingLabelWithString: words)
      (label.alignment, label.font, label.textColor) = (.center, .preferredFont(forTextStyle: .title2), dark ? .white : .black)
      let scroll = Ending(), document = Sheet()
      scroll.drawsBackground = false
      scroll.hasVerticalScroller = true
      scroll.autohidesScrollers = true
      scroll.documentView = document
      document.addSubview(label)
      addSubview(scroll)
      ending = (scroll, label)
    case .pages(let slots):
      for (i, slot) in slots.enumerated() {
        let sheet = Sheet()
        sheet.wantsLayer = true
        addSubview(sheet)
        papers.append((slot, sheet))
        guard let page = slot.page else { continue }
        sheet.layer?.backgroundColor = Shade.blank.cg(dark: dark)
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
          show(image, i)
        } else {
          // The number holds its place until it's here.
          Task { [weak self, weak sheet, pages] in
            var number: NSTextField?, mark: LostMark?
            let image = await pages.get(page.print, waits: { sheet != nil }, late: { if let sheet { number = Self.words("\(page.at)", on: sheet, dark: dark) } },
              lose: {
                guard let sheet else { return }
                number?.removeFromSuperview()
                mark = LostMark("Page \(page.at) didn’t load.\nTrying again.", dark: dark, scale: sheet.window?.backingScaleFactor ?? 2)
                mark.map { $0.frame = sheet.bounds; $0.autoresizingMask = [.layerWidthSizable, .layerHeightSizable]; sheet.layer?.addSublayer($0) }
              })
            guard let image else { return }
            self?.show(image, i)
            number?.removeFromSuperview()
            mark?.removeFromSuperlayer()
          }
        }
      }
    }
  }
  required init?(coder: NSCoder) { nil }
  /// Its edges are known by now, so it can be as big as what's on it.
  private func show(_ image: CGImage, _ i: Int) {
    if case .pages(let slots) = leaf.kind { papers[i].slot = pages.trimmed(slots)[i] }
    if papers[i].slot.page?.print.hasPrefix("online/") == true {
      let part = papers[i].slot.part
      papers[i].slot.measured = CGFloat(image.width) / CGFloat(image.height) * part.width / part.height
    }
    papers[i].view.layer?.contents = image
    Curtain.shared.drawn = true
    if let page = papers[i].slot.page, marks[i] == nil {
      let over = LeafMarks(page, pages)
      papers[i].view.layer?.addSublayer(over.layer)
      marks[i] = over
    }
    papers[i].view.layer?.contentsRect = papers[i].slot.part
    needsLayout = true
  }
  private static func words(_ words: String, on sheet: NSView, dark: Bool) -> NSTextField {
    let label = NSTextField(wrappingLabelWithString: words)
    (label.alignment, label.font, label.textColor) = (.center, .preferredFont(forTextStyle: .title2), NSColor(cgColor: Shade.faint.cg(dark: dark)))
    label.translatesAutoresizingMaskIntoConstraints = false
    sheet.addSubview(label)
    NSLayoutConstraint.activate([label.centerXAnchor.constraint(equalTo: sheet.centerXAnchor), label.centerYAnchor.constraint(equalTo: sheet.centerYAnchor), label.widthAnchor.constraint(lessThanOrEqualTo: sheet.widthAnchor, constant: -48)])
    return label
  }
  /// Page through a long ending before leaving the chapter. Leave one line for context.
  func scrollEnding(_ by: Int) -> Bool {
    guard let (scroll, label) = ending, let document = scroll.documentView else { return false }
    let clip = scroll.contentView, height = clip.bounds.height
    let distance = max(height / 2, height - (label.font?.boundingRectForFont.height ?? 0))
    let top = max(0, min(document.frame.height - height, clip.bounds.minY + CGFloat(by) * distance))
    guard abs(top - clip.bounds.minY) > 0.5 else { return false }
    clip.scroll(to: NSPoint(x: 0, y: top))
    scroll.reflectScrolledClipView(clip)
    return true
  }
  override func layout() {
    super.layout()
    if let (scroll, label) = ending, let document = scroll.documentView {
      scroll.frame = bounds.insetBy(dx: min(32, bounds.width / 10), dy: min(20, bounds.height / 10))
      let room = scroll.contentSize, wide = max(1, min(480, room.width))
      let height = ceil(label.sizeThatFits(NSSize(width: wide, height: .greatestFiniteMagnitude)).height)
      document.frame.size = NSSize(width: room.width, height: max(room.height, height))
      label.frame = NSRect(x: (room.width - wide) / 2, y: max(0, (room.height - height) / 2), width: wide, height: height)
    }
    let across = bounds.width / CGFloat(max(1, papers.count))
    for (i, (slot, sheet)) in papers.enumerated() {
      if let frame = slot.frame(in: CGRect(x: across * CGFloat(i), y: 0, width: across, height: bounds.height)) { sheet.frame = frame }
      marks[i]?.fit(slot, in: sheet.bounds)
    }
  }
}
