import UIKit

/// One page as the engine described it.
struct Page: Decodable {
  let at: Int
  let print: String
  let wide: Double
  let tall: Double
}
enum Side { case left, right }
/// What one leaf of the book shows.
struct Leaf {
  /// A page, or half of a drawing that crosses the middle. `hug` is the side it's pushed against.
  struct Slot {
    var page: Page?
    var half: Side?
    var hug: Side?
  }
  enum Kind {
    case pages([Slot])
    /// Says you've finished, and what's next.
    case end
    /// Turning to this one leaves for another work: 1 for the next, -1 for the one before.
    case beyond(Int)
  }
  let kind: Kind
  var pages: [Int] {
    if case .pages(let slots) = kind { slots.compactMap { $0.page?.at } } else { [] }
  }

  /// Every leaf in reading order. An open book is `wide`. With `sides`, each side of it is a leaf of its own, because
  /// that's what turns when paper curls.
  static func all(_ rows: [[Page]], wide: Bool, sides: Bool, rtl: Bool, before: Bool, after: Bool) -> [Leaf] {
    let blank = Slot()
    func pair(_ first: Slot, _ second: Slot) -> [Leaf] {
      var (one, two) = (first, second)
      // Pages meet in the middle.
      if one.half == nil { one.hug = rtl ? .left : .right }
      if two.half == nil { two.hug = rtl ? .right : .left }
      return sides ? [Leaf(kind: .pages([one])), Leaf(kind: .pages([two]))] : [Leaf(kind: .pages(rtl ? [two, one] : [one, two]))]
    }
    func open(_ row: [Page]) -> [Leaf] {
      guard let page = row.first else { return [] }
      if row.count > 1 { return pair(Slot(page: page), Slot(page: row[1])) }
      if page.wide >= page.tall {
        let (first, second): (Side, Side) = rtl ? (.right, .left) : (.left, .right)
        return sides
          ? pair(Slot(page: page, half: first, hug: first == .left ? .right : .left), Slot(page: page, half: second, hug: second == .left ? .right : .left))
          : [Leaf(kind: .pages([Slot(page: page)]))]
      }
      return page.at == 1 ? pair(blank, Slot(page: page)) : pair(Slot(page: page), blank)
    }
    func whole(_ kind: Kind) -> [Leaf] { sides ? [Leaf(kind: kind), Leaf(kind: kind)] : [Leaf(kind: kind)] }
    var book = wide ? rows.flatMap(open) : rows.joined().map { Leaf(kind: .pages([Slot(page: $0)])) }
    var end = sides ? [Leaf(kind: .end), Leaf(kind: .pages([blank]))] : [Leaf(kind: .end)]
    // When the last page has nobody beside it, the ending goes there.
    if sides, let last = book.last, last.pages.isEmpty {
      book.removeLast()
      end = [Leaf(kind: .end)]
    }
    return (before ? whole(.beyond(-1)) : []) + book + end + (after ? whole(.beyond(1)) : [])
  }
}

/// Fetches pages from the engine and gets them ready to draw, so turning never waits for one.
@MainActor final class Pages {
  var base = ""
  private let ready = NSCache<NSString, UIImage>()
  private var coming: [String: Task<UIImage?, Never>] = [:]
  init() { ready.countLimit = 12 }

  func now(_ print: String) -> UIImage? { ready.object(forKey: print as NSString) }
  func get(_ print: String) async -> UIImage? {
    if let image = now(print) { return image }
    let task = coming[print] ?? Task { [base] in
      guard let url = URL(string: "\(base)/f/\(print)"), let (data, _) = try? await URLSession.shared.data(from: url) else { return nil }
      return await UIImage(data: data)?.byPreparingForDisplay()
    }
    coming[print] = task
    let image = await task.value
    coming[print] = nil
    if let image { ready.setObject(image, forKey: print as NSString) }
    return image
  }
  func soon(_ prints: [String]) { for print in prints where now(print) == nil { Task { _ = await get(print) } } }
}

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
        sheet.accessibilityLabel = "Page \(page.at)"
        sheet.accessibilityIdentifier = "page-\(page.at)"
        sheet.layer.contentsRect = slot.half.map { CGRect(x: $0 == .left ? 0 : 0.5, y: 0, width: 0.5, height: 1) } ?? CGRect(x: 0, y: 0, width: 1, height: 1)
        if let image = pages.now(page.print) {
          sheet.layer.contents = image.cgImage
        } else {
          // It may still be on its way, so the number holds its place and it's looked for again while somebody waits.
          Task { [weak sheet, pages] in
            var number: UILabel?
            while sheet != nil {
              if let image = await pages.get(page.print) {
                sheet?.layer.contents = image.cgImage
                number?.removeFromSuperview()
                return
              }
              if number == nil, let sheet { number = Self.number(page.at, on: sheet, dark: white < 0.5) }
              try? await Task.sleep(for: .milliseconds(400))
            }
          }
        }
      }
    }
  }
  private static func number(_ n: Int, on sheet: UIView, dark: Bool) -> UILabel {
    let label = UILabel(frame: sheet.bounds)
    label.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    label.text = "\(n)"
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
      guard let page = slot.page, page.tall > 0, page.wide > 0 else { continue }
      let shape = CGFloat(page.wide / page.tall) * (slot.half == nil ? 1 : 0.5)
      let size = CGSize(width: min(room.width, room.height * shape), height: min(room.height, room.width / shape))
      let x = switch slot.hug { case .left: room.minX; case .right: room.maxX - size.width; case nil: room.midX - size.width / 2 }
      sheet.frame = CGRect(origin: CGPoint(x: x, y: room.midY - size.height / 2), size: size).integral
    }
  }
}
