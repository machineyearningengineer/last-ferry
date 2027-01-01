import UIKit

/// One leaf of the book, on a phone.
final class LeafController: UIViewController {
  let index: Int
  private let leaf: Leaf
  private let pages: Pages
  private let words: String
  private let paper: UIColor
  private let held: (Int) -> Void
  private var papers: [(slot: Leaf.Slot, view: UIView)] = []
  private var marks: [Int: LeafMarks] = [:]
  private let label = UILabel()

  init(index: Int, leaf: Leaf, pages: Pages, words: String, paper: UIColor, held: @escaping (Int) -> Void) {
    (self.index, self.leaf, self.pages, self.words, self.paper, self.held) = (index, leaf, pages, words, paper, held)
    super.init(nibName: nil, bundle: nil)
  }
  required init?(coder: NSCoder) { nil }

  override func viewDidLoad() {
    view.backgroundColor = paper
    var white: CGFloat = 0
    paper.getWhite(&white, alpha: nil)
    switch leaf.kind {
    case .beyond: break
    case .end:
      label.text = words
      label.numberOfLines = 0
      label.textAlignment = .center
      label.font = .preferredFont(forTextStyle: .title3)
      label.adjustsFontForContentSizeCategory = true
      label.textColor = white < 0.5 ? .white : .black
      view.addSubview(label)
    case .pages(let slots):
      for (i, slot) in slots.enumerated() {
        let sheet = UIView()
        view.addSubview(sheet)
        papers.append((slot, sheet))
        guard let page = slot.page else { continue }
        sheet.backgroundColor = UIColor(cgColor: Shade.blank.cg(dark: white < 0.5))
        sheet.isAccessibilityElement = true
        sheet.accessibilityTraits = .image
        sheet.accessibilityLabel = page.says
        sheet.accessibilityIdentifier = "page-\(page.at)"
        sheet.layer.contentsRect = slot.part
        if page.opens { sheet.accessibilityCustomActions = [UIAccessibilityCustomAction(name: "Share this page") { [held] _ in held(page.at); return true }] }
        if !page.opens {
          _ = Self.words(Page.cant, on: sheet, dark: white < 0.5)
        } else if let image = pages.now(page.print) {
          show(image, i)
        } else {
          // The number holds its place until it's here.
          Task { [weak self, weak sheet, pages] in
            var number: UILabel?, mark: UIView?
            let image = await pages.get(page.print, waits: { sheet != nil }, late: { if let sheet { number = Self.words("\(page.at)", on: sheet, dark: white < 0.5) } },
              lose: {
                guard let sheet else { return }
                number?.removeFromSuperview()
                mark = Self.lost(page.at, on: sheet, dark: white < 0.5)
              })
            guard let image else { return }
            self?.show(image, i)
            number?.removeFromSuperview()
            mark?.removeFromSuperview()
          }
        }
      }
    }
  }
  /// Its edges are known by now, so it can be as big as what's on it.
  private func show(_ image: CGImage, _ i: Int) {
    if case .pages(let slots) = leaf.kind { papers[i].slot = pages.trimmed(slots)[i] }
    (papers[i].view.layer.contents, papers[i].view.layer.contentsRect) = (image, papers[i].slot.part)
    if let page = papers[i].slot.page, marks[i] == nil {
      let over = LeafMarks(page, pages)
      papers[i].view.layer.addSublayer(over.layer)
      marks[i] = over
    }
    view.setNeedsLayout()
  }
  private static func lost(_ page: Int, on sheet: UIView, dark: Bool) -> UIView {
    let over = LostPlace(LostMark("Page \(page) didn’t load.\nTrying again.", dark: dark, scale: sheet.traitCollection.displayScale))
    (over.frame, over.autoresizingMask) = (sheet.bounds, [.flexibleWidth, .flexibleHeight])
    sheet.addSubview(over)
    return over
  }
  private static func words(_ words: String, on sheet: UIView, dark: Bool) -> UILabel {
    let label = UILabel(frame: sheet.bounds)
    label.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    label.text = words
    label.numberOfLines = 0
    label.textAlignment = .center
    label.font = .preferredFont(forTextStyle: .title3)
    label.textColor = UIColor(cgColor: Shade.faint.cg(dark: dark))
    sheet.addSubview(label)
    return label
  }
  override func viewDidLayoutSubviews() {
    label.frame = view.bounds.insetBy(dx: 32, dy: 32)
    let across = view.bounds.width / CGFloat(max(1, papers.count))
    for (i, (slot, sheet)) in papers.enumerated() {
      let room = CGRect(x: across * CGFloat(i), y: 0, width: across, height: view.bounds.height)
      if let frame = slot.frame(in: room) { sheet.frame = frame }
      marks[i]?.fit(slot, in: sheet.bounds)
    }
  }
}

/// Keeps the mark as big as the page it stands in for.
private final class LostPlace: UIView {
  private let mark: LostMark
  init(_ mark: LostMark) {
    self.mark = mark
    super.init(frame: .zero)
    isUserInteractionEnabled = false
    layer.addSublayer(mark)
  }
  required init?(coder: NSCoder) { nil }
  override func layoutSubviews() { super.layoutSubviews(); mark.frame = bounds }
}
