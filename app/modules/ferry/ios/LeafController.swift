import UIKit

/// One leaf of the book, on a phone.
final class LeafController: UIViewController {
  let index: Int
  private let leaf: Leaf
  private let pages: Pages
  private let words: String
  private let paper: UIColor
  private var papers: [(slot: Leaf.Slot, view: UIView)] = []
  private let label = UILabel()

  init(index: Int, leaf: Leaf, pages: Pages, words: String, paper: UIColor) {
    (self.index, self.leaf, self.pages, self.words, self.paper) = (index, leaf, pages, words, paper)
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
      for slot in slots {
        let sheet = UIView()
        view.addSubview(sheet)
        papers.append((slot, sheet))
        guard let page = slot.page else { continue }
        sheet.backgroundColor = UIColor(white: white < 0.5 ? 0.12 : 0.92, alpha: 1)
        sheet.isAccessibilityElement = true
        sheet.accessibilityTraits = .image
        sheet.accessibilityLabel = page.says
        sheet.accessibilityIdentifier = "page-\(page.at)"
        sheet.layer.contentsRect = slot.part
        if !page.opens {
          _ = Self.words(Page.cant, on: sheet, dark: white < 0.5)
        } else if let image = pages.now(page.print) {
          sheet.layer.contents = image
        } else {
          // The number holds its place until it's here.
          Task { [weak sheet, pages] in
            var number: UILabel?
            let image = await pages.get(page.print, waits: { sheet != nil }, late: { if let sheet { number = Self.words("\(page.at)", on: sheet, dark: white < 0.5) } })
            guard let image else { return }
            sheet?.layer.contents = image
            number?.removeFromSuperview()
          }
        }
      }
    }
  }
  private static func words(_ words: String, on sheet: UIView, dark: Bool) -> UILabel {
    let label = UILabel(frame: sheet.bounds)
    label.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    label.text = words
    label.numberOfLines = 0
    label.textAlignment = .center
    label.font = .preferredFont(forTextStyle: .title3)
    label.textColor = UIColor(white: dark ? 0.6 : 0.4, alpha: 1)
    sheet.addSubview(label)
    return label
  }
  override func viewDidLayoutSubviews() {
    label.frame = view.bounds.insetBy(dx: 32, dy: 32)
    let across = view.bounds.width / CGFloat(max(1, papers.count))
    for (i, (slot, sheet)) in papers.enumerated() {
      let room = CGRect(x: across * CGFloat(i), y: 0, width: across, height: view.bounds.height)
      if let frame = slot.frame(in: room) { sheet.frame = frame }
    }
  }
}
