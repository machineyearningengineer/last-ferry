import AppKit

/// One leaf of the book, on a Mac.
final class LeafView: Sheet {
  let index: Int
  private let leaf: Leaf, pages: Pages
  private var papers: [(slot: Leaf.Slot, view: NSView)] = []
  private var label: NSTextField?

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
      addSubview(label)
      self.label = label
    case .pages(let slots):
      for (i, slot) in slots.enumerated() {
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
          show(image, i)
        } else {
          // The number holds its place until it's here.
          Task { [weak self, weak sheet, pages] in
            var number: NSTextField?
            let image = await pages.get(page.print, waits: { sheet != nil }, late: { if let sheet { number = Self.words("\(page.at)", on: sheet, dark: dark) } })
            guard let image else { return }
            self?.show(image, i)
            number?.removeFromSuperview()
          }
        }
      }
    }
  }
  required init?(coder: NSCoder) { nil }
  /// Its edges are known by now, so it can be as big as what's on it.
  private func show(_ image: CGImage, _ i: Int) {
    if case .pages(let slots) = leaf.kind { papers[i].slot = pages.trimmed(slots)[i] }
    papers[i].view.layer?.contents = image
    papers[i].view.layer?.contentsRect = papers[i].slot.part
    needsLayout = true
  }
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
