import ExactAppModules
import QuartzCore
#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// A page that's open for writing.
final class PageDesk: LocalFerry_PageDesk {
  private let stage = DeskStage()
  private var source = "", again = 0.0
  override var view: ExactNativeView { stage }
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    stage.desk.lit = { [weak self] quote, boxes in
      let all = boxes.flatMap { [$0.minX, $0.minY, $0.width, $0.height] }.map { String(Int($0)) }
      try? self?.emitLit(Lit(quote: quote, boxes: all.joined(separator: " ")))
    }
    stage.desk.drew = { [weak self] line in
      try? self?.emitDrew(line.flatMap { [$0.x, $0.y] }.map { String(Int($0)) }.joined(separator: " "))
    }
    stage.desk.chose = { [weak self] in try? self?.emitChose($0) }
  }
  override func update(_ props: Props) {
    stage.desk.tool = Desk.Tool(rawValue: props.tool) ?? .light
    stage.desk.layer.chosen = props.chosen
    stage.desk.show(PageMark.read(props.marks).filter { $0.page == Int(props.page) }, again: props.again != again)
    again = props.again
    if source != props.source { source = props.source; stage.open(props.source) }
  }
}

/// What's kept on a page of a strip. It draws and does nothing else.
final class PageMarks: LocalFerry_PageMarks {
  private let over = MarksView()
  override var view: ExactNativeView { over }
  override func update(_ props: Props) {
    over.marks.marks = PageMark.read(props.marks).filter { $0.page == Int(props.page) }
    over.words(for: over.marks.marks, props.source)
  }
}
private final class MarksView: ExactNativeView {
  let marks = MarkLayer()
  private var asked = ""
  override init(frame: CGRect) {
    super.init(frame: frame)
    #if os(macOS)
      wantsLayer = true
      layer?.addSublayer(marks)
    #else
      isUserInteractionEnabled = false
      layer.addSublayer(marks)
    #endif
  }
  required init?(coder: NSCoder) { nil }
  /// Only a highlight with words needs to know where they are.
  func words(for all: [PageMark], _ source: String) {
    guard asked != source, all.contains(where: { !$0.quote.isEmpty }), let url = URL(string: source) else { return }
    asked = source
    Task { [weak self] in
      guard let data = try? await URLSession.shared.data(from: url).0 else { return }
      let words = await Task.detached { PageWords.read(data) }.value
      if self?.asked == source { self?.marks.words = words }
    }
  }
  #if os(macOS)
    override var isFlipped: Bool { true }
    override func hitTest(_: NSPoint) -> NSView? { nil }
    override func layout() { super.layout(); marks.frame = bounds }
  #else
    override func layoutSubviews() { super.layoutSubviews(); marks.frame = bounds }
  #endif
}

extension DeskStage {
  func open(_ address: String) {
    picture = nil
    guard let url = URL(string: address) else { return }
    opening?.cancel()
    opening = Task { [weak self] in
      guard let data = try? await URLSession.shared.data(from: url).0, let image = await unpack(data) else { return }
      let words = await Task.detached { PageWords.read(data) }.value
      guard !Task.isCancelled, let self else { return }
      self.desk.layer.words = words
      self.picture = image
    }
  }
}
